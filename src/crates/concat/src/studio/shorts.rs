// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Shorts section: a landscape clip laid out for a vertical frame.
//! What a layout is, and the edits that make one, are
//! `concat_host::shorts`'s, shared with the API and the agents; this only
//! reads the selected clip into the `Shorts` global and turns the panel's
//! presses and drags into those edits.

use concat_host::shorts::{self, DEFAULT_BLUR, DEFAULT_GLIDE, Layout, Move, Read, Window};

use super::*;

/// How wide the source picture is decoded for the panel.
const STILL_WIDTH: u32 = 320;

impl Studio {
    /// The clip the section shows and drags: the selected one, or with
    /// several selected the first picture among them. None on a locked
    /// lane, which takes no edits.
    fn shorts_target(&self) -> Option<(ItemId, &Item)> {
        self.selection.iter().find_map(|id| {
            let item = doc_view::parse::<ItemId>(id)?;
            let clip = self.clip(id)?;
            (!self.lane_locked(clip.lane) && shorts::read(self.doc(), item, clip.offset).is_ok())
                .then_some((item, clip))
        })
    }

    /// Every selected clip a layout pressed goes to: those not on a
    /// locked lane.
    fn shorts_selection(&self) -> Vec<ItemId> {
        self.selection
            .iter()
            .filter_map(|id| {
                let clip = self.clip(id)?;
                (!self.lane_locked(clip.lane)).then(|| doc_view::parse::<ItemId>(id))?
            })
            .collect()
    }

    /// The playhead on the target clip's content time, held inside it.
    fn shorts_at(&self, clip: &Item) -> Tick {
        doc_view::content_at(clip, doc_view::tick(f64::from(self.playhead)))
    }

    /// The `Shorts` global: whether the selection can take a layout, the
    /// one it shows, its window drawn over the source, and the source.
    pub fn publish_shorts(&self, app: &App) {
        let g = app.global::<Shorts>();
        let Some((item, clip)) = self.shorts_target() else {
            g.set_has(false);
            return;
        };
        let model = self.doc();
        let at = self.shorts_at(clip);
        let Ok(read) = shorts::read(model, item, at) else {
            g.set_has(false);
            return;
        };
        g.set_has(true);
        g.set_panning(shorts::pans(clip));
        let fit = shorts::fit_of(model, item).ok();
        if let Some(fit) = fit {
            g.set_max_zoom(fit.max_zoom() as f32);
        }
        let file = self.shorts_file(clip);
        if let Some((_, (w, h))) = &file {
            g.set_source_aspect((w / h) as f32);
        }
        match read {
            Read::Off => g.set_layout(0),
            Read::Crop(window) => {
                g.set_layout(1);
                g.set_zoom(window.zoom as f32);
                if let Some(fit) = fit {
                    let [x, y, w, h] = box_of(clip, fit, window);
                    g.set_box_x(x as f32);
                    g.set_box_y(y as f32);
                    g.set_box_w(w as f32);
                    g.set_box_h(h as f32);
                }
            }
            Read::FitBlur {
                blur,
                zoom,
                shift_y,
            } => {
                g.set_layout(2);
                g.set_blur(blur as f32);
                g.set_fit_zoom(zoom as f32);
                g.set_shift(shift_y as f32);
            }
            Read::Custom => g.set_layout(3),
        }
        if !self.playing && g.get_open() {
            // No picture is shown rather than the last clip's.
            let image = file
                .as_ref()
                .and_then(|(path, _)| self.shorts_still(clip, path));
            g.set_source(image.unwrap_or_default());
        }
    }

    /// The clip's file and its picture size, when it has both.
    fn shorts_file(&self, clip: &Item) -> Option<(String, (f64, f64))> {
        let media = doc_view::media_of(self.doc(), clip)?;
        let size = media.size?;
        Some((
            media.path.clone(),
            (f64::from(size.width.get()), f64::from(size.height.get())),
        ))
    }

    /// The source under the playhead, decoded small on this thread and
    /// kept until the playhead moves a tenth of a second or the clip
    /// changes file; a file that will not decode is kept as no picture,
    /// so it is not tried again on every publish.
    fn shorts_still(&self, clip: &Item, path: &str) -> Option<slint::Image> {
        let seconds = doc_view::source_second(clip, f64::from(self.playhead)).max(0.0);
        let key = (seconds * 10.0).round() as i64;
        if let Some((held, when, image)) = self.shorts_still.borrow().as_ref()
            && held == path
            && *when == key
        {
            return image.clone();
        }
        let image = match concat_host::media::still_at(path, seconds, STILL_WIDTH) {
            Ok(frame) => Some(crate::host::image_of(&frame)),
            Err(error) => {
                log::warn!("shorts: no picture of {path} at {seconds:.2}s: {error}");
                None
            }
        };
        *self.shorts_still.borrow_mut() = Some((path.to_owned(), key, image.clone()));
        image
    }

    /// The section came up: the source is decoded afresh on the publish
    /// that follows, rather than a picture kept from before.
    pub fn shorts_opened(&mut self) {
        *self.shorts_still.get_mut() = None;
    }

    /// A layout pressed: 0 Off, 1 Crop, 2 Fit + blur, on every selected
    /// clip that can take it. Crop and Fit + blur keep the window or the
    /// knobs the clip already has.
    pub fn shorts_choose(&mut self, index: i32) {
        // Pressing the layout already shown changes nothing: applying it
        // again would clear the clip's pans.
        let shown = match self.shorts_read_now() {
            Some(Read::Off) => 0,
            Some(Read::Crop(_)) => 1,
            Some(Read::FitBlur { .. }) => 2,
            _ => -1,
        };
        if index == shown {
            return;
        }
        let layout = match index {
            0 => Layout::Off,
            1 => Layout::Crop(self.shorts_window_now().unwrap_or_default()),
            2 => match self.shorts_read_now() {
                Some(Read::FitBlur {
                    blur,
                    zoom,
                    shift_y,
                }) => Layout::FitBlur {
                    blur,
                    zoom,
                    shift_y,
                },
                _ => Layout::FitBlur {
                    blur: DEFAULT_BLUR,
                    zoom: 1.0,
                    shift_y: 0.0,
                },
            },
            _ => return,
        };
        let items = self.shorts_selection();
        self.shorts_apply_layout(&items, &layout);
    }

    /// A layout on these clips, when any can take it.
    fn shorts_apply_layout(&mut self, items: &[ItemId], layout: &Layout) {
        let applied = shorts::layout(self.doc(), items, layout);
        if !applied.is_empty() {
            self.apply(applied.command);
        }
    }

    /// The layout the target clip shows at the playhead.
    fn shorts_read_now(&self) -> Option<Read> {
        let (item, clip) = self.shorts_target()?;
        shorts::read(self.doc(), item, self.shorts_at(clip)).ok()
    }

    /// The window the target clip shows at the playhead, when cropped.
    fn shorts_window_now(&self) -> Option<Window> {
        match self.shorts_read_now()? {
            Read::Crop(window) => Some(window),
            _ => None,
        }
    }

    /// The box dragged to a centre - shares of the whole source - and a
    /// zoom. Without pans it moves the clip's one window; once the clip
    /// pans, it changes the key at the playhead. A drag is one undo step.
    pub fn shorts_drag(&mut self, x: f32, y: f32, zoom: f32) {
        let Some((item, clip)) = self.shorts_target() else {
            return;
        };
        let at = self.shorts_at(clip);
        let window = window_from_source(clip, f64::from(x), f64::from(y), f64::from(zoom));
        let command = if shorts::pans(clip) {
            match shorts::key_window(self.doc(), item, at, window) {
                Ok(command) => command,
                Err(why) => {
                    log::warn!("shorts: {why}");
                    return;
                }
            }
        } else {
            let applied = shorts::layout(self.doc(), &[item], &Layout::Crop(window));
            if applied.is_empty() {
                return;
            }
            applied.command
        };
        self.apply_knob("shorts-window".to_owned(), command);
    }

    /// The box back to the middle, its zoom kept.
    pub fn shorts_centre(&mut self) {
        let zoom = self.shorts_window_now().map_or(1.0, |w| w.zoom);
        let Some((_, clip)) = self.shorts_target() else {
            return;
        };
        let (x, y) = source_of_window(
            clip,
            Window {
                x: 0.5,
                y: 0.5,
                zoom,
            },
        );
        self.shorts_drag(x as f32, y as f32, zoom as f32);
    }

    /// A pan to the window as it is, at the playhead: what the box then
    /// drags.
    pub fn shorts_add_pan(&mut self) {
        let Some(window) = self.shorts_window_now() else {
            return;
        };
        let Some((item, _)) = self.shorts_target() else {
            return;
        };
        let moved = Move {
            time: doc_view::tick(f64::from(self.playhead)),
            window,
            glide: DEFAULT_GLIDE,
        };
        match shorts::pan(self.doc(), item, &[moved]) {
            Ok(command) => {
                self.apply(command);
            }
            Err(why) => log::warn!("shorts: {why}"),
        }
    }

    /// The target clip's layout on the other picture clips on its lane,
    /// as one undo step. Pans are neither copied nor cleared: a clip that
    /// pans keeps its own, since each clip's action is its own.
    pub fn shorts_apply_to_lane(&mut self) {
        let Some((target, clip)) = self.shorts_target() else {
            return;
        };
        let lane = clip.lane;
        if self.lane_locked(lane) {
            return;
        }
        let layout = match self.shorts_read_now() {
            Some(Read::Crop(window)) => Layout::Crop(window),
            Some(Read::FitBlur {
                blur,
                zoom,
                shift_y,
            }) => Layout::FitBlur {
                blur,
                zoom,
                shift_y,
            },
            Some(Read::Off) => Layout::Off,
            _ => return,
        };
        let items: Vec<ItemId> = doc_view::on_lane(self.doc(), lane)
            .filter(|(id, item)| *id != target && !shorts::pans(item))
            .map(|(id, _)| id)
            .collect();
        self.shorts_apply_layout(&items, &layout);
    }

    /// Fit + blur's knobs on the selected clips. A drag is one undo step.
    pub fn shorts_set_blur(&mut self, blur: f32, zoom: f32, shift: f32) {
        let layout = Layout::FitBlur {
            blur: f64::from(blur),
            zoom: f64::from(zoom),
            shift_y: f64::from(shift),
        };
        let applied = shorts::layout(self.doc(), &self.shorts_selection(), &layout);
        if !applied.is_empty() {
            self.apply_knob("shorts-blur".to_owned(), applied.command);
        }
    }
}

/// The crop a clip has, as its four edges; none is nothing cut.
fn crop_of(clip: &Item) -> [f64; 4] {
    clip.picture
        .crop
        .map_or([0.0; 4], |c| [c.left, c.top, c.right, c.bottom])
}

/// A window's centre as the panel's unflipped still shows it, or back:
/// the window is measured on the picture as seen, which a flip mirrors
/// inside the crop.
fn unflip(clip: &Item, x: f64, y: f64) -> (f64, f64) {
    (
        if clip.picture.flip_h { 1.0 - x } else { x },
        if clip.picture.flip_v { 1.0 - y } else { y },
    )
}

/// The box a window draws over the whole source: left, top, width and
/// height as shares of it. The window is measured in the cropped picture,
/// the box in the whole one.
fn box_of(clip: &Item, fit: shorts::Fit, window: Window) -> [f64; 4] {
    let [left, top, right, bottom] = crop_of(clip);
    let (cw, ch) = fit.source;
    let (fw, fh) = fit.frame;
    // The largest box of the frame's shape in the cropped picture, then
    // `zoom` times smaller, as shares of the cropped picture.
    let (mut w, mut h) = if cw / ch > fw / fh {
        ((fw / fh) * ch / cw, 1.0)
    } else {
        (1.0, (fh / fw) * cw / ch)
    };
    let zoom = window.zoom.max(1.0);
    w /= zoom;
    h /= zoom;
    // Into the whole picture's shares.
    let span_x = (1.0 - left - right).max(0.0);
    let span_y = (1.0 - top - bottom).max(0.0);
    let (wx, wy) = unflip(clip, window.x, window.y);
    let cx = left + wx * span_x;
    let cy = top + wy * span_y;
    let (bw, bh) = (w * span_x, h * span_y);
    [cx - bw / 2.0, cy - bh / 2.0, bw, bh]
}

/// A window from a box centre given as shares of the whole source.
fn window_from_source(clip: &Item, x: f64, y: f64, zoom: f64) -> Window {
    let [left, top, right, bottom] = crop_of(clip);
    let span_x = (1.0 - left - right).max(1e-6);
    let span_y = (1.0 - top - bottom).max(1e-6);
    let (x, y) = unflip(clip, (x - left) / span_x, (y - top) / span_y);
    Window { x, y, zoom }
}

/// A window's centre as shares of the whole source.
fn source_of_window(clip: &Item, window: Window) -> (f64, f64) {
    let [left, top, right, bottom] = crop_of(clip);
    let (x, y) = unflip(clip, window.x, window.y);
    (
        left + x * (1.0 - left - right),
        top + y * (1.0 - top - bottom),
    )
}
