// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The Shorts queue: Shorts put in it, their statuses and parts, a queued
//! Short's tab closed without deleting it, and the queue kept true to the
//! document after every command.

use std::collections::BTreeSet;

use super::{CommandError, Ed, refuse};
use crate::model::{LaneId, Model, QueueStatus, Queued, SequenceId};

impl Ed<'_> {
    /// `queueShort`.
    pub(crate) fn queue_short(&mut self, queued: Queued) -> Result<(), CommandError> {
        if !self.d.sequences.contains(queued.sequence) {
            return refuse("There is no such timeline.");
        }
        if self
            .d
            .view
            .queue
            .iter()
            .any(|q| q.sequence == queued.sequence)
        {
            return refuse("That timeline is already in the Shorts queue.");
        }
        self.d.view.queue.push(queued);
        Ok(())
    }

    /// A queued Short's entry changed by `change`.
    pub(crate) fn queued_mut(
        &mut self,
        sequence: SequenceId,
        change: impl FnOnce(&mut Queued),
    ) -> Result<(), CommandError> {
        let Some(queued) = self
            .d
            .view
            .queue
            .iter_mut()
            .find(|q| q.sequence == sequence)
        else {
            return refuse("That timeline is not in the Shorts queue.");
        };
        change(queued);
        Ok(())
    }

    /// `closeTab`.
    pub(crate) fn close_tab(&mut self, sequence: SequenceId) -> Result<(), CommandError> {
        if !self.d.view.queue.iter().any(|q| q.sequence == sequence) {
            return refuse("Only a Short in the queue can be closed without deleting it.");
        }
        self.drop_tab(sequence);
        Ok(())
    }

    /// Keeps the queue true to the document the command left: entries of
    /// timelines gone are dropped, a hook or source gone is forgotten,
    /// and an exported Short one of whose clips changed is to do again,
    /// since its file no longer shows it.
    pub(crate) fn follow_queue(&mut self) {
        if self.d.view.queue.is_empty() {
            return;
        }
        let changes = self.d.changes().items;
        let base = self.d.base().clone();
        let now: &Model = self.d;
        let mut touched: BTreeSet<SequenceId> = BTreeSet::new();
        let mut note = |lane: LaneId, model: &Model| {
            if let Some(lane) = model.lanes.get(lane) {
                touched.insert(lane.sequence);
            }
        };
        for (id, _) in &changes.added {
            if let Some(item) = now.items.get(*id) {
                note(item.lane, now);
            }
        }
        for (id, _) in &changes.removed {
            if let Some(item) = base.items.get(*id) {
                note(item.lane, &base);
            }
        }
        for replaced in &changes.replaced {
            note(replaced.old.lane, &base);
            note(replaced.new.lane, now);
        }
        let mut queue = now.view.queue.clone();
        queue.retain(|q| now.sequences.contains(q.sequence));
        for queued in &mut queue {
            if queued.hook.is_some_and(|hook| !now.items.contains(hook)) {
                queued.hook = None;
            }
            if queued
                .source
                .is_some_and(|(from, _)| !now.sequences.contains(from))
            {
                queued.source = None;
            }
            if queued.status == QueueStatus::Exported && touched.contains(&queued.sequence) {
                queued.status = QueueStatus::ToDo;
            }
        }
        if queue != now.view.queue {
            self.d.view.queue = queue;
        }
    }
}
