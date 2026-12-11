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

use concat_doc::commands::{Command, HAIR, ItemPatch, KeyProperty, made};
use concat_doc::id::AnyId;
use concat_doc::model::{
    Background, Color, Content, Ease, Edge, Frame, Item, ItemId, MediaKind, Model, SequenceId,
    Take, TextAlign, TextCase, Title,
};
use concat_doc::{Document, TICKS_PER_SECOND, Tick, TickDur, TickLen};

pub mod queue;
pub mod templates;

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
    /// The picture at any size, from half the frame's width up, over a
    /// fill: its own blurred copy, an ambient glow of it, or one colour.
    Fit {
        /// What fills the frame around the picture.
        fill: Fill,
        /// A factor over the fitted size, [`MIN_SIZE`] to 8: 1 is the
        /// whole picture across the frame, below 1 leaves room all round,
        /// a little above 1 trims the picture's sides.
        size: f64,
        /// Down from centred as a share of the frame's height, -0.5 to
        /// 0.5: below zero lifts the picture, above lowers it to leave
        /// room for a hook.
        shift_y: f64,
        /// A line round the picture, or none.
        edge: Option<Edge>,
    },
    /// The picture as Concat first places it: fitted, centred, its
    /// background the timeline's.
    Off,
}

/// What fills the frame around a picture in the [`Layout::Fit`] layout.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fill {
    /// The picture's own copy, enlarged to cover and blurred, 0 to 1.
    Blur(f64),
    /// The picture's own copy spread wider, darkened and its colours
    /// lifted (see [`Background::Ambient`]), 0 to 1.
    Ambient(f64),
    /// One colour.
    Colour(Color),
}

impl Fill {
    /// The clip background that draws it, its softness held to 0 to 1.
    pub fn background(&self) -> Background {
        let soft = |amount: f64| finite_or(amount, DEFAULT_BLUR).clamp(0.0, 1.0);
        match *self {
            Fill::Blur(amount) => Background::Blur {
                amount: soft(amount),
            },
            Fill::Ambient(amount) => Background::Ambient {
                amount: soft(amount),
            },
            Fill::Colour(colour) => Background::Color(Color { a: 255, ..colour }),
        }
    }

    /// The fill a clip background draws, if it is one.
    pub fn of(background: &Background) -> Option<Fill> {
        match background {
            Background::Blur { amount } => Some(Fill::Blur(*amount)),
            Background::Ambient { amount } => Some(Fill::Ambient(*amount)),
            Background::Color(colour) => Some(Fill::Colour(*colour)),
            _ => None,
        }
    }
}

/// The blur or glow a Fit layout takes when none is given.
pub const DEFAULT_BLUR: f64 = 0.6;

/// The colour an edge line takes when none is given: a hot orange.
pub const DEFAULT_EDGE_COLOUR: Color = Color::rgb(0xff, 0x5a, 0x1f);

/// The thickness an edge line takes when none is given, as a share of the
/// frame's height: about 6 pixels on a 1920-high Short.
pub const DEFAULT_EDGE_WIDTH: f64 = 0.003;

/// The smallest a picture may be in the Fit layout, over its fitted size:
/// half the frame's width for a landscape picture in a portrait frame.
pub const MIN_SIZE: f64 = 0.5;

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
            Layout::Fit { size, shift_y, .. } => {
                if let Err(skip) = is_picture(model, item) {
                    skipped.push((item, skip));
                    continue;
                }
                Placement {
                    scale: finite_or(*size, 1.0).clamp(MIN_SIZE, MOST_SCALE),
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
        let (background, edge) = match layout {
            Layout::Fit { fill, edge, .. } => (Some(fill.background()), *edge),
            Layout::Crop(_) | Layout::Off => (None, None),
        };
        commands.push(Command::UpdateClip {
            item,
            patch: ItemPatch {
                background: Some(background),
                edge: Some(edge),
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
    /// The picture at some size over a fill of its own.
    Fit {
        /// What fills around it.
        fill: Fill,
        /// Its scale.
        size: f64,
        /// Its offset down.
        shift_y: f64,
        /// The line round it, if any.
        edge: Option<Edge>,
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
    if let Some(fill) = clip.picture.background.as_ref().and_then(Fill::of) {
        return Ok(Read::Fit {
            fill,
            size: scale,
            shift_y: offset_y,
            edge: clip.picture.edge,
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
/// "Short N", shown in a tab of its own when `show`. Its clips keep the edit's
/// placement until a layout is given to [`pictures_of`] them; they are
/// new ids, so that is an edit of its own.
pub fn create(
    model: &Model,
    sequence: SequenceId,
    from: Tick,
    to: Tick,
    frame: Frame,
    name: Option<&str>,
    show: bool,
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
        show,
    }
}

/// Where a new Short goes: shown, put in the Shorts queue, or both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placing {
    /// Shown in a tab of its own, and not queued.
    Show,
    /// Into the Shorts queue only: what shows stays as it was.
    Queue,
    /// Into the Shorts queue, and shown.
    QueueAndShow,
}

impl Placing {
    fn shows(self) -> bool {
        self != Placing::Queue
    }
    fn queues(self) -> bool {
        self != Placing::Show
    }
}

/// How a new Short is dressed: a template's whole look, or one layout.
#[derive(Clone, Copy, Debug)]
pub enum Styling<'a> {
    /// The template's layout and colour looks, and its hook's style.
    Template(&'a templates::ShortTemplate),
    /// One layout on every picture; [`Layout::Off`] leaves the copy as
    /// the edit placed it.
    Layout(Layout),
}

/// A hook to put on a Short. Its style and length are the template's when
/// it gives none, and Bold for [`DEFAULT_HOOK_SECONDS`] without either.
#[derive(Clone, Copy, Debug)]
pub struct HookAsk<'a> {
    /// The words; blank asks for no hook.
    pub text: &'a str,
    /// The look of the title.
    pub style: Option<HookStyle>,
    /// How long it stays, in seconds.
    pub seconds: Option<f64>,
}

/// A new Short, worked out by [`make`] but not yet made.
#[derive(Debug)]
pub struct Made {
    /// The copy, its look and its hook as one batch: one undo step.
    pub command: Command,
    /// The timeline the batch makes.
    pub short: SequenceId,
    /// Its clips that show a picture.
    pub pictures: Vec<ItemId>,
    /// The pictures the layout passed over, and why.
    pub skipped: Vec<(ItemId, Skip)>,
    /// The hook the batch adds, if it adds one.
    pub hook: Option<ItemId>,
}

/// New Short as one step: the stretch `from` to `to` of `sequence` copied
/// into a timeline of its own ([`create`]), dressed by `styling`, and given
/// `hook`. Each part is worked out on a scratch copy of `document` that
/// the parts before it were made on, so the hook is measured against the
/// picture as the layout sizes it, and the three come back as one batch:
/// one undo step, and when any part is refused, nothing is made. A batch
/// makes the ids its scratch run did, since a document mints them in
/// order. Refused when the Short has pictures and none can take the
/// layout - their sizes were never read, say. `placing` says whether it
/// is shown, queued, or both; a queued Short remembers where it was cut
/// from, its hook and its template.
#[allow(clippy::too_many_arguments)]
pub fn make(
    document: &Document<Model>,
    sequence: SequenceId,
    (from, to): (Tick, Tick),
    frame: Frame,
    name: Option<&str>,
    styling: Styling<'_>,
    hook: Option<HookAsk<'_>>,
    placing: Placing,
) -> Result<Made, String> {
    let copy = create(document, sequence, from, to, frame, name, placing.shows());
    let (mut after, copied) = made(document, &copy).map_err(|why| why.to_string())?;
    let short = copied
        .created
        .and_then(AnyId::typed::<SequenceId>)
        .ok_or_else(|| "The Short was not made.".to_owned())?;
    let pictures = pictures_of(&after, short);
    let (dressed, part) = match styling {
        Styling::Template(template) => (
            Some(templates::look(&after, short, template)),
            template.hook,
        ),
        Styling::Layout(Layout::Off) => (None, None),
        Styling::Layout(chosen) => (Some(layout(&after, &pictures, &chosen)), None),
    };
    let mut commands = vec![copy];
    let mut skipped = Vec::new();
    if let Some(dressed) = dressed {
        if !pictures.is_empty() && dressed.skipped.len() == pictures.len() {
            let reasons: Vec<String> = dressed
                .skipped
                .iter()
                .map(|(item, why)| format!("{item}: {why}"))
                .collect();
            return Err(format!(
                "None of the Short's clips can take a vertical layout ({}).",
                reasons.join("; ")
            ));
        }
        after = made(&after, &dressed.command)
            .map_err(|why| why.to_string())?
            .0;
        skipped = dressed.skipped;
        commands.push(dressed.command);
    }
    let mut hooked = None;
    if let Some(ask) = hook
        && let Some(command) = hook_for(&after, short, ask, part)?
    {
        let (_, applied) = made(&after, &command).map_err(|why| why.to_string())?;
        hooked = applied.created.and_then(AnyId::typed::<ItemId>);
        commands.push(command);
    }
    if placing.queues() {
        commands.push(Command::QueueShort {
            sequence: short,
            source: Some((sequence, from)),
            hook: hooked,
            template: match styling {
                Styling::Template(template) => Some(template.id.clone()),
                Styling::Layout(_) => None,
            },
        });
    }
    Ok(Made {
        command: Command::Batch { commands },
        short,
        pictures,
        skipped,
        hook: hooked,
    })
}

/// The hook `ask` puts on `sequence`, in its own style and length or else
/// `part`'s, or none for blank words.
pub(crate) fn hook_for(
    model: &Model,
    sequence: SequenceId,
    ask: HookAsk<'_>,
    part: Option<templates::HookPart>,
) -> Result<Option<Command>, String> {
    if ask.text.trim().is_empty() {
        return Ok(None);
    }
    let style = ask
        .style
        .or(part.map(|part| part.style))
        .unwrap_or(HookStyle::Bold);
    let seconds = ask
        .seconds
        .or(part.map(|part| part.seconds))
        .unwrap_or(DEFAULT_HOOK_SECONDS);
    hook(model, sequence, ask.text, style, Some(seconds)).map(Some)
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

// ----- hooks ----------------------------------------------------------------

/// How a hook title looks. Each is centred, wraps at most of the frame's
/// width, and is bold enough to read on a phone at a glance.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HookStyle {
    /// White capitals in Anton, outlined in black, with a shadow.
    #[default]
    Bold,
    /// Black words in Archivo Black on a yellow plate.
    Plate,
    /// Yellow capitals in Anton with a thick black outline.
    Pop,
    /// White Anton with a black outline and a shadow, in the casing typed:
    /// "bad timing..." stays as it is.
    Classic,
}

impl HookStyle {
    /// The name a style goes by, the one [`HookStyle::named`] reads.
    pub fn name(self) -> &'static str {
        match self {
            HookStyle::Bold => "bold",
            HookStyle::Plate => "plate",
            HookStyle::Pop => "pop",
            HookStyle::Classic => "classic",
        }
    }

    /// The style a name gives: `bold`, `plate`, `pop` or `classic`.
    pub fn named(name: &str) -> Option<HookStyle> {
        match name {
            "bold" => Some(HookStyle::Bold),
            "plate" => Some(HookStyle::Plate),
            "pop" => Some(HookStyle::Pop),
            "classic" => Some(HookStyle::Classic),
            _ => None,
        }
    }

    /// The title these words make in this style.
    pub fn title(self, text: &str) -> Title {
        let yellow = Color::rgb(0xff, 0xd6, 0x00);
        let base = Title {
            content: text.to_owned(),
            font_size: HOOK_SIZE,
            font_weight: 400.0,
            align: TextAlign::Center,
            line_height: 1.1,
            max_width: 0.88,
            ..Title::default()
        };
        match self {
            HookStyle::Bold => Title {
                font_family: "Anton".to_owned(),
                case: TextCase::Upper,
                color: Color::WHITE,
                stroke_color: Color::BLACK,
                stroke_width: 0.006,
                shadow: true,
                ..base
            },
            HookStyle::Plate => Title {
                font_family: "Archivo Black".to_owned(),
                font_size: HOOK_SIZE * 0.8,
                color: Color::BLACK,
                shadow: false,
                plate: Some(yellow),
                ..base
            },
            HookStyle::Classic => Title {
                font_family: "Anton".to_owned(),
                font_size: HOOK_SIZE * 1.1,
                color: Color::WHITE,
                stroke_color: Color::BLACK,
                stroke_width: 0.007,
                shadow: true,
                ..base
            },
            HookStyle::Pop => Title {
                font_family: "Anton".to_owned(),
                case: TextCase::Upper,
                color: yellow,
                stroke_color: Color::BLACK,
                stroke_width: 0.011,
                shadow: true,
                ..base
            },
        }
    }
}

/// How long a hook stays up when no length is given, in seconds.
pub const DEFAULT_HOOK_SECONDS: f64 = 3.0;

/// A hook's cap height, as a share of the frame's height.
const HOOK_SIZE: f64 = 0.055;

/// Where a hook sits, down from centred, when no room shows above the
/// picture: the upper part of the frame, clear of the phone's own top bar.
const HOOK_HIGH: f64 = -0.36;

/// The least room above the picture, as a share of the frame's height, in
/// which a hook is set: less, and it goes over the picture instead.
const HOOK_ROOM: f64 = 1.0 / 8.0;

/// The edit that puts a hook on `sequence`: `text` as a title from its
/// very start for `seconds` (three when none, and no longer than the
/// timeline), above everything on it. It sits in the room above the first
/// picture when the picture leaves enough there, as a Fit layout made
/// smaller or lifted does, and high in the frame otherwise.
pub fn hook(
    model: &Model,
    sequence: SequenceId,
    text: &str,
    style: HookStyle,
    seconds: Option<f64>,
) -> Result<Command, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("A hook needs some words.".to_owned());
    }
    if model.sequences.get(sequence).is_none() {
        return Err("No such timeline.".to_owned());
    }
    let len = hook_len(model, sequence, seconds.unwrap_or(DEFAULT_HOOK_SECONDS))?;
    // Its own top lane, so the hook lands on `sequence` whether or not it
    // is the timeline showing; a busy lane gives one above it.
    let lane = model.lanes.index().of(sequence).map(|(id, _)| id).last();
    Ok(Command::AddTextClip {
        start: Tick::ZERO,
        len: Some(len),
        lane,
        above: true,
        offset_y: Some(hook_height(model, sequence)),
        title: Some(style.title(text)),
    })
}

/// How long a hook of `seconds` is on `sequence`: no longer than it.
pub(crate) fn hook_len(
    model: &Model,
    sequence: SequenceId,
    seconds: f64,
) -> Result<TickLen, String> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err("A hook's length must be above zero seconds.".to_owned());
    }
    let mut ticks = (seconds * TICKS_PER_SECOND as f64).round() as i64;
    let end = model.end_of(sequence).get();
    if end > 0 {
        ticks = ticks.min(end);
    }
    TickLen::new(ticks.max(1))
        .ok_or_else(|| "A hook's length must be above zero seconds.".to_owned())
}

/// Where a hook goes on `sequence`, down from centred: in the middle of
/// the room above its first picture, or high in the frame.
fn hook_height(model: &Model, sequence: SequenceId) -> f64 {
    let first = pictures_of(model, sequence)
        .into_iter()
        .filter_map(|item| Some((item, model.items.get(item)?)))
        .min_by_key(|(_, clip)| clip.start);
    let Some((item, clip)) = first else {
        return HOOK_HIGH;
    };
    let Ok(fit) = fit_of(model, item) else {
        return HOOK_HIGH;
    };
    let (_, fitted_h) = fit.fitted();
    let (_, frame_h) = fit.frame;
    let (_, base_y) = fit.base_centre();
    let scale = value_at(clip, KeyProperty::Scale, clip.offset);
    let offset_y = value_at(clip, KeyProperty::OffsetY, clip.offset);
    let top = base_y / frame_h + offset_y - fitted_h * scale / frame_h / 2.0;
    if top >= HOOK_ROOM {
        top / 2.0 - 0.5
    } else {
        HOOK_HIGH
    }
}
