// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Shorts queue's edits: a queued Short restyled with another
//! template, its hook written, its ends trimmed, and the file it exports
//! to. Each edit is one batch, one undo step, worked out on scratch copies
//! of the document as [`super::make`] does, so each part sees the parts
//! before it.

use std::path::{Path, PathBuf};

use concat_doc::commands::{ClipMove, Command, Edge, ItemPatch, made};
use concat_doc::model::{Content, Effect, Entry, ItemId, Model, QueueStatus, Queued, SequenceId};
use concat_doc::{Document, Tick, TickDur};

use super::templates::{self, ShortTemplate};
use super::{HookStyle, Layout, hook, hook_len, layout, pictures_of};

/// The queue's entry for `short`, or why there is none.
fn entry(model: &Model, short: SequenceId) -> Result<Queued, String> {
    model
        .view
        .queue
        .iter()
        .find(|queued| queued.sequence == short)
        .cloned()
        .ok_or_else(|| "That timeline is not in the Shorts queue.".to_owned())
}

/// The commands of one edit, each run on the copy the ones before it
/// left.
struct Steps {
    now: Document<Model>,
    commands: Vec<Command>,
}

impl Steps {
    fn new(document: &Document<Model>) -> Steps {
        Steps {
            now: document.clone(),
            commands: Vec::new(),
        }
    }

    fn model(&self) -> &Model {
        &self.now
    }

    /// Runs `command` on the copy and keeps it; what it made.
    fn push(&mut self, command: Command) -> Result<Option<concat_doc::id::AnyId>, String> {
        let (after, applied) = made(&self.now, &command).map_err(|why| why.to_string())?;
        self.now = after;
        self.commands.push(command);
        Ok(applied.created)
    }

    fn done(self) -> Command {
        Command::Batch {
            commands: self.commands,
        }
    }
}

/// The words of the title `item`, if it is one that is still there.
fn words_of(model: &Model, item: ItemId) -> Option<String> {
    match &model.items.get(item)?.content {
        Content::Title(title) => Some(title.content.clone()),
        _ => None,
    }
}

/// The hook of a queue entry, if it is still a title on the timeline.
fn live_hook(model: &Model, queued: &Queued) -> Option<ItemId> {
    queued.hook.filter(|hook| words_of(model, *hook).is_some())
}

/// Gives the title `item` the look `style` with `words`, `seconds` long.
fn style_hook(
    steps: &mut Steps,
    short: SequenceId,
    item: ItemId,
    words: &str,
    style: HookStyle,
    seconds: f64,
) -> Result<(), String> {
    steps.push(Command::UpdateClip {
        item,
        patch: ItemPatch {
            title: Some(style.title(words)),
            ..ItemPatch::default()
        },
    })?;
    let len = hook_len(steps.model(), short, seconds)?;
    let now = steps
        .model()
        .items
        .get(item)
        .map(|clip| clip.len)
        .ok_or_else(|| "The hook is gone.".to_owned())?;
    let delta = TickDur::from(len) - TickDur::from(now);
    if delta != TickDur::ZERO {
        steps.push(Command::TrimClip {
            item,
            edge: Edge::Tail,
            delta,
            ripple: false,
        })?;
    }
    Ok(())
}

/// The edit that dresses the queued Short `short` in `to` instead of
/// `old`: the looks `old` put on its pictures taken off, `to`'s layout
/// and looks put on, and its hook restyled and timed as `to` says, its
/// words kept. Refused when the Short has pictures and none of them can
/// take the layout.
pub fn restyle(
    document: &Document<Model>,
    short: SequenceId,
    to: &ShortTemplate,
    old: Option<&ShortTemplate>,
) -> Result<Command, String> {
    let queued = entry(document, short)?;
    let mut steps = Steps::new(document);
    if let Some(old) = old {
        let packages: Vec<&str> = old.looks.iter().map(|look| look.package.as_str()).collect();
        for item in pictures_of(steps.model(), short) {
            let Some(clip) = steps.model().items.get(item) else {
                continue;
            };
            let known: Vec<Effect> = clip
                .effects
                .iter()
                .filter_map(Entry::known)
                .cloned()
                .collect();
            let kept: Vec<Effect> = known
                .iter()
                .filter(|effect| !packages.contains(&effect.package.as_str()))
                .cloned()
                .collect();
            if kept.len() != known.len() {
                steps.push(Command::UpdateClip {
                    item,
                    patch: ItemPatch {
                        effects: Some(kept),
                        ..ItemPatch::default()
                    },
                })?;
            }
        }
    }
    let pictures = pictures_of(steps.model(), short);
    let dressed = templates::look(steps.model(), short, to);
    if !pictures.is_empty() && dressed.skipped.len() == pictures.len() {
        return Err("None of the Short's clips can take this template's layout.".to_owned());
    }
    steps.push(dressed.command)?;
    let hook = live_hook(steps.model(), &queued);
    if let (Some(item), Some(part)) = (hook, to.hook) {
        let words = words_of(steps.model(), item).unwrap_or_default();
        style_hook(&mut steps, short, item, &words, part.style, part.seconds)?;
    }
    steps.push(Command::SetShortParts {
        sequence: short,
        hook,
        template: Some(to.id.clone()),
    })?;
    Ok(steps.done())
}

/// The edit that gives the queued Short `short` the hook `text` in
/// `style`, `seconds` long: the hook it has rewritten, or a new one when
/// it has none. Blank words take its hook away.
pub fn set_hook(
    document: &Document<Model>,
    short: SequenceId,
    text: &str,
    style: HookStyle,
    seconds: f64,
) -> Result<Command, String> {
    let queued = entry(document, short)?;
    let existing = live_hook(document, &queued);
    let text = text.trim();
    let mut steps = Steps::new(document);
    let hook = match (existing, text.is_empty()) {
        (Some(item), true) => {
            steps.push(Command::RemoveClips {
                items: vec![item],
                ripple: false,
            })?;
            None
        }
        (None, true) => return Err("A hook needs some words.".to_owned()),
        (Some(item), false) => {
            style_hook(&mut steps, short, item, text, style, seconds)?;
            Some(item)
        }
        (None, false) => {
            let add = hook(steps.model(), short, text, style, Some(seconds))?;
            steps
                .push(add)?
                .and_then(concat_doc::id::AnyId::typed::<ItemId>)
        }
    };
    steps.push(Command::SetShortParts {
        sequence: short,
        hook,
        template: queued.template,
    })?;
    Ok(steps.done())
}

/// Moves `items` by `by`, together.
fn shift(steps: &mut Steps, items: &[ItemId], by: TickDur) -> Result<(), String> {
    if by == TickDur::ZERO || items.is_empty() {
        return Ok(());
    }
    let moves: Vec<ClipMove> = items
        .iter()
        .filter_map(|item| {
            let clip = steps.model().items.get(*item)?;
            Some(ClipMove {
                item: *item,
                start: clip.start + by,
                lane: None,
            })
        })
        .collect();
    steps.push(Command::MoveClips { moves })?;
    Ok(())
}

/// The clips of `short`, and where each starts and ends.
fn clips_of(model: &Model, short: SequenceId) -> Vec<(ItemId, Tick, Tick)> {
    model
        .lanes
        .index()
        .of(short)
        .flat_map(|(lane, _)| model.items.index().on_lane(lane).collect::<Vec<_>>())
        .collect()
}

/// Why a trim that would leave the Short empty is refused.
const NOTHING_LEFT: &str = "That would trim away the whole Short.";

/// The edit that trims the queued Short `short` at `edge` by `delta`, in
/// its own time. The tail: an earlier end drops every clip that starts
/// after it and cuts every clip that runs past it, the hook too; a later
/// end moves the tails of the clips that end where the Short ends. The
/// head: a later start drops every clip but the hook that ends before it,
/// trims those that start before it and slides them all back so the
/// Short still starts at zero; an earlier start slides them on and opens
/// the heads that were at zero into the media before them. The hook
/// stays at zero, its length kept. Each clip goes only as far as its
/// media and the shortest clip allow; refused when nothing moves, or
/// when nothing would be left.
pub fn trim(
    document: &Document<Model>,
    short: SequenceId,
    edge: Edge,
    delta: TickDur,
) -> Result<Command, String> {
    let queued = entry(document, short)?;
    let hook = live_hook(document, &queued);
    let before = clips_of(document, short);
    let mut steps = Steps::new(document);
    match edge {
        Edge::Tail if delta < TickDur::ZERO => {
            let end = document.end_of(short) + delta;
            let gone: Vec<ItemId> = before
                .iter()
                .filter(|(_, start, _)| *start >= end)
                .map(|(item, _, _)| *item)
                .collect();
            if gone.len() == before.len() {
                return Err(NOTHING_LEFT.to_owned());
            }
            if !gone.is_empty() {
                steps.push(Command::RemoveClips {
                    items: gone.clone(),
                    ripple: false,
                })?;
            }
            for (item, _, clip_end) in &before {
                if !gone.contains(item) && *clip_end > end {
                    steps.push(Command::TrimClip {
                        item: *item,
                        edge: Edge::Tail,
                        delta: end - *clip_end,
                        ripple: false,
                    })?;
                }
            }
        }
        Edge::Tail => {
            let end = document.end_of(short);
            for (item, _, clip_end) in &before {
                if *clip_end == end {
                    steps.push(Command::TrimClip {
                        item: *item,
                        edge: Edge::Tail,
                        delta,
                        ripple: false,
                    })?;
                }
            }
        }
        Edge::Head => {
            let body: Vec<(ItemId, Tick, Tick)> = before
                .iter()
                .copied()
                .filter(|(item, _, _)| Some(*item) != hook)
                .collect();
            let mut items: Vec<ItemId> = body.iter().map(|(item, _, _)| *item).collect();
            let cut = Tick::ZERO + delta;
            if delta > TickDur::ZERO {
                let gone: Vec<ItemId> = body
                    .iter()
                    .filter(|(_, _, end)| *end <= cut)
                    .map(|(item, _, _)| *item)
                    .collect();
                if gone.len() == body.len() {
                    return Err(NOTHING_LEFT.to_owned());
                }
                if !gone.is_empty() {
                    steps.push(Command::RemoveClips {
                        items: gone.clone(),
                        ripple: false,
                    })?;
                    items.retain(|item| !gone.contains(item));
                }
                for (item, start, _) in &body {
                    if *start < cut && !gone.contains(item) {
                        steps.push(Command::TrimClip {
                            item: *item,
                            edge: Edge::Head,
                            delta: cut - *start,
                            ripple: false,
                        })?;
                    }
                }
            } else if delta < TickDur::ZERO {
                shift(&mut steps, &items, -delta)?;
                for (item, start, _) in &body {
                    if *start == Tick::ZERO {
                        steps.push(Command::TrimClip {
                            item: *item,
                            edge: Edge::Head,
                            delta,
                            ripple: false,
                        })?;
                    }
                }
            }
            // Back to zero by however far the heads could go.
            let first = items
                .iter()
                .filter_map(|item| steps.model().items.get(*item).map(|clip| clip.start))
                .min();
            if let Some(first) = first {
                shift(&mut steps, &items, Tick::ZERO - first)?;
            }
        }
    }
    if clips_of(steps.model(), short) == before {
        return Err("Nothing in the Short can be trimmed that way.".to_owned());
    }
    Ok(steps.done())
}

/// The edit that gives every picture of `short` the layout `layout`.
pub fn layout_all(
    document: &Document<Model>,
    short: SequenceId,
    layout_to: Layout,
) -> Result<Command, String> {
    let pictures = pictures_of(document, short);
    let laid = layout(document, &pictures, &layout_to);
    if !pictures.is_empty() && laid.skipped.len() == pictures.len() {
        return Err("None of the Short's clips can take that layout.".to_owned());
    }
    Ok(laid.command)
}

/// The file a Short named `name` exports to in `folder`: `name.mp4`, or
/// the first of `name (2).mp4`, `name (3).mp4` and on that is not there,
/// so an export never writes over another.
pub fn export_path(folder: &Path, name: &str) -> PathBuf {
    let first = folder.join(format!("{name}.mp4"));
    if !first.exists() {
        return first;
    }
    (2u32..)
        .map(|n| folder.join(format!("{name} ({n}).mp4")))
        .find(|path| !path.exists())
        .unwrap_or(first)
}

/// The edit that marks the queued Short `sequence` exported; none when
/// it is not queued.
pub fn exported(model: &Model, sequence: SequenceId) -> Option<Command> {
    model
        .view
        .queue
        .iter()
        .any(|queued| queued.sequence == sequence)
        .then_some(Command::SetShortStatus {
            sequence,
            status: QueueStatus::Exported,
        })
}
