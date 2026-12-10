// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Vertical layouts: a landscape picture made to fill a portrait frame,
//! as a YouTube Short or a Reel is, by the clip's own scale and offsets.
//!
//! The person and the agent think of a *window*: the part of the source
//! the frame shows, its centre as shares of the picture and its zoom. The
//! document thinks of a scale over the fitted size and offsets as shares
//! of the frame. This module turns one into the other, the way the
//! renderer places a picture ([`concat_render::plan::Geometry::of`]), and
//! builds the edits - one [`Command::Batch`] each, so one undo step - for
//! the three layouts and for pans across the source.
//!
//! Nothing is stored about a layout: it is read back from the clip's
//! numbers ([`read`]).
//!
//! A Short is also a timeline of its own: [`create`] copies a stretch of
//! the edit into a new portrait timeline, which then exports alone.

use concat_doc::commands::{Command, HAIR, ItemPatch, KeyProperty};
use concat_doc::model::{
    Background, Content, Ease, Frame, Item, ItemId, MediaKind, Model, SequenceId, Take,
};
use concat_doc::{Tick, TickDur};

#[cfg(test)]
mod tests;

/// The part of a source picture a frame shows: its centre, as shares of
/// the picture's width and height from its top-left, and how far in it is
/// zoomed. Zoom 1 is the largest window of the frame's shape that fits in
/// the picture; 2 is half that each way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Window {
    /// The centre across, 0 at the left edge to 1 at the right.
    pub x: f64,
    /// The centre down, 0 at the top to 1 at the bottom.
    pub y: f64,
    /// How far in; 1 or more.
    pub zoom: f64,
}

impl Default for Window {
    fn default() -> Window {
        Window {
            x: 0.5,
            y: 0.5,
            zoom: 1.0,
        }
    }
}

/// A picture and the frame it is placed in: what the window maths needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    /// The source's size in pixels once its crop is cut off.
    pub source: (f64, f64),
    /// The frame's size in pixels.
    pub frame: (f64, f64),
}

/// A clip's placement in the document's own terms.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    /// The factor over the fitted size.
    pub scale: f64,
    /// Across from centred, as a share of the frame's width.
    pub offset_x: f64,
    /// Down from centred, as a share of the frame's height.
    pub offset_y: f64,
}

/// Why a clip cannot take a vertical layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skip {
    /// It has no picture of a file: a sound, a title, a shape, a nest.
    NotPicture,
    /// Its file's picture size was never found, so it cannot be framed.
    NoSize,
    /// It is not on any timeline of this project.
    Missing,
}

impl std::fmt::Display for Skip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Skip::NotPicture => "not a video or a picture",
            Skip::NoSize => "its picture size is not known",
            Skip::Missing => "it is not on a timeline, or its media is missing",
        })
    }
}

/// A little inside each edge, in output pixels, so the renderer's own
/// single-precision placing never shows a hairline of background.
const EDGE_MARGIN: f64 = 0.05;

/// The largest scale the document keeps.
const MOST_SCALE: f64 = 8.0;

/// The furthest the document lets a picture's centre move, in frames.
const MOST_OFFSET: f64 = 3.0;

/// How close two numbers are taken to be the same, when reading a layout
/// back.
const CLOSE: f64 = 1e-6;

/// The picture's size and frame for a clip, the way the renderer sees
/// them: the file's size with the clip's crop cut off, and its timeline's
/// frame.
pub fn fit_of(model: &Model, item: ItemId) -> Result<Fit, Skip> {
    let Some(clip) = model.items.get(item) else {
        return Err(Skip::Missing);
    };
    let file = picture_file(model, clip)?;
    let Some(size) = file else {
        return Err(Skip::NoSize);
    };
    let frame = frame_of(model, clip).ok_or(Skip::Missing)?;
    let crop = clip
        .picture
        .crop
        .map_or([0.0; 4], |c| [c.left, c.top, c.right, c.bottom]);
    let [_, _, cw, ch] = concat_render::plan::Crop::of(crop).rect(size.0 as u32, size.1 as u32);
    Ok(Fit {
        source: (f64::from(cw), f64::from(ch)),
        frame,
    })
}

/// The file size of a clip's picture, or why it has none. `Ok(None)` is
/// a picture whose size was never probed.
fn picture_file(model: &Model, clip: &Item) -> Result<Option<(f64, f64)>, Skip> {
    let Content::Media(cut) = &clip.content else {
        return Err(Skip::NotPicture);
    };
    if cut.take != Take::Whole {
        return Err(Skip::NotPicture);
    }
    let Some(file) = model.media.get(cut.media) else {
        return Err(Skip::Missing);
    };
    if !matches!(file.kind, MediaKind::Video | MediaKind::Image) {
        return Err(Skip::NotPicture);
    }
    Ok(file
        .size
        .map(|s| (f64::from(s.width.get()), f64::from(s.height.get()))))
}

/// The frame size of the timeline a clip is on.
fn frame_of(model: &Model, clip: &Item) -> Option<(f64, f64)> {
    let lane = model.lanes.get(clip.lane)?;
    let sequence = model.sequences.get(lane.sequence)?;
    Some((
        f64::from(sequence.frame.width.get()),
        f64::from(sequence.frame.height.get()),
    ))
}

impl Fit {
    /// The picture's size once fitted whole in the frame, before its
    /// scale: in whole pixels, as the renderer makes it.
    fn fitted(&self) -> (f64, f64) {
        let (cw, ch) = self.source;
        let (fw, fh) = self.frame;
        let fit = (fw / cw).min(fh / ch);
        ((cw * fit).round().max(1.0), (ch * fit).round().max(1.0))
    }

    /// Where the fitted picture's centre sits before any offset, in output
    /// pixels: centred by whole pixels, as the renderer does.
    fn base_centre(&self) -> (f64, f64) {
        let (pw, ph) = self.fitted();
        let (fw, fh) = self.frame;
        let base = |frame: f64, fitted: f64| ((frame - fitted) / 2.0).trunc() + fitted / 2.0;
        (base(fw, pw), base(fh, ph))
    }

    /// The scale at which the fitted picture just covers the frame.
    pub fn cover(&self) -> f64 {
        let (pw, ph) = self.fitted();
        let (fw, fh) = self.frame;
        // A hair past each edge, so rounding in the renderer never leaves a
        // line of the background showing.
        ((fw + 2.0 * EDGE_MARGIN) / pw).max((fh + 2.0 * EDGE_MARGIN) / ph)
    }

    /// The largest scale at which every window can still be reached: the
    /// document's largest, and short of where reaching an edge would need
    /// an offset past the document's furthest.
    fn most_scale(&self) -> f64 {
        let (pw, ph) = self.fitted();
        let (fw, fh) = self.frame;
        let (bx, by) = self.base_centre();
        // An edge is reached at offset shown/2 - base - margin (high) or
        // frame - shown/2 - base + margin (low); both kept within the most.
        let axis = |frame: f64, base: f64, fitted: f64| {
            let high = 2.0 * (MOST_OFFSET * frame + base + EDGE_MARGIN) / fitted;
            let low = 2.0 * (MOST_OFFSET * frame + frame - base + EDGE_MARGIN) / fitted;
            high.min(low)
        };
        MOST_SCALE.min(axis(fw, bx, pw)).min(axis(fh, by, ph))
    }

    /// The deepest zoom the document's limits allow; at least 1.
    pub fn max_zoom(&self) -> f64 {
        (self.most_scale() / self.cover()).max(1.0)
    }

    /// The offsets, in output pixels, that keep a picture of this drawn
    /// size over the whole frame, on one axis: the lowest and highest.
    fn room(frame: f64, base: f64, shown: f64) -> (f64, f64) {
        let low = frame - shown / 2.0 - base + EDGE_MARGIN;
        let high = shown / 2.0 - base - EDGE_MARGIN;
        if low > high {
            let middle = (low + high) / 2.0;
            (middle, middle)
        } else {
            (low, high)
        }
    }

    /// The placement that shows `window`, held inside the picture so no
    /// edge of the frame is left uncovered, and zoom held to
    /// [`Fit::max_zoom`].
    pub fn placement(&self, window: Window) -> Placement {
        let zoom = finite_or(window.zoom, 1.0).clamp(1.0, self.max_zoom());
        let scale = (self.cover() * zoom).min(self.most_scale().max(self.cover()));
        let (pw, ph) = self.fitted();
        let (fw, fh) = self.frame;
        let (bx, by) = self.base_centre();
        let along = |frame: f64, base: f64, shown: f64, at: f64| {
            // The source point `at` sits at the frame's middle.
            let want = frame / 2.0 - base + (0.5 - finite_or(at, 0.5)) * shown;
            let (low, high) = Fit::room(frame, base, shown);
            (want.clamp(low, high) / frame).clamp(-MOST_OFFSET, MOST_OFFSET)
        };
        Placement {
            scale,
            offset_x: along(fw, bx, pw * scale, window.x),
            offset_y: along(fh, by, ph * scale, window.y),
        }
    }

    /// The window a placement shows, or none when the picture does not
    /// cover the frame there: a clip that is not in a crop layout.
    pub fn window_of(&self, scale: f64, offset_x: f64, offset_y: f64) -> Option<Window> {
        let cover = self.cover();
        if !(scale.is_finite() && offset_x.is_finite() && offset_y.is_finite()) {
            return None;
        }
        if scale < cover * (1.0 - CLOSE) {
            return None;
        }
        let (pw, ph) = self.fitted();
        let (fw, fh) = self.frame;
        let (bx, by) = self.base_centre();
        let along = |frame: f64, base: f64, shown: f64, offset: f64| {
            let px = offset * frame;
            let (low, high) = Fit::room(frame, base, shown);
            let slack = EDGE_MARGIN * 2.0 + frame * CLOSE;
            if px < low - slack || px > high + slack {
                return None;
            }
            Some(0.5 - (px - (frame / 2.0 - base)) / shown)
        };
        Some(Window {
            x: along(fw, bx, pw * scale, offset_x)?,
            y: along(fh, by, ph * scale, offset_y)?,
            zoom: (scale / cover).max(1.0),
        })
    }
}

fn finite_or(value: f64, or: f64) -> f64 {
    if value.is_finite() { value } else { or }
}

// ----- layouts --------------------------------------------------------------

/// One of the vertical layouts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Layout {
    /// The picture fills the frame, showing a window of it.
    Crop(Window),
    /// The whole picture across the frame over its own blurred copy.
    FitBlur {
        /// How soft the copy behind is, 0 to 1.
        blur: f64,
        /// A factor over the fitted size, 1 to 8: a little above 1 trims
        /// the picture's sides.
        zoom: f64,
        /// Down from centred as a share of the frame's height, -0.5 to
        /// 0.5: below zero lifts the picture to leave room for a title.
        shift_y: f64,
    },
    /// The picture as Concat first places it: fitted, centred, its
    /// background the timeline's.
    Off,
}

/// The blur a Fit + blur layout takes when none is given.
pub const DEFAULT_BLUR: f64 = 0.6;

/// A layout's edit and the clips it left alone.
#[derive(Clone, PartialEq, Debug)]
pub struct Applied {
    /// One batch of commands: one undo step. Empty when no clip took the
    /// layout, and then not worth applying.
    pub command: Command,
    /// The clips left alone, and why.
    pub skipped: Vec<(ItemId, Skip)>,
}

impl Applied {
    /// Whether the edit changes anything.
    pub fn is_empty(&self) -> bool {
        matches!(&self.command, Command::Batch { commands } if commands.is_empty())
    }
}

/// The numbers a layout owns: their keys are cleared when it is applied.
const OWNED: [KeyProperty; 6] = [
    KeyProperty::Scale,
    KeyProperty::OffsetX,
    KeyProperty::OffsetY,
    KeyProperty::Rotation,
    KeyProperty::StretchX,
    KeyProperty::StretchY,
];

/// The edit that gives each of `items` the layout, as one batch, and the
/// clips that cannot take it. A layout sets the scale and offsets, puts
/// rotation and stretch back to none (either would bring edges of the
/// frame into view), clears those numbers' keys, and sets the clip's own
/// background. Crop, flips, effects and the rest are left alone.
pub fn layout(model: &Model, items: &[ItemId], layout: &Layout) -> Applied {
    let mut commands = Vec::new();
    let mut skipped = Vec::new();
    let mut seen = Vec::new();
    for &item in items {
        if seen.contains(&item) {
            continue;
        }
        seen.push(item);
        let placement = match layout {
            Layout::Crop(window) => match fit_of(model, item) {
                Ok(fit) => fit.placement(*window),
                Err(skip) => {
                    skipped.push((item, skip));
                    continue;
                }
            },
            Layout::FitBlur { zoom, shift_y, .. } => {
                if let Err(skip) = is_picture(model, item) {
                    skipped.push((item, skip));
                    continue;
                }
                Placement {
                    scale: finite_or(*zoom, 1.0).clamp(1.0, MOST_SCALE),
                    offset_x: 0.0,
                    offset_y: finite_or(*shift_y, 0.0).clamp(-0.5, 0.5),
                }
            }
            Layout::Off => {
                if let Err(skip) = is_picture(model, item) {
                    skipped.push((item, skip));
                    continue;
                }
                Placement {
                    scale: 1.0,
                    offset_x: 0.0,
                    offset_y: 0.0,
                }
            }
        };
        for property in OWNED {
            commands.push(Command::ClearClipKeys { item, property });
        }
        commands.push(Command::SetClipTransform {
            item,
            offset_x: Some(placement.offset_x),
            offset_y: Some(placement.offset_y),
            rotation: Some(0.0),
            scale: Some(placement.scale),
            stretch_x: Some(1.0),
            stretch_y: Some(1.0),
        });
        let background = match layout {
            Layout::FitBlur { blur, .. } => Some(Background::Blur {
                amount: finite_or(*blur, DEFAULT_BLUR).clamp(0.0, 1.0),
            }),
            Layout::Crop(_) | Layout::Off => None,
        };
        commands.push(Command::UpdateClip {
            item,
            patch: ItemPatch {
                background: Some(background),
                ..ItemPatch::default()
            },
        });
    }
    Applied {
        command: Command::Batch { commands },
        skipped,
    }
}

/// Whether a clip is a picture of a file, its size known or not.
fn is_picture(model: &Model, item: ItemId) -> Result<(), Skip> {
    let clip = model.items.get(item).ok_or(Skip::Missing)?;
    picture_file(model, clip)?;
    frame_of(model, clip).ok_or(Skip::Missing)?;
    Ok(())
}

/// The layout a clip shows, read back from its numbers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Read {
    /// Filling the frame, showing this window.
    Crop(Window),
    /// The whole picture over its blurred copy.
    FitBlur {
        /// How soft the copy is.
        blur: f64,
        /// Its scale.
        zoom: f64,
        /// Its offset down.
        shift_y: f64,
    },
    /// Fitted and centred, with the timeline's background.
    Off,
    /// Placed some other way, by hand.
    Custom,
}

/// The value of one of a clip's numbers at a content tick, as the
/// renderer finds it: its value, or once it has keys, theirs.
pub fn value_at(clip: &Item, property: KeyProperty, at: Tick) -> f64 {
    let number = match property {
        KeyProperty::Scale => &clip.picture.scale,
        KeyProperty::OffsetX => &clip.picture.offset_x,
        KeyProperty::OffsetY => &clip.picture.offset_y,
        KeyProperty::Rotation => &clip.picture.rotation,
        KeyProperty::StretchX => &clip.picture.stretch_x,
        KeyProperty::StretchY => &clip.picture.stretch_y,
        KeyProperty::Opacity => &clip.picture.opacity,
        KeyProperty::Volume => &clip.sound.volume,
    };
    let len = clip.len.get().max(1) as f64;
    let share = (at - clip.offset).get() as f64 / len;
    concat_export::flatten::value_at(clip, number, share.clamp(0.0, 1.0))
}

/// The layout a clip shows at `at`, on its content time.
pub fn read(model: &Model, item: ItemId, at: Tick) -> Result<Read, Skip> {
    let clip = model.items.get(item).ok_or(Skip::Missing)?;
    picture_file(model, clip)?;
    let number = |property| value_at(clip, property, at);
    let (scale, offset_x, offset_y) = (
        number(KeyProperty::Scale),
        number(KeyProperty::OffsetX),
        number(KeyProperty::OffsetY),
    );
    if let Some(Background::Blur { amount }) = &clip.picture.background {
        return Ok(Read::FitBlur {
            blur: *amount,
            zoom: scale,
            shift_y: offset_y,
        });
    }
    let plain = (number(KeyProperty::StretchX) - 1.0).abs() < CLOSE
        && (number(KeyProperty::StretchY) - 1.0).abs() < CLOSE
        && number(KeyProperty::Rotation).abs() < CLOSE;
    if plain
        && let Ok(fit) = fit_of(model, item)
        && let Some(window) = fit.window_of(scale, offset_x, offset_y)
    {
        return Ok(Read::Crop(window));
    }
    if plain
        && (scale - 1.0).abs() < CLOSE
        && offset_x.abs() < CLOSE
        && offset_y.abs() < CLOSE
        && clip.picture.background.is_none()
    {
        return Ok(Read::Off);
    }
    Ok(Read::Custom)
}

// ----- pans -----------------------------------------------------------------

/// A pan: be at `window` from `time` on, gliding there over `glide`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Move {
    /// When the window is reached, on the timeline.
    pub time: Tick,
    /// Where it goes.
    pub window: Window,
    /// How long the move takes; zero is a cut.
    pub glide: TickDur,
}

/// A quick camera move: what a pan takes when told nothing.
pub const DEFAULT_GLIDE: TickDur = match TickDur::from_millis(400) {
    Some(glide) => glide,
    None => panic!("400 ms is a duration"),
};

/// How a pan arrives: eased in and out, as CSS's `ease-in-out`.
pub const PAN_EASE: Ease = Ease::Bezier {
    x1: 0.42,
    y1: 0.0,
    x2: 0.58,
    y2: 1.0,
};

/// The two keys of a cut: far enough apart that the second does not
/// replace the first, which a key within [`HAIR`] would.
const CUT: TickDur = match TickDur::from_millis(2) {
    Some(cut) => cut,
    None => panic!("2 ms is a duration"),
};

/// The numbers a pan keys.
const PANNED: [KeyProperty; 3] = [
    KeyProperty::Scale,
    KeyProperty::OffsetX,
    KeyProperty::OffsetY,
];

/// A clip's pan as its keys hold it: the window it starts on and each
/// stop after, on its content time. Every edit of a pan reads this back,
/// changes it and writes all of it again, so a hold always holds the
/// window before it, whatever was moved.
#[derive(Clone, Debug, PartialEq)]
struct Track {
    /// Where the first key is.
    first: Tick,
    /// The window from the start.
    start: Window,
    /// The stops, in time order, none within a hair of another.
    stops: Vec<Stop>,
}

/// One stop of a [`Track`]: arrive at `window` at `at`, over `glide`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stop {
    at: Tick,
    window: Window,
    glide: TickDur,
}

impl Track {
    /// The track a clip's keys make, or `Ok(None)` with no keys. Keys this
    /// module did not write - set by hand, one number keyed alone - are
    /// refused rather than read wrongly and written over.
    fn of(fit: Fit, clip: &Item) -> Result<Option<Track>, String> {
        let [scale, x, y] = [
            &clip.picture.scale.keys,
            &clip.picture.offset_x.keys,
            &clip.picture.offset_y.keys,
        ];
        if scale.is_empty() && x.is_empty() && y.is_empty() {
            return Ok(None);
        }
        let by_hand = || {
            "That clip's framing was keyframed by hand. Apply Crop again to start its pans afresh."
                .to_owned()
        };
        if scale.len() != x.len() || x.len() != y.len() {
            return Err(by_hand());
        }
        let mut windows = Vec::with_capacity(x.len());
        for ((s, ox), oy) in scale.iter().zip(x).zip(y) {
            if s.at != ox.at || ox.at != oy.at || s.ease != ox.ease || ox.ease != oy.ease {
                return Err(by_hand());
            }
            let window = fit
                .window_of(s.value, ox.value, oy.value)
                .ok_or_else(by_hand)?;
            windows.push((ox.at, window, ox.ease.clone()));
        }
        let (first, start, _) = windows[0].clone();
        let mut track = Track {
            first,
            start,
            stops: Vec::new(),
        };
        let mut current = start;
        let mut previous = first;
        let mut hold: Option<Tick> = None;
        for (at, window, ease) in windows.into_iter().skip(1) {
            if ease == PAN_EASE {
                track.stops.push(Stop {
                    at,
                    window,
                    glide: at - hold.unwrap_or(previous),
                });
                current = window;
                hold = None;
            } else if ease == Ease::LINEAR && same_window(window, current) {
                hold = Some(at);
            } else {
                return Err(by_hand());
            }
            previous = at;
        }
        Ok(Some(track))
    }

    /// A stop added, replacing any within a hair of it.
    fn put(&mut self, stop: Stop) {
        self.stops
            .retain(|other| (other.at - stop.at).get().abs() > HAIR.get());
        let place = self
            .stops
            .iter()
            .position(|other| other.at > stop.at)
            .unwrap_or(self.stops.len());
        self.stops.insert(place, stop);
    }

    /// Every key of the track, the old ones cleared first, as commands.
    fn write(&self, fit: Fit, item: ItemId) -> Vec<Command> {
        let mut commands: Vec<Command> = PANNED
            .into_iter()
            .map(|property| Command::ClearClipKeys { item, property })
            .collect();
        let mut key = |at: Tick, window: Window, ease: &Ease| {
            let placement = fit.placement(window);
            for (property, value) in
                PANNED
                    .into_iter()
                    .zip([placement.scale, placement.offset_x, placement.offset_y])
            {
                commands.push(Command::SetClipKey {
                    item,
                    property,
                    at,
                    value,
                    ease: ease.clone(),
                });
            }
        };
        key(self.first, self.start, &Ease::LINEAR);
        let mut previous = self.first;
        let mut current = self.start;
        for stop in &self.stops {
            let glide = if stop.glide.get() <= 0 {
                CUT
            } else {
                stop.glide
            };
            let from = (stop.at - glide).max(previous);
            if (stop.at - from).get() > HAIR.get() && (from - previous).get() > HAIR.get() {
                key(from, current, &Ease::LINEAR);
            }
            key(stop.at, stop.window, &PAN_EASE);
            previous = stop.at;
            current = stop.window;
        }
        commands
    }
}

/// Whether two windows show the same framing, to within rounding.
fn same_window(a: Window, b: Window) -> bool {
    let near = |p: f64, q: f64| (p - q).abs() <= 1e-6;
    near(a.x, b.x) && near(a.y, b.y) && near(a.zoom, b.zoom)
}

/// The edit that pans a clip in a crop layout through `moves`, as one
/// batch that writes all of its window's keys again. Each move holds the
/// window before it until `glide` before its time, then arrives at its
/// own, eased; a move within a hair of one already there replaces it. A
/// clip with no keys yet starts on the window it shows.
pub fn pan(model: &Model, item: ItemId, moves: &[Move]) -> Result<Command, String> {
    let clip = model
        .items
        .get(item)
        .ok_or_else(|| "There is no such clip on a timeline.".to_owned())?;
    let fit = fit_of(model, item).map_err(|skip| format!("That clip cannot pan: {skip}."))?;
    if moves.is_empty() {
        return Err("No moves were given.".to_owned());
    }
    let start = clip.start;
    let end = clip.start + clip.len;
    for m in moves {
        if m.time < start || m.time > end {
            return Err(format!(
                "That time is outside the clip, which runs from {:.2}s to {:.2}s.",
                start.display_seconds(),
                end.display_seconds()
            ));
        }
    }
    let mut track = match Track::of(fit, clip)? {
        Some(track) => track,
        None => {
            let number = |property| value_at(clip, property, clip.offset);
            let here = fit
                .window_of(
                    number(KeyProperty::Scale),
                    number(KeyProperty::OffsetX),
                    number(KeyProperty::OffsetY),
                )
                .ok_or_else(|| {
                    "Pan moves need the clip in the Crop layout: apply Crop first.".to_owned()
                })?;
            Track {
                first: clip.offset,
                start: here,
                stops: Vec::new(),
            }
        }
    };
    for m in moves {
        track.put(Stop {
            at: clip.offset + (m.time - start),
            window: m.window,
            glide: m.glide,
        });
    }
    Ok(Command::Batch {
        commands: track.write(fit, item),
    })
}

/// The edit that changes the window a panning clip holds at `at`, on its
/// content time: the window of the last stop at or before it (or the
/// start's), with every hold of it, so the pan stays a pan. What dragging
/// the window does once the clip pans.
pub fn key_window(
    model: &Model,
    item: ItemId,
    at: Tick,
    window: Window,
) -> Result<Command, String> {
    let clip = model
        .items
        .get(item)
        .ok_or_else(|| "There is no such clip on a timeline.".to_owned())?;
    let fit = fit_of(model, item).map_err(|skip| format!("That clip cannot pan: {skip}."))?;
    let mut track =
        Track::of(fit, clip)?.ok_or_else(|| "That clip does not pan yet.".to_owned())?;
    match track
        .stops
        .iter_mut()
        .rev()
        .find(|stop| stop.at <= at + HAIR)
    {
        Some(stop) => stop.window = window,
        None => track.start = window,
    }
    Ok(Command::Batch {
        commands: track.write(fit, item),
    })
}

/// Whether a clip's window has keys: whether it pans.
pub fn pans(clip: &Item) -> bool {
    clip.picture.scale.is_keyed()
        || clip.picture.offset_x.is_keyed()
        || clip.picture.offset_y.is_keyed()
}

/// A Short's size when none is asked for: 1080 by 1920, what YouTube
/// Shorts, Reels and TikTok take.
pub const SHORT_SIZE: (u32, u32) = (1080, 1920);

/// The frame of a Short cut from a timeline in `source`: `size`, or
/// [`SHORT_SIZE`], at the source's rate, colour and canvas.
pub fn short_frame(source: &Frame, size: Option<(u32, u32)>) -> Result<Frame, String> {
    let (width, height) = size.unwrap_or(SHORT_SIZE);
    let (Some(width), Some(height)) = (
        std::num::NonZeroU32::new(width),
        std::num::NonZeroU32::new(height),
    ) else {
        return Err("A Short's frame has a width and a height.".into());
    };
    let mut frame = source.clone();
    frame.width = width;
    frame.height = height;
    Ok(frame)
}

/// "Short N", N one past the highest the project's timelines use.
pub fn next_name(model: &Model) -> String {
    let highest = model
        .sequences
        .iter()
        .filter_map(|(_, s)| s.name.strip_prefix("Short ")?.trim().parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("Short {}", highest.saturating_add(1))
}

/// The edit that makes a Short: the stretch `from` to `to` of `sequence`
/// copied into a new timeline in `frame`, named `name` or the next
/// "Short N", shown in a tab of its own. Its clips keep the edit's
/// placement until a layout is given to [`pictures_of`] them; they are
/// new ids, so that is an edit of its own.
pub fn create(
    model: &Model,
    sequence: SequenceId,
    from: Tick,
    to: Tick,
    frame: Frame,
    name: Option<&str>,
) -> Command {
    let name = name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| next_name(model), str::to_owned);
    Command::DuplicateTimeline {
        sequence,
        span: Some((from, to)),
        frame: Some(frame),
        name: Some(name),
    }
}

/// The clips on `sequence` that show a file's picture: the ones a
/// vertical layout is for. Sounds, titles and the rest are left out.
pub fn pictures_of(model: &Model, sequence: SequenceId) -> Vec<ItemId> {
    model
        .lanes
        .index()
        .of(sequence)
        .flat_map(|(lane, _)| {
            model
                .items
                .index()
                .on_lane(lane)
                .map(|(item, _, _)| item)
                .collect::<Vec<_>>()
        })
        .filter(|item| {
            model
                .items
                .get(*item)
                .is_some_and(|clip| picture_file(model, clip).is_ok())
        })
        .collect()
}
