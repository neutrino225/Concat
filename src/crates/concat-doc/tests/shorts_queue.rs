// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The Shorts queue: Shorts made into it without moving the view, their
//! statuses, which no step of undo changes, and how the queue follows the
//! timelines, hooks and edits it names.

use concat_doc::commands::{Applied, Command, CommandError, Edge, made, run};
use concat_doc::model::{
    ItemId, Media, MediaId, MediaKind, Model, QueueStatus, Queued, SequenceId, Size,
};
use concat_doc::{
    Budget, Document, Entry as Step, History, Origin, TICKS_PER_SECOND, Tick, TickDur, TickLen,
    TypedId,
};

type Hist = History<Model, Command, ()>;

fn secs(s: f64) -> Tick {
    Tick::new((s * TICKS_PER_SECOND as f64).round() as i64)
}

fn dur(s: f64) -> TickDur {
    TickDur::new((s * TICKS_PER_SECOND as f64).round() as i64)
}

fn exec(h: &mut Hist, command: Command) -> Applied {
    try_exec(h, command).unwrap_or_else(|e| panic!("refused: {e}"))
}

fn try_exec(h: &mut Hist, command: Command) -> Result<Applied, CommandError> {
    let outcome = run(h.current(), &command, Origin(0))?;
    if let Some(commit) = outcome.commit {
        h.record(commit, Step::new(vec![command], (), ())).unwrap();
    }
    Ok(outcome.applied)
}

fn m(h: &Hist) -> &Model {
    h.current().tables()
}

fn created<I: TypedId>(applied: &Applied) -> I {
    applied.created.unwrap().typed().unwrap()
}

/// A project of one timeline holding a 20-second recording from 0:00.
fn edit() -> (Hist, SequenceId) {
    let mut h = History::new(Document::new(), Budget::default());
    exec(&mut h, Command::AddTimeline);
    let media: MediaId = created(&exec(
        &mut h,
        Command::AddMedia {
            media: Media {
                path: "fight.mp4".to_owned(),
                name: "fight.mp4".to_owned(),
                kind: MediaKind::Video,
                length: Some(TickLen::new(20 * TICKS_PER_SECOND).unwrap()),
                size: Size::new(1920, 1080),
                has_sound: true,
                ..Media::default()
            },
        },
    ));
    exec(
        &mut h,
        Command::AddClipAtFirstFree {
            media,
            start: Tick::ZERO,
        },
    );
    h.clear();
    let edit = m(&h).view.showing.unwrap();
    (h, edit)
}

/// The stretch `from`..`to` of `edit` made into a Short in the queue, not
/// shown, as one step.
fn queue_short(h: &mut Hist, edit: SequenceId, from: f64, to: f64) -> SequenceId {
    let copy = Command::DuplicateTimeline {
        sequence: edit,
        span: Some((secs(from), secs(to))),
        frame: None,
        name: None,
        show: false,
    };
    let (_, applied) = made(h.current(), &copy).unwrap();
    let short: SequenceId = created(&applied);
    exec(
        h,
        Command::Batch {
            commands: vec![
                copy,
                Command::QueueShort {
                    sequence: short,
                    source: Some((edit, secs(from))),
                    hook: None,
                    template: None,
                },
            ],
        },
    );
    short
}

fn entry(h: &Hist, short: SequenceId) -> Option<Queued> {
    m(h).view
        .queue
        .iter()
        .find(|q| q.sequence == short)
        .cloned()
}

fn status(h: &Hist, short: SequenceId) -> QueueStatus {
    entry(h, short).expect("queued").status
}

fn items_of(h: &Hist, sequence: SequenceId) -> Vec<ItemId> {
    let model = m(h);
    model
        .lanes
        .index()
        .of(sequence)
        .flat_map(|(lane, _)| {
            model
                .items
                .index()
                .on_lane(lane)
                .map(|(id, _, _)| id)
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn a_duplicate_not_shown_leaves_the_view_alone() {
    let (mut h, edit) = edit();
    let before = m(&h).view.clone();
    let applied = exec(
        &mut h,
        Command::DuplicateTimeline {
            sequence: edit,
            span: Some((secs(2.0), secs(8.0))),
            frame: None,
            name: None,
            show: false,
        },
    );
    let copy: SequenceId = created(&applied);
    assert!(m(&h).sequences.contains(copy));
    assert_eq!(m(&h).view.showing, before.showing);
    assert_eq!(m(&h).view.tabs, before.tabs);
}

#[test]
fn a_queued_short_starts_to_do_and_status_is_no_step() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    let queued = entry(&h, short).unwrap();
    assert_eq!(queued.status, QueueStatus::ToDo);
    assert_eq!(queued.source, Some((edit, secs(2.0))));
    assert_eq!(m(&h).view.showing, Some(edit));
    assert_eq!(m(&h).view.tabs, vec![edit]);

    h.clear();
    exec(
        &mut h,
        Command::SetShortStatus {
            sequence: short,
            status: QueueStatus::Ready,
        },
    );
    assert_eq!(status(&h, short), QueueStatus::Ready);
    assert!(!h.can_undo(), "a status is view state, no step of undo");
}

#[test]
fn undoing_the_batch_that_made_a_short_drops_its_entry_and_redo_brings_it_back() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    h.undo().unwrap();
    assert!(!m(&h).sequences.contains(short));
    assert!(entry(&h, short).is_none());
    h.redo().unwrap();
    assert!(m(&h).sequences.contains(short));
    assert_eq!(status(&h, short), QueueStatus::ToDo);
}

#[test]
fn undo_never_changes_a_status() {
    let (mut h, edit) = edit();
    let first = queue_short(&mut h, edit, 2.0, 8.0);
    exec(
        &mut h,
        Command::SetShortStatus {
            sequence: first,
            status: QueueStatus::Exported,
        },
    );
    let second = queue_short(&mut h, edit, 10.0, 14.0);
    h.undo().unwrap();
    assert!(entry(&h, second).is_none());
    assert_eq!(status(&h, first), QueueStatus::Exported);
    h.redo().unwrap();
    assert_eq!(status(&h, first), QueueStatus::Exported);
    assert_eq!(status(&h, second), QueueStatus::ToDo);
}

#[test]
fn editing_an_exported_short_puts_it_back_to_do() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    exec(
        &mut h,
        Command::SetShortStatus {
            sequence: short,
            status: QueueStatus::Exported,
        },
    );

    // An edit of the full video leaves the Short as it was.
    let full = items_of(&h, edit)[0];
    exec(
        &mut h,
        Command::TrimClip {
            item: full,
            edge: Edge::Tail,
            delta: dur(-1.0),
            ripple: false,
        },
    );
    assert_eq!(status(&h, short), QueueStatus::Exported);

    let clip = items_of(&h, short)[0];
    exec(
        &mut h,
        Command::TrimClip {
            item: clip,
            edge: Edge::Tail,
            delta: dur(-1.0),
            ripple: false,
        },
    );
    assert_eq!(status(&h, short), QueueStatus::ToDo);
}

#[test]
fn removing_a_queued_short_drops_its_entry_and_a_deleted_hook_clears() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    let other = queue_short(&mut h, edit, 10.0, 14.0);

    exec(&mut h, Command::SelectTimeline { sequence: other });
    let hook: ItemId = created(&exec(
        &mut h,
        Command::AddTextClip {
            start: Tick::ZERO,
            len: None,
            lane: None,
            above: true,
            offset_y: None,
            title: None,
        },
    ));
    exec(
        &mut h,
        Command::SetShortParts {
            sequence: other,
            hook: Some(hook),
            template: Some("warzone".to_owned()),
        },
    );
    assert_eq!(entry(&h, other).unwrap().hook, Some(hook));
    exec(
        &mut h,
        Command::RemoveClips {
            items: vec![hook],
            ripple: false,
        },
    );
    let after = entry(&h, other).unwrap();
    assert_eq!(after.hook, None);
    assert_eq!(after.template.as_deref(), Some("warzone"));

    exec(&mut h, Command::RemoveTimeline { sequence: short });
    assert!(entry(&h, short).is_none());
    assert!(entry(&h, other).is_some());
}

#[test]
fn deleting_the_source_edit_keeps_the_short() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    exec(&mut h, Command::RemoveTimeline { sequence: edit });
    let queued = entry(&h, short).expect("still queued");
    assert_eq!(queued.source, None);
    assert!(m(&h).sequences.contains(short));
}

#[test]
fn close_tab_keeps_a_queued_short_and_refuses_others() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    exec(&mut h, Command::SelectTimeline { sequence: short });
    assert_eq!(m(&h).view.tabs, vec![edit, short]);

    exec(&mut h, Command::CloseTab { sequence: short });
    assert!(m(&h).sequences.contains(short));
    assert_eq!(m(&h).view.tabs, vec![edit]);
    assert_eq!(m(&h).view.showing, Some(edit));
    assert!(entry(&h, short).is_some());

    assert!(try_exec(&mut h, Command::CloseTab { sequence: edit }).is_err());
}

#[test]
fn a_short_queued_twice_is_refused() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    let again = Command::QueueShort {
        sequence: short,
        source: None,
        hook: None,
        template: None,
    };
    assert!(try_exec(&mut h, again).is_err());
    assert!(
        try_exec(
            &mut h,
            Command::SetShortStatus {
                sequence: edit,
                status: QueueStatus::Ready,
            },
        )
        .is_err(),
        "the full edit is not in the queue"
    );
}

#[test]
fn a_timeline_shown_without_a_tab_is_no_step() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 6.0);
    let steps = h.undo_steps().count();
    exec(&mut h, Command::ShowTimeline { sequence: short });
    assert_eq!(m(&h).view.showing, Some(short));
    assert_eq!(m(&h).view.tabs, vec![edit], "no tab opens");
    assert_eq!(h.undo_steps().count(), steps, "view only");
    exec(&mut h, Command::ShowTimeline { sequence: edit });
    assert_eq!(m(&h).view.showing, Some(edit));
    let gone: SequenceId = "tl9999".parse().unwrap();
    let refused = try_exec(&mut h, Command::ShowTimeline { sequence: gone });
    assert!(refused.is_err(), "no such timeline");
}

#[test]
fn undoing_an_edit_of_an_exported_short_puts_it_back_to_do() {
    let (mut h, edit) = edit();
    let short = queue_short(&mut h, edit, 2.0, 8.0);
    let clip = items_of(&h, short)[0];
    exec(
        &mut h,
        Command::TrimClip {
            item: clip,
            edge: Edge::Tail,
            delta: dur(-1.0),
            ripple: false,
        },
    );
    exec(
        &mut h,
        Command::SetShortStatus {
            sequence: short,
            status: QueueStatus::Exported,
        },
    );
    // The file shows the trimmed Short; the undone one is not it.
    h.undo().unwrap();
    assert_eq!(status(&h, short), QueueStatus::ToDo);
    exec(
        &mut h,
        Command::SetShortStatus {
            sequence: short,
            status: QueueStatus::Exported,
        },
    );
    // Status steps are view only, so redo still brings the trim back:
    // the file written since shows the untrimmed Short.
    h.redo().unwrap();
    assert_eq!(status(&h, short), QueueStatus::ToDo);
}
