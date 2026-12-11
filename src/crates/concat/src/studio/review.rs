// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Shorts queue as the window shows it: a row for each queued Short,
//! the count still to finish that the Shorts tab carries, what closing a
//! tab means for a Short in the queue, and the review screen that goes
//! through the queue one Short at a time.

use concat_doc::commands::Command;
use concat_doc::model::{Content, Model, QueueStatus, SequenceId};
use concat_doc::{Document, TICKS_PER_SECOND, Tick, TickDur};
use concat_host::shorts::{self, DEFAULT_BLUR, Fill, Layout, Read, Window, queue};

use super::{Confirm, Studio};
use crate::doc_view;
use crate::format::running_time;
use crate::i18n::{t, tf};
use crate::ui::{ReviewData, ShortRowData};

/// The review screen, while it is up: the Short on it, and the timeline
/// and playhead to go back to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Review {
    /// What showed before.
    pub back_to: Option<SequenceId>,
    /// Where its playhead was.
    pub back_at: f32,
    /// The Short on the screen.
    pub at: SequenceId,
}

/// The queued Shorts that are still there, in queue order.
pub(crate) fn queued_ids(model: &Model) -> Vec<SequenceId> {
    model
        .view
        .queue
        .iter()
        .map(|queued| queued.sequence)
        .filter(|sequence| model.sequences.contains(*sequence))
        .collect()
}

/// What to show instead of a timeline showing with no tab, which is how a
/// project saved while the review was up shows its Short: the first tab.
pub(crate) fn showing_without_tab(model: &Model) -> Option<Command> {
    let showing = model.view.showing?;
    if model.view.tabs.contains(&showing) {
        return None;
    }
    let first = *model.view.tabs.first()?;
    Some(Command::SelectTimeline { sequence: first })
}

/// The Shorts marked ready, in queue order.
pub(crate) fn ready_ids(model: &Model) -> Vec<SequenceId> {
    model
        .view
        .queue
        .iter()
        .filter(|queued| queued.status == QueueStatus::Ready)
        .map(|queued| queued.sequence)
        .filter(|sequence| model.sequences.contains(*sequence))
        .collect()
}

/// Where review opens: `wanted` when it is queued, else the first Short
/// not yet exported, else the first; none with an empty queue.
pub(crate) fn opening(model: &Model, wanted: Option<SequenceId>) -> Option<SequenceId> {
    let ids = queued_ids(model);
    if let Some(wanted) = wanted.filter(|wanted| ids.contains(wanted)) {
        return Some(wanted);
    }
    model
        .view
        .queue
        .iter()
        .find(|queued| queued.status != QueueStatus::Exported && ids.contains(&queued.sequence))
        .map(|queued| queued.sequence)
        .or_else(|| ids.first().copied())
}

/// The Short `by` places from `at` in queue order; none past either end.
pub(crate) fn step(model: &Model, at: SequenceId, by: i32) -> Option<SequenceId> {
    let ids = queued_ids(model);
    let here = ids.iter().position(|id| *id == at)?;
    let there = here.checked_add_signed(by as isize)?;
    ids.get(there).copied().filter(|_| there != here)
}

/// The Short to show once `gone` is deleted: the one after it, else the
/// one before; none when it was the last.
pub(crate) fn after_delete(model: &Model, gone: SequenceId) -> Option<SequenceId> {
    step(model, gone, 1).or_else(|| step(model, gone, -1))
}

/// The timeline review goes back to: `back_to` while it is there, else
/// the first tab, else the first timeline that is not a queued Short.
pub(crate) fn back_target(model: &Model, back_to: Option<SequenceId>) -> Option<SequenceId> {
    let queued = queued_ids(model);
    back_to
        .filter(|sequence| model.sequences.contains(*sequence))
        .or_else(|| model.view.tabs.first().copied())
        .or_else(|| {
            model
                .sequences
                .ids()
                .find(|sequence| !queued.contains(sequence))
        })
}

/// Seconds as a span of ticks, either way.
fn ticks(seconds: f32) -> TickDur {
    TickDur::new((f64::from(seconds) * TICKS_PER_SECOND as f64).round() as i64)
}

impl Studio {
    /// Opens the review screen at the queued Short `id`, or with an empty
    /// or unknown id at the first one left to finish.
    pub fn review_open(&mut self, id: &str) {
        let Some(at) = opening(self.doc(), id.parse().ok()) else {
            self.notify(&t("review.empty"), false);
            return;
        };
        let (back_to, back_at) = match self.review {
            Some(review) => (review.back_to, review.back_at),
            None => (doc_view::showing(self.doc()), self.playhead),
        };
        self.review = Some(Review {
            back_to,
            back_at,
            at,
        });
        self.review_show(at);
    }

    /// Puts the Short `at` on the review screen, from its start.
    fn review_show(&mut self, at: SequenceId) {
        self.selection.clear();
        self.pause();
        if let Some(review) = self.review.as_mut() {
            review.at = at;
        }
        if doc_view::showing(self.doc()) != Some(at) {
            self.apply(Command::ShowTimeline { sequence: at });
        }
        self.seek(0.0);
    }

    /// Leaves review for the timeline and playhead it came from.
    pub fn review_back(&mut self) {
        let Some(review) = self.review.take() else {
            return;
        };
        self.pause();
        self.selection.clear();
        if let Some(to) = back_target(self.doc(), review.back_to) {
            self.apply(Command::SelectTimeline { sequence: to });
        }
        self.seek(review.back_at);
    }

    /// The Short before (`by` -1) or after (+1); nothing past the ends.
    pub fn review_step(&mut self, by: i32) {
        let Some(review) = self.review else {
            return;
        };
        if let Some(next) = step(self.doc(), review.at, by) {
            self.review_show(next);
        }
    }

    /// Leaves review with the Short on screen in a tab of its own, for the
    /// whole editor.
    pub fn review_open_in_editor(&mut self) {
        let Some(review) = self.review.take() else {
            return;
        };
        self.apply(Command::SelectTimeline {
            sequence: review.at,
        });
    }

    /// Marks the Short on screen ready, or back to to-do when it is.
    pub fn review_mark_ready(&mut self) {
        let Some(review) = self.review else {
            return;
        };
        let Some(queued) = self
            .doc()
            .view
            .queue
            .iter()
            .find(|q| q.sequence == review.at)
        else {
            return;
        };
        let status = if queued.status == QueueStatus::Ready {
            QueueStatus::ToDo
        } else {
            QueueStatus::Ready
        };
        self.apply(Command::SetShortStatus {
            sequence: review.at,
            status,
        });
    }

    /// Asks before deleting the Short on screen.
    pub fn ask_review_delete(&mut self) {
        if let Some(review) = self.review {
            self.confirm = Some(Confirm::DeleteShort {
                sequence: review.at,
            });
        }
    }

    /// Deletes `sequence`, one undo step, and moves on to the next Short,
    /// or back when it was the last.
    pub(super) fn review_delete_now(&mut self, sequence: SequenceId) {
        let next = after_delete(self.doc(), sequence);
        if self.apply(Command::RemoveTimeline { sequence }).is_none()
            && self.doc().sequences.contains(sequence)
        {
            return;
        }
        match next {
            Some(next) if self.review.is_some() => self.review_show(next),
            _ => self.review_back(),
        }
    }

    /// Keeps the review screen on a Short that is there: after an undo
    /// takes the one on screen away, the first one left, or back.
    pub(super) fn review_follow(&mut self) {
        let Some(review) = self.review else {
            return;
        };
        if queued_ids(self.doc()).contains(&review.at) {
            return;
        }
        match opening(self.doc(), None) {
            Some(next) => self.review_show(next),
            None => self.review_back(),
        }
    }

    /// Applies the edit `make` works out for the Short on screen, or says
    /// why there is none.
    fn review_edit(
        &mut self,
        make: impl FnOnce(&Document<concat_doc::model::Model>, SequenceId) -> Result<Command, String>,
    ) {
        let Some(review) = self.review else {
            return;
        };
        match make(&self.document, review.at) {
            Ok(command) => {
                self.apply(command);
            }
            Err(why) => self.notify(&why, true),
        }
    }

    /// Dresses the Short on screen in the template at `index`, the old
    /// template's looks taken off.
    pub fn review_template(&mut self, index: i32) {
        let Some(review) = self.review else {
            return;
        };
        let Some(to) = usize::try_from(index)
            .ok()
            .and_then(|index| self.short_templates.get(index))
            .cloned()
        else {
            return;
        };
        let old = self
            .doc()
            .view
            .queue
            .iter()
            .find(|queued| queued.sequence == review.at)
            .and_then(|queued| queued.template.clone())
            .and_then(|id| self.short_templates.iter().find(|t| t.id == id).cloned());
        self.review_edit(|doc, short| queue::restyle(doc, short, &to, old.as_ref()));
    }

    /// Lays out every picture of the Short on screen: 0 off, 1 crop, 2 fit.
    pub fn review_layout(&mut self, index: i32) {
        let layout = match index {
            0 => Layout::Off,
            1 => Layout::Crop(Window::default()),
            2 => Layout::Fit {
                fill: Fill::Blur(DEFAULT_BLUR),
                size: 1.0,
                shift_y: 0.0,
                edge: None,
            },
            _ => return,
        };
        self.review_edit(|doc, short| queue::layout_all(doc, short, layout));
    }

    /// Writes the hook of the Short on screen; blank words take it away.
    pub fn review_hook(&mut self, text: &str, style: i32, seconds: f32) {
        let style = super::shorts::hook_style(style);
        self.review_edit(|doc, short| queue::set_hook(doc, short, text, style, f64::from(seconds)));
    }

    /// Moves the start of the Short on screen by `head` seconds (later is
    /// +) and its end by `tail`.
    pub fn review_trim(&mut self, head: f32, tail: f32) {
        use concat_doc::commands::Edge;
        for (edge, by) in [(Edge::Head, head), (Edge::Tail, tail)] {
            if by != 0.0 && by.is_finite() {
                self.review_edit(|doc, short| queue::trim(doc, short, edge, ticks(by)));
            }
        }
        if self.playhead > self.duration() {
            self.seek(0.0);
        }
    }

    /// Exports the Short on screen.
    pub fn review_export(&mut self) {
        if let Some(review) = self.review {
            self.handle(crate::panes::Msg::Export(
                crate::panes::export::ExportMsg::Shorts(vec![review.at]),
            ));
        }
    }

    /// Exports every Short marked ready, in queue order, one after
    /// another.
    pub fn shorts_export_ready(&mut self) {
        let ready = ready_ids(self.doc());
        if ready.is_empty() {
            self.notify(&t("shorts.noneReady"), false);
            return;
        }
        self.handle(crate::panes::Msg::Export(
            crate::panes::export::ExportMsg::Shorts(ready),
        ));
    }

    /// The review screen, as Slint shows it.
    pub(super) fn review_data(&self) -> ReviewData {
        let Some(review) = self.review else {
            return ReviewData::default();
        };
        let doc = self.doc();
        let ids = queued_ids(doc);
        let here = ids.iter().position(|id| *id == review.at).unwrap_or(0);
        let queued = doc.view.queue.iter().find(|q| q.sequence == review.at);
        let name = |sequence: SequenceId| {
            doc.sequences
                .get(sequence)
                .map_or_else(String::new, |s| s.name.clone())
        };
        let back = back_target(doc, review.back_to).map_or_else(String::new, name);
        let template = queued
            .and_then(|q| q.template.as_deref())
            .and_then(|id| self.short_templates.iter().position(|t| t.id == id))
            .map_or(-1, |at| at as i32);
        let layout = shorts::pictures_of(doc, review.at)
            .first()
            .map_or(-1, |item| match shorts::read(doc, *item, Tick::ZERO) {
                Ok(Read::Off) => 0,
                Ok(Read::Crop(_)) => 1,
                Ok(Read::Fit { .. }) => 2,
                _ => 3,
            });
        let hook = queued
            .and_then(|q| q.hook)
            .and_then(|hook| doc.items.get(hook))
            .and_then(|clip| match &clip.content {
                Content::Title(title) => Some((title.clone(), clip.len)),
                _ => None,
            });
        let (hook_text, hook_style, hook_seconds) = match hook {
            Some((title, len)) => {
                let style = (0..4)
                    .find(|style| {
                        let mut like = super::shorts::hook_style(*style).title(&title.content);
                        like.words.clone_from(&title.words);
                        like == title
                    })
                    .unwrap_or(0);
                (
                    title.content.clone(),
                    style,
                    (len.get() as f64 / TICKS_PER_SECOND as f64) as f32,
                )
            }
            None => (String::new(), 0, 3.0),
        };
        ReviewData {
            open: true,
            id: review.at.to_string().into(),
            name: name(review.at).into(),
            position: tf("review.position", &[&(here + 1), &ids.len()]).into(),
            back: tf("review.back", &[&back]).into(),
            length: running_time(doc.end_of(review.at).display_seconds()).into(),
            status: queued.map_or(0, |q| status_number(q.status)),
            template,
            layout,
            hook_text: hook_text.into(),
            hook_style,
            hook_seconds,
            has_prev: here > 0,
            has_next: here + 1 < ids.len(),
        }
    }
}

/// How many Shorts in the queue are not yet exported.
pub(crate) fn shorts_left(model: &Model) -> usize {
    model
        .view
        .queue
        .iter()
        .filter(|queued| queued.status != QueueStatus::Exported)
        .count()
}

/// The number the window gives a status.
fn status_number(status: QueueStatus) -> i32 {
    match status {
        QueueStatus::ToDo => 0,
        QueueStatus::Ready => 1,
        QueueStatus::Exported => 2,
    }
}

/// A row for each Short in the queue, in its order.
pub(crate) fn queue_rows(model: &Model) -> Vec<ShortRowData> {
    model
        .view
        .queue
        .iter()
        .filter_map(|queued| {
            let sequence = model.sequences.get(queued.sequence)?;
            let length = model.end_of(queued.sequence).display_seconds();
            let from = queued.source.map_or_else(String::new, |(_, at)| {
                tf("shorts.fromTime", &[&running_time(at.display_seconds())])
            });
            Some(ShortRowData {
                id: queued.sequence.to_string().into(),
                name: sequence.name.as_str().into(),
                length: running_time(length).into(),
                from: from.into(),
                status: status_number(queued.status),
            })
        })
        .collect()
}

impl super::Studio {
    /// What closing the tab of `sequence` does; see [`close_tab`].
    pub fn close_tab_command(&self, sequence: SequenceId) -> Command {
        close_tab(self.doc(), sequence)
    }
}

/// What closing the tab of `sequence` does: a Short in the queue only
/// leaves the tab row, since the queue still holds it; any other
/// timeline is deleted, as it always was.
pub(crate) fn close_tab(model: &Model, sequence: SequenceId) -> Command {
    if model
        .view
        .queue
        .iter()
        .any(|queued| queued.sequence == sequence)
    {
        Command::CloseTab { sequence }
    } else {
        Command::RemoveTimeline { sequence }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc_view::{self, bench::Bench};
    use concat_doc::model::MediaKind;

    /// A Bench with a ten second clip, and the first four seconds of it
    /// made a Short in the queue, not shown.
    fn queued() -> (Bench, SequenceId, SequenceId) {
        let mut bench = Bench::new();
        let lane = bench.main_lane();
        let media = bench.add_media("game.mov", MediaKind::Video, 10.0);
        bench.add_clip(media, lane, 0.0);
        let edit = doc_view::showing(bench.doc()).expect("a timeline");
        let short = bench
            .apply(&Command::DuplicateTimeline {
                sequence: edit,
                span: Some((doc_view::tick(2.0), doc_view::tick(6.0))),
                frame: None,
                name: Some("Short 1".into()),
                show: false,
            })
            .created
            .and_then(|id| id.typed::<SequenceId>())
            .expect("a Short");
        bench.apply(&Command::QueueShort {
            sequence: short,
            source: Some((edit, doc_view::tick(2.0))),
            hook: None,
            template: None,
        });
        (bench, edit, short)
    }

    /// [`queued`] with two more Shorts after the first.
    fn three() -> (Bench, SequenceId, [SequenceId; 3]) {
        let (mut bench, edit, first) = queued();
        let mut more = Vec::new();
        for from in [4.0, 7.0] {
            let short = bench
                .apply(&Command::DuplicateTimeline {
                    sequence: edit,
                    span: Some((doc_view::tick(from), doc_view::tick(from + 2.0))),
                    frame: None,
                    name: None,
                    show: false,
                })
                .created
                .and_then(|id| id.typed::<SequenceId>())
                .expect("a Short");
            bench.apply(&Command::QueueShort {
                sequence: short,
                source: None,
                hook: None,
                template: None,
            });
            more.push(short);
        }
        (bench, edit, [first, more[0], more[1]])
    }

    #[test]
    fn review_back_returns_to_the_timeline_that_was_showing() {
        let (mut bench, edit, [first, ..]) = three();
        assert_eq!(opening(bench.doc(), None), Some(first));
        bench.apply(&Command::ShowTimeline { sequence: first });
        assert_eq!(back_target(bench.doc(), Some(edit)), Some(edit));
        // The edit deleted meanwhile: the first tab, or a timeline that is
        // not a Short.
        bench.apply(&Command::RemoveTimeline { sequence: edit });
        assert_ne!(back_target(bench.doc(), Some(edit)), Some(edit));
    }

    #[test]
    fn review_steps_in_queue_order_and_stops_at_the_ends() {
        let (bench, _, [a, b, c]) = three();
        let doc = bench.doc();
        assert_eq!(step(doc, a, 1), Some(b));
        assert_eq!(step(doc, b, 1), Some(c));
        assert_eq!(step(doc, c, 1), None, "the end");
        assert_eq!(step(doc, a, -1), None, "the start");
        assert_eq!(step(doc, c, -1), Some(b));
        assert_eq!(opening(doc, Some(c)), Some(c));
    }

    #[test]
    fn review_opens_at_the_first_short_left_to_finish() {
        let (mut bench, _, [a, b, _]) = three();
        bench.apply(&Command::SetShortStatus {
            sequence: a,
            status: QueueStatus::Exported,
        });
        assert_eq!(opening(bench.doc(), None), Some(b));
    }

    #[test]
    fn export_all_ready_takes_only_the_ready_ones_in_order() {
        let (mut bench, _, [a, b, c]) = three();
        for short in [c, a] {
            bench.apply(&Command::SetShortStatus {
                sequence: short,
                status: QueueStatus::Ready,
            });
        }
        assert_eq!(ready_ids(bench.doc()), vec![a, c]);
        let _ = b;
    }

    #[test]
    fn a_project_saved_mid_review_opens_on_a_tab() {
        let (mut bench, edit, [first, ..]) = three();
        assert_eq!(
            showing_without_tab(bench.doc()),
            None,
            "the edit has its tab"
        );
        bench.apply(&Command::ShowTimeline { sequence: first });
        assert_eq!(
            showing_without_tab(bench.doc()),
            Some(Command::SelectTimeline { sequence: edit })
        );
    }

    #[test]
    fn deleting_the_last_short_leaves_review() {
        let (mut bench, _, [a, b, c]) = three();
        assert_eq!(after_delete(bench.doc(), b), Some(c), "the next one");
        assert_eq!(after_delete(bench.doc(), c), Some(b), "else the one before");
        bench.apply(&Command::RemoveTimeline { sequence: b });
        bench.apply(&Command::RemoveTimeline { sequence: c });
        assert_eq!(after_delete(bench.doc(), a), None, "the last: back");
    }

    #[test]
    fn queueing_leaves_the_edit_where_it_was() {
        let (bench, edit, short) = queued();
        let doc = bench.doc();
        assert_eq!(doc.view.showing, Some(edit));
        assert_eq!(doc.view.tabs, vec![edit]);
        assert_eq!(shorts_left(doc), 1);
        let rows = queue_rows(doc);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id.as_str(), short.to_string());
        assert_eq!(rows[0].name.as_str(), "Short 1");
        assert_eq!(rows[0].length.as_str(), "0:04");
        assert_eq!(rows[0].status, 0);
    }

    #[test]
    fn an_exported_short_is_no_longer_left() {
        let (mut bench, _, short) = queued();
        bench.apply(&Command::SetShortStatus {
            sequence: short,
            status: QueueStatus::Exported,
        });
        assert_eq!(shorts_left(bench.doc()), 0);
        assert_eq!(queue_rows(bench.doc())[0].status, 2);
    }

    #[test]
    fn closing_a_queued_shorts_tab_keeps_it() {
        let (mut bench, edit, short) = queued();
        bench.apply(&Command::SelectTimeline { sequence: short });
        let close = close_tab(bench.doc(), short);
        assert!(matches!(close, Command::CloseTab { .. }), "{close:?}");
        bench.apply(&close);
        let doc = bench.doc();
        assert!(doc.sequences.get(short).is_some(), "the Short stays");
        assert!(!doc.view.tabs.contains(&short));
        assert_eq!(doc.view.showing, Some(edit));
        assert_eq!(shorts_left(doc), 1);
        // Any other timeline's tab still deletes it.
        assert!(matches!(
            close_tab(doc, edit),
            Command::RemoveTimeline { .. }
        ));
    }
}
