// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
//! In and Out: a stretch of the timeline showing, marked at the playhead
//! with I and O, that a Short is made from or an export is limited to.
//!
//! The marks are the view's, as the playhead is: kept per timeline while
//! the window is open, never written into the project and never a step of
//! undo.

use super::*;

impl Studio {
    /// The showing timeline's id, as the marks are kept by.
    fn marks_key(&self) -> Option<String> {
        doc_view::showing(self.doc()).map(|sequence| sequence.to_string())
    }

    /// The In and Out marks of the timeline showing, below zero where unset.
    pub(super) fn marks_shown(&self) -> (f32, f32) {
        self.marks_key()
            .and_then(|key| self.marks.get(&key).copied())
            .unwrap_or((-1.0, -1.0))
    }

    /// In to Out on the timeline showing, when both are set and Out is
    /// after In.
    pub fn marked(&self) -> Option<(f32, f32)> {
        let (from, to) = self.marks_shown();
        (from >= 0.0 && to > from).then_some((from, to))
    }

    /// In (`start`) or Out at the playhead. A mark that would leave Out
    /// at or before In lets the other one go.
    pub fn mark(&mut self, start: bool) {
        let Some(key) = self.marks_key() else {
            return;
        };
        let at = self.playhead.max(0.0);
        let marks = self.marks.entry(key).or_insert((-1.0, -1.0));
        *marks = placed(*marks, start, at);
    }

    /// Both marks off the timeline showing.
    pub fn clear_marks(&mut self) {
        if let Some(key) = self.marks_key() {
            self.marks.remove(&key);
        }
    }
}

/// `marks` with In (`start`) or Out put at `at`: a mark that would leave
/// Out at or before In lets the other one go, below zero.
fn placed((mark_in, mark_out): (f32, f32), start: bool, at: f32) -> (f32, f32) {
    if start {
        (
            at,
            if mark_out >= 0.0 && mark_out <= at {
                -1.0
            } else {
                mark_out
            },
        )
    } else {
        (
            if mark_in >= 0.0 && mark_in >= at {
                -1.0
            } else {
                mark_in
            },
            at,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::placed;

    #[test]
    fn in_then_out_marks_a_stretch() {
        let marks = placed((-1.0, -1.0), true, 12.0);
        assert_eq!(marks, (12.0, -1.0));
        assert_eq!(placed(marks, false, 40.0), (12.0, 40.0));
    }

    #[test]
    fn a_mark_past_the_other_lets_it_go() {
        assert_eq!(placed((12.0, 40.0), true, 50.0), (50.0, -1.0));
        assert_eq!(placed((12.0, 40.0), false, 5.0), (-1.0, 5.0));
        assert_eq!(placed((12.0, 40.0), false, 12.0), (-1.0, 12.0));
        // Moving one within the stretch keeps the other.
        assert_eq!(placed((12.0, 40.0), true, 20.0), (20.0, 40.0));
    }
}
