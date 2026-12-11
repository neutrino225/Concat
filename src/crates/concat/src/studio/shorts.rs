// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Shorts section: a landscape clip laid out for a vertical frame.
//! What a layout is, and the edits that make one, are
//! `concat_host::shorts`'s, shared with the API and the agents; this only
//! reads the selected clip into the `Shorts` global and turns the panel's
//! presses and drags into those edits.

use concat_host::shorts::templates::{self, HookPart, ShortTemplate};
use concat_host::shorts::{
    self, DEFAULT_BLUR, DEFAULT_GLIDE, Fill, HookStyle, Layout, Move, Read, Window,
};

use concat_doc::model::Edge;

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
        let names: Vec<slint::SharedString> = self
            .short_templates
            .iter()
            .map(|template| template.name.as_str().into())
            .collect();
        g.set_templates(slint::ModelRc::new(slint::VecModel::from(names)));
        g.set_template(self.short_template_index() as i32);
        let on_short = self.showing_vertical();
        g.set_on_short(on_short);
        g.set_can_new(!on_short && self.shorts_span().is_some());
        {
            // The hook look follows the template picked, until it is set
            // by hand; the words go once New Short has used them.
            let mut panel = self.shorts_panel.borrow_mut();
            let template = self.short_template();
            let id = template.map(|template| template.id.clone());
            if panel.hook_from != id {
                if let Some(part) = template.and_then(|template| template.hook) {
                    g.set_hook_style(hook_index(part.style));
                    g.set_hook_seconds(part.seconds as f32);
                }
                panel.hook_from = id;
            }
            if std::mem::take(&mut panel.hook_used) {
                g.set_hook_text(slint::SharedString::new());
            }
        }
        g.set_from_marks(self.marked().is_some());
        g.set_can_hook(doc_view::showing(self.doc()).is_some());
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
            Read::Fit {
                fill,
                size,
                shift_y,
                edge,
            } => {
                g.set_layout(2);
                g.set_edge_on(edge.is_some());
                if let Some(edge) = edge {
                    g.set_edge_colour(doc_view::to_slint(edge.color));
                    g.set_edge_width(edge.width as f32);
                }
                match fill {
                    Fill::Blur(amount) => {
                        g.set_fill(0);
                        g.set_amount(amount as f32);
                    }
                    Fill::Ambient(amount) => {
                        g.set_fill(1);
                        g.set_amount(amount as f32);
                    }
                    Fill::Colour(colour) => {
                        g.set_fill(2);
                        g.set_fill_colour(doc_view::to_slint(colour));
                    }
                }
                g.set_size(size as f32);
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

    /// A layout pressed: 0 Off, 1 Crop, 2 Fit, on every selected clip
    /// that can take it. Crop and Fit keep the window or the knobs the
    /// clip already has.
    pub fn shorts_choose(&mut self, index: i32) {
        // Pressing the layout already shown changes nothing: applying it
        // again would clear the clip's pans.
        let shown = match self.shorts_read_now() {
            Some(Read::Off) => 0,
            Some(Read::Crop(_)) => 1,
            Some(Read::Fit { .. }) => 2,
            _ => -1,
        };
        if index == shown {
            return;
        }
        let layout = match index {
            0 => Layout::Off,
            1 => Layout::Crop(self.shorts_window_now().unwrap_or_default()),
            2 => match self.shorts_read_now() {
                Some(Read::Fit {
                    fill,
                    size,
                    shift_y,
                    edge,
                }) => Layout::Fit {
                    fill,
                    size,
                    shift_y,
                    edge,
                },
                _ => Layout::Fit {
                    fill: Fill::Blur(DEFAULT_BLUR),
                    size: 1.0,
                    shift_y: 0.0,
                    edge: None,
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
            Some(Read::Fit {
                fill,
                size,
                shift_y,
                edge,
            }) => Layout::Fit {
                fill,
                size,
                shift_y,
                edge,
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

    /// The stretch a new Short is made from: In to Out when both are set,
    /// else from the first selected clip's start to the last one's end.
    pub fn shorts_span(&self) -> Option<(f32, f32)> {
        if let Some(marked) = self.marked() {
            return Some(marked);
        }
        let spans: Vec<(Tick, Tick)> = self
            .selection
            .iter()
            .filter_map(|id| self.clip(id))
            .map(|clip| (clip.start, doc_view::end(clip)))
            .collect();
        let from = spans.iter().map(|(start, _)| *start).min()?;
        let to = spans.iter().map(|(_, end)| *end).max()?;
        (to > from).then(|| (from.display_seconds() as f32, to.display_seconds() as f32))
    }

    /// New Short: the stretch [`Studio::shorts_span`] gives, copied into a
    /// 1080x1920 timeline of its own with the chosen template on (a crop
    /// that fills the frame without one) and the hook - in `look`, the
    /// panel's style and seconds, or else the template's - shown in its
    /// tab and put in the Shorts queue, as one undo step. The edit is not
    /// touched, so a Short can be exported, or several made, without it.
    /// Not from a timeline that is already vertical: that would copy a
    /// Short into another.
    pub fn shorts_new(&mut self, hook: &str, look: Option<(i32, f32)>) {
        let Some((made, name)) = self.shorts_make(hook, look, shorts::Placing::QueueAndShow) else {
            return;
        };
        self.selection = made
            .pictures
            .first()
            .map(ToString::to_string)
            .into_iter()
            .collect();
        self.seek(0.0);
        self.notify(&tf("shorts.made", &[&name]), false);
    }

    /// Add to Shorts queue: the Short New Short would make, put in the
    /// queue without showing it, so editing the full video goes on where
    /// it was - the same timeline, playhead and selection.
    pub fn shorts_queue(&mut self, hook: &str, look: Option<(i32, f32)>) {
        // The batch selects the hook it adds, on a timeline that is not
        // showing, which would leave nothing selected here.
        let selection = self.selection.clone();
        if let Some((_, name)) = self.shorts_make(hook, look, shorts::Placing::Queue) {
            self.selection = selection;
            self.notify(&tf("shorts.queued", &[&name]), false);
        }
    }

    /// Makes the Short of [`Studio::shorts_span`] as `placing` says, one
    /// undo step; what was made and its name, or nothing when it was
    /// refused, which has been said.
    fn shorts_make(
        &mut self,
        hook: &str,
        look: Option<(i32, f32)>,
        placing: shorts::Placing,
    ) -> Option<(shorts::Made, String)> {
        if self.showing_vertical() {
            self.notify(&t("shorts.newOnShort"), true);
            return None;
        }
        let Some((from, to)) = self.shorts_span() else {
            self.notify(&t("shorts.markFirst"), true);
            return None;
        };
        let doc = self.doc();
        let sequence = doc_view::showing(doc)?;
        let (Some(start), Some(end)) = (
            Tick::from_display_seconds(f64::from(from)),
            Tick::from_display_seconds(f64::from(to)),
        ) else {
            return None;
        };
        let source = doc.sequences.get(sequence).map(|s| s.frame.clone())?;
        let frame = shorts::short_frame(&source, None).ok()?;
        let name = shorts::next_name(doc);
        let template = self.short_template().cloned();
        let styling = match &template {
            Some(template) => shorts::Styling::Template(template),
            None => shorts::Styling::Layout(Layout::Crop(Window::default())),
        };
        let ask = shorts::HookAsk {
            text: hook,
            style: look.map(|(style, _)| hook_style(style)),
            seconds: look.map(|(_, seconds)| f64::from(seconds)),
        };
        let made = shorts::make(
            &self.document,
            sequence,
            (start, end),
            frame,
            Some(&name),
            styling,
            Some(ask),
            placing,
        );
        let made = match made {
            Ok(made) => made,
            Err(why) => {
                self.notify(&why, true);
                return None;
            }
        };
        self.apply(made.command.clone())?;
        if !hook.trim().is_empty() {
            self.shorts_panel.get_mut().hook_used = true;
        }
        Some((made, name))
    }

    /// Whether the timeline showing is already vertical: a Short, or an
    /// edit made upright.
    pub(super) fn showing_vertical(&self) -> bool {
        let doc = self.doc();
        doc_view::showing(doc)
            .and_then(|sequence| doc.sequences.get(sequence))
            .is_some_and(|sequence| sequence.frame.height.get() > sequence.frame.width.get())
    }

    /// Where in the list the template New Short puts on stands: the one
    /// the preferences name, else the first.
    fn short_template_index(&self) -> usize {
        self.prefs
            .short_template
            .as_deref()
            .and_then(|id| self.short_templates.iter().position(|t| t.id == id))
            .unwrap_or(0)
    }

    /// The template New Short puts on.
    fn short_template(&self) -> Option<&ShortTemplate> {
        self.short_templates.get(self.short_template_index())
    }

    /// A template picked for New Short, remembered for next time.
    pub fn shorts_pick_template(&mut self, index: i32) {
        let Some(template) = usize::try_from(index)
            .ok()
            .and_then(|index| self.short_templates.get(index))
        else {
            return;
        };
        self.prefs.short_template = Some(template.id.clone());
        self.prefs.save(&self.host.dirs);
    }

    /// Save as template: the selected clip's layout and effects, with the
    /// panel's hook look, under `name`; then it is the one New Short uses.
    pub fn shorts_save_template(&mut self, name: &str, style: i32, seconds: f32) {
        let Some((item, _)) = self.shorts_target() else {
            self.notify(&t("shorts.templatePick"), true);
            return;
        };
        let hook = HookPart {
            style: hook_style(style),
            seconds: f64::from(seconds),
        };
        let saved = templates::from_clip(self.doc(), item, name, Some(hook))
            .and_then(|template| templates::save(&self.host.dirs.config, &template));
        match saved {
            Ok(saved) => {
                self.short_templates = templates::all(&self.host.dirs.config);
                self.prefs.short_template = Some(saved.id.clone());
                self.prefs.save(&self.host.dirs);
                self.notify(&tf("shorts.templateSaved", &[&saved.name]), false);
            }
            Err(why) => self.notify(&why, true),
        }
    }

    /// A hook on the timeline showing: `text` from its start for
    /// `seconds`, in the look `style` numbers (0 bold, 1 plate, 2 pop).
    /// The title is selected, so its own panel restyles it.
    pub fn shorts_add_hook(&mut self, text: &str, style: i32, seconds: f32) {
        let Some(sequence) = doc_view::showing(self.doc()) else {
            return;
        };
        let style = hook_style(style);
        let command =
            match shorts::hook(self.doc(), sequence, text, style, Some(f64::from(seconds))) {
                Ok(command) => command,
                Err(why) => {
                    self.notify(&why, true);
                    return;
                }
            };
        if let Some(title) = self.apply(command) {
            self.selection = vec![title.to_string()];
        }
    }

    /// Fit's knobs on the selected clips: `fill` 0 blur, 1 ambient, 2 one
    /// colour, and the line round the picture when `edge` is on. A drag
    /// is one undo step.
    pub fn shorts_set_fit(&mut self, fit: FitKnobs) {
        let FitKnobs {
            fill,
            amount,
            colour,
            size,
            shift,
            edge,
            edge_colour,
            edge_width,
        } = fit;
        let amount = f64::from(amount);
        let fill = match fill {
            1 => Fill::Ambient(amount),
            2 => Fill::Colour(doc_view::from_slint(colour)),
            _ => Fill::Blur(amount),
        };
        let layout = Layout::Fit {
            fill,
            size: f64::from(size),
            shift_y: f64::from(shift),
            edge: edge.then(|| Edge {
                color: doc_view::from_slint(edge_colour),
                width: f64::from(edge_width),
            }),
        };
        let applied = shorts::layout(self.doc(), &self.shorts_selection(), &layout);
        if !applied.is_empty() {
            self.apply_knob("shorts-fit".to_owned(), applied.command);
        }
    }
}

/// The Fit knobs as the panel reports them, in one go.
pub struct FitKnobs {
    /// 0 blur, 1 ambient, 2 one colour.
    pub fill: i32,
    /// A blur's or glow's softness.
    pub amount: f32,
    /// A colour fill's colour.
    pub colour: slint::Color,
    /// The picture's size over its fitted size.
    pub size: f32,
    /// Its shift down.
    pub shift: f32,
    /// Whether a line runs round it.
    pub edge: bool,
    /// The line's colour.
    pub edge_colour: slint::Color,
    /// Its thickness, a share of the frame's height.
    pub edge_width: f32,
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

/// The Shorts panel's own fields, as last given from here: the template
/// whose hook look they were set to, and whether New Short used the hook's
/// words, which empties them for the next Short.
#[derive(Default)]
pub struct ShortsPanel {
    hook_from: Option<String>,
    hook_used: bool,
}

/// Where the panel numbers a hook look; see [`hook_style`].
fn hook_index(style: HookStyle) -> i32 {
    match style {
        HookStyle::Bold => 0,
        HookStyle::Plate => 1,
        HookStyle::Pop => 2,
        HookStyle::Classic => 3,
    }
}

/// The hook look the panel numbers: 0 bold, 1 plate, 2 pop, 3 classic.
pub(super) fn hook_style(style: i32) -> HookStyle {
    match style {
        1 => HookStyle::Plate,
        2 => HookStyle::Pop,
        3 => HookStyle::Classic,
        _ => HookStyle::Bold,
    }
}
