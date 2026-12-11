# Queue Shorts while editing, then review and export them one by one

This ExecPlan is a living document. The sections `Progress`, `Surprises & Discoveries`, `Decision Log`, and `Outcomes & Retrospective` must be kept up to date as work proceeds. It is maintained in accordance with `.agent/PLANS.md` at the repository root.


## Purpose / Big Picture

The owner of this fork records long first-person Warzone sessions at 16:9 and cuts several YouTube Shorts (vertical 1080x1920 videos) out of each. The Shorts editor of `.agent/plans/2026-12-10-shorts-editor.md` already has **New Short**: it copies a marked stretch of the edit into a 1080x1920 timeline of its own, puts a Short template on it (layout, colour looks, a hook title), and switches to it. That switch interrupts the edit every time a highlight is found.

After this work the owner can keep editing the full video and press **Shift+Q** on each highlight. The Short is made at once, but the view does not move; it goes into a **Shorts queue**. A **Shorts** tab in the left library pane shows how many queued Shorts are not yet exported. **Review queue** swaps the window to a **review screen**: one queued Short at a time, a big 9:16 preview, Prev and Next, a strip of the queue down the left, and only the controls a Short needs on the right (trim its two ends, template, layout, hook words, style and length). Each Short has a status, **To do**, **Ready** or **Exported**. **Export** writes the Short in one click with fixed Shorts settings, never overwriting a file, and marks it Exported; **Export all ready** does that for every Ready Short in turn. The queue is saved with the project. An AI agent can queue Shorts with `shorts_create` and read and set statuses over MCP.

To see it working at the end: open a 16:9 project in the window, mark In and Out over a few seconds, press Shift+Q, and watch a notice say "Added Short 1 to the queue" while the timeline, its tab and the playhead stay put and the Shorts library tab shows a badge "1". Press Review queue, change the hook words, press Export, and find `Short 1.mp4` (1080x1920) in the project's export folder, the Short now marked Exported and the badge gone.

The design this plan implements was agreed with the owner on 2026-12-11 and is kept, for history only, at `docs/superpowers/specs/2026-12-11-shorts-queue-design.md` with a mockup beside it (`2026-12-11-shorts-queue-mockup.html`, option B). Everything needed is restated here.


## Progress

- [x] (2026-12-11) Design agreed with the owner; builder check answered; this plan written.
- [x] (2026-12-11) Milestone 1: the queue in the document (`concat-doc`): view field, commands, follow-up rules, check, undo carry, file format, tests. `cargo test -p concat-doc` all pass (9 new in `tests/shorts_queue.rs`, 2 new in `tests/file.rs`); `cargo clippy -p concat-doc --all-targets -- -D warnings` clean. `ShowTimeline` is left for Milestone 5 as planned.
- [x] (2026-12-11) Milestone 2: host logic (`concat-host::shorts::queue`): making queued Shorts, restyle, hook edit, trim, export naming, tests. `cargo test -p concat-host` all pass (8 new Shorts tests); `cargo check -p concat-api -p concat --all-targets` clean; clippy clean apart from the upstream `net.rs` `result_large_err` (allowed for the run). Callers pass `Placing::Show` until Milestones 3 and 4.
- [x] (2026-12-11) Milestone 3: API and MCP: `queue` on `shorts.create`, `setShortStatus` on the wire, API exports mark Exported, tool-list budget. `cargo test -p concat-api` (3 new) and `cargo test -p concat-mcp` pass; the e2e Short export was confirmed to finish (`done`) and mark the Short `exported`; tool-list budget test passes; clippy clean apart from the upstream `net.rs` lint.
- [x] (2026-12-11) Milestone 4: editor, adding to the queue: Shift+Q, menus, Shorts panel button, New Short queues, Shorts library tab with badge, closing a queued Short's tab. `cargo check -p concat --all-targets` clean; `cargo t-app`: the new `studio::review` tests and the keymap test pass; the locale coverage test waits on the translations, done once after Milestone 6.
- [x] (2026-12-11) Milestone 5: editor, the review screen. `ShowTimeline` in `concat-doc` (test `a_timeline_shown_without_a_tab_is_no_step`); `Studio.review` with open, back, step, open in editor, mark ready, delete (asked first), template, layout, hook and trim; `ui/review/review.slint` in the workspace's place; Escape, Left and Right while reviewing, and only play, undo, redo and save of the editor's other keys. `cargo t-app`: 5 new review tests pass.
- [x] (2026-12-11) Milestone 6: editor, one-click export and Export all ready. `ExportMsg::Shorts` runs a list of Shorts through the sheet's render path one after another (1080 × 1920, H.264, `export_path` naming), marks each Exported as it finishes, and stops the run on a failure or cancel; the sheet shows which Short of how many is rendering. Test `export_all_ready_takes_only_the_ready_ones_in_order`. All 32 new strings translated into the 26 other locales; `scripts/locales.py --check` passes.
- [x] (2026-12-11) Milestone 7: CI gate run on this Mac (see Outcomes); whole-branch review and one fix pass; retrospective written. The walkthrough in the window is left to the owner, who builds on the PC.


## Surprises & Discoveries

- Observation: closing a timeline tab deletes the timeline, with no confirmation (it is an undoable step).
  Evidence: `src/crates/concat/src/lib.rs` `on_tab_close_requested` applies `Command::RemoveTimeline`. A queued Short is the editor's first timeline that exists with no tab, so tab closing needs a new path for it (Milestone 1, `CloseTab`).
- Observation: whether a command is an undo step is decided structurally, not by a flag: `History::record` in `src/crates/concat-doc/src/history.rs` treats a change that touches only `View` as "view state, no step" (`only_view`). New commands that only change the queue are therefore never undo steps, with no extra code.
  Evidence: `concat-doc/tests/commands.rs` `select_and_move_timeline_are_view_state_and_no_step`.
- Observation: the MCP tool list is near its size budget (`the_tool_list_fits_an_agents_context` in `src/crates/concat-mcp/src/schema.rs` asserts under 190 000 bytes; the comment records about 190 KB on 2026-11-24). This plan adds no tool.
- Observation: the editor's `command_kind` in `src/crates/concat/src/studio.rs` matches every command, so each new command needs a log name there.
  Evidence: `error[E0004]: non-exhaustive patterns: ... CloseTab ... QueueShort ...` from `cargo check -p concat`.
- Observation: the file's `names!` macro for word-valued enums needs an `Unknown(Raw)` variant (a later build's word kept as it was). `QueueStatus` has none, so its form is written by hand; an unknown status makes that queue entry be set aside and written back, like a bad tab.
  Evidence: `error[E0599]: no variant or associated item named Unknown found for enum QueueStatus` from `src/crates/concat-doc/src/file/form.rs`.
- Observation: `follow_queue` must assign `view.queue` only when it differs, or any command in a project with a queue would mark the view changed.
  Evidence: design of `Draft` change tracking; the code compares before assigning (`src/crates/concat-doc/src/commands/queue.rs`).
- Observation: `LibraryTab` (`src/crates/concat/ui/workspace/media-pane.slint`) has no count; the `count` property there belongs to `CategoryRow`. The badge needs a small addition to `LibraryTab`.


## Decision Log

- Decision: the window's queue logic (rows, the count left, what closing a tab does) lives in pure functions in `studio/review.rs`, tested on a `Bench`, instead of tests on a whole `Studio`.
  Rationale: a `Studio` needs a `Host`, which starts the audio device and reads the real app folders, so no test builds one. Making a Short into the queue without moving the view is already proven in `concat-host`.
  Date/Author: 2026-12-11, Claude.
- Decision: Add to Shorts queue puts the user's selection back after the batch.
  Rationale: the hook's add selects the hook, which is on a timeline not showing, and `after_change` then drops it, leaving nothing selected.
  Date/Author: 2026-12-11, Claude.
- Decision: there is no app-menu row for New Short to sit beside, so the Add to Shorts queue row goes in the timeline menu next to New Short.
  Rationale: that menu is where New Short is offered.
  Date/Author: 2026-12-11, Claude.
- Decision: the 26 other locales are translated once, after Milestone 6, for every new string together.
  Rationale: one careful pass instead of three; the locale coverage test is red between Milestones 4 and 6.
  Date/Author: 2026-12-11, Claude.

- Decision: an API export of a queued Short is marked Exported when `export.status` (which `export_wait` polls) next sees the job done, not from the export thread.
  Rationale: the job runs on the scheduler with no hold on the session; the API's own thread applies the mark. A client that never asks for the status leaves the Short as it was, which costs nothing wrong.
  Date/Author: 2026-12-11, Claude.
- Decision: `an_export_of_a_queued_short_marks_it_exported` drives the job book directly; the real export is checked in the MCP end-to-end test.
  Rationale: the API test fixtures use media that is not on disk, so a real export there fails; the e2e test exports a real picture and now asserts the mark.
  Date/Author: 2026-12-11, Claude.

- Decision: `shorts::hook` names the Short's own top lane instead of leaving the lane to the command.
  Rationale: with no lane, `AddTextClip` puts a title on the timeline showing; a Short made into the queue is not showing, so its hook would land on the full video. A busy top lane makes the command add one above it, which is what `above` did.
  Date/Author: 2026-12-11, Claude.
- Decision: a head trim brings the Short back to zero by where its first clip actually starts after the trims, not by the asked delta.
  Rationale: a trim is held by the media and the shortest clip, so the clips may move less than asked; measuring keeps the Short starting at zero either way.
  Date/Author: 2026-12-11, Claude.
- Decision: `restyle` keeps the hook's height on screen; only its look and length follow the new template.
  Rationale: the plan names look and length only; moving it would fight a height the owner set by hand. Revisit if the owner finds hooks sitting off the room above a smaller picture.
  Date/Author: 2026-12-11, Claude.

- Decision: a queued Short is a snapshot. It copies its stretch when added; later edits to the full video do not reach it.
  Rationale: owner agreed; far simpler, and a finished Short cannot change behind the owner's back.
  Date/Author: 2026-12-11, owner and Claude.
- Decision: the queue lives in the document's `View` (saved with the project, never an undo step), not on each `Sequence` and not in editor memory.
  Rationale: owner chose it. Undo of "add to queue" removes the Short (its timeline goes with the undone batch, so its entry drops), but undo never changes a status; a status kept on the `Sequence` would be undone by Cmd+Z after an export.
  Date/Author: 2026-12-11, owner.
- Decision: a review screen (option B), not a list that opens Shorts in the normal editor.
  Rationale: owner chose it, for a fast focused pass; "Open in editor" covers deeper edits.
  Date/Author: 2026-12-11, owner.
- Decision: Shift+Q adds to the queue. Q stays "delete left".
  Rationale: Q is already bound (`delete-left` in `src/crates/concat/src/keymap.rs`); Shift+Q is free by default.
  Date/Author: 2026-12-11, Claude.
- Decision: New Short also queues (as To do) and then shows the Short as today. Shorts in projects made before this feature are not brought into the queue.
  Rationale: owner's answer; old vertical timelines cannot be told apart reliably from other vertical edits.
  Date/Author: 2026-12-11, owner.
- Decision: Export of a Short is one click with fixed settings: 1080x1920, H.264, 8-bit, SDR, the Short's own frame rate, the editor's recommended bitrate for that size and rate; into the project's remembered export folder (else the project folder); named after the Short; never overwriting ("Short 3 (2).mp4"). Export all ready runs them in turn with the existing modal progress, blocking the window.
  Rationale: owner's answer. "Short N" names are reused after the highest is deleted (`shorts::next_name`), so overwriting could replace an uploaded file.
  Date/Author: 2026-12-11, owner.
- Decision: review controls change the made Short. A template change replaces the Short's look: effects whose package belongs to the old template's looks are removed from every picture clip, then the new template's layout and looks go on (hand-set pans and crops are reset; trims and hook words stay; the hook takes the new template's style and length). Layout applies to every picture clip. Hook fields edit the existing hook, or add one when there is none.
  Rationale: owner wants to "adjust/modify" each Short; today the panel only styles a Short while making it. Effects added by hand that happen to use the same package as the old template's looks are removed too; accepted, since a template's looks are colour grades the owner would not usually stack by hand.
  Date/Author: 2026-12-11, Claude (owner to check).
- Decision: a queued Short leaves the queue only by being deleted (Delete Short, with confirmation, an undo step). There is no "remove from queue but keep". Closing a queued Short's tab only closes the tab.
  Rationale: a tabless timeline outside the queue could not be reached anywhere in the window.
  Date/Author: 2026-12-11, Claude.
- Decision: any undoable edit that changes a clip of an Exported Short sets it back to To do.
  Rationale: otherwise a re-trimmed Short stays Exported, drops out of the badge and of Export all ready, and the file on disk is stale with no sign of it.
  Date/Author: 2026-12-11, Claude.
- Decision: agents edit projects of their own, never the one open in the window (existing rule in `docs/MCP.md`). Shorts an agent queues appear when the owner opens that project. Live updating of the open window is out of scope.
  Date/Author: 2026-12-11, Claude.
- Decision: review navigation is pure functions in `studio/review.rs` (`opening`, `step`, `after_delete`, `back_target`, `ready_ids`) tested on a `Bench`; the `Studio` methods only apply what they decide, since a `Studio` cannot be built in a test.
  Date/Author: 2026-12-11, Claude.
- Decision: the review screen reuses `PreviewPane`, placed (x, y, width, height) inside a stretching box as a seat places it: laid out directly it made a binding loop Slint refuses.
  Date/Author: 2026-12-11, Claude.
- Decision: the sheet's export is split into `begin` (the sheet's choices) and `render` (one settled `Render`), so a Short's export shares every step of the real one (helper process, titles, decoders) rather than copying it. A Short is always 1080 × 1920, H.264, at its own rate and the recommended bitrate for that frame.
  Date/Author: 2026-12-11, Claude.
- Decision: the hook's words, style and length in review are edited locally and written on "Apply hook", not on every keystroke, so a typed hook is one undo step.
  Date/Author: 2026-12-11, Claude.


## Outcomes & Retrospective

A fresh Opus reviewer read the whole branch after Milestone 6 and found no Critical defects. One fix pass followed, each fix test first:

- Fixed: leaving the window (close, quit, open another project) while reviewing saved the Short as the showing timeline with no tab, and the review carried over into the next project. Now `save_and_release` leaves review first, `release_project` clears it, and an opened project that shows a timeline with no tab opens on its first tab (`showing_without_tab`, test `a_project_saved_mid_review_opens_on_a_tab`, red then green). The close path itself cannot be driven in a test, since a `Studio` cannot be built there.
- Fixed: a head or tail trim across a cut left a one-frame sliver of the clip on the far side of the cut, and a gap. Clips wholly inside the trimmed stretch are now removed, and a tail trim cuts every clip past the new end, the hook included. Tests `a_head_trim_past_a_cut_drops_the_clip_before_it` and `a_tail_trim_past_a_cut_drops_the_clip_after_it` (red then green). Trimming everything away is refused.
- Fixed: undo or redo of an edit to an Exported Short left it Exported. `carry_queue` now sets it back to To do when the step changes its clips. Test `undoing_an_edit_of_an_exported_short_puts_it_back_to_do` (red then green); `undo_never_changes_a_status` still holds for steps that leave the Short alone.
- Fixed (graded up from Minor): a render that could not start (the exporter still busy after a cancel) left a run of Shorts half alive, so a late finish could mark the wrong Short Exported. Every early return now ends the run. No unit test: the pane needs a `Studio`.

Deferred minors, left for later:
- A head trim can leave the hook longer than the Short's pictures (black under the title at the end); tail trims now cut it.
- Agent (API) exports mark a Short Exported for any export of its timeline, a part of it or any size too.
- Restyle cannot strip the old template's looks when that template is no longer installed.
- The export sheet's timeline picker, opened from the menu during review, can move the preview off the Short.
- "Export all ready" while an export runs, and Export on an empty Short, do nothing and say nothing.
- The review's hook field keeps typed words after an undo of Apply hook on the same Short.
- Changing an Exported Short's frame, rate or background leaves it Exported (only clip changes reset it).

Still to do outside this plan: the walkthrough in the window (the owner builds on the PC), and translations checked by native speakers (`statusToDo`, `markToDo` and `toFinish` were new terms in every language).


## Context and Orientation

Where things are. The git root is `/Users/neutrino/personal_projects/concat` (any checkout works). The Cargo workspace is `src/`, not the git root: every `cargo` command runs from `src/`. A build needs FFmpeg 7+ development libraries (`brew install ffmpeg` on macOS; on this Mac prefix cargo with `FFMPEG_DIR=/opt/homebrew/opt/ffmpeg`), `cmake`, a C++ toolchain (whisper.cpp is compiled in) and the toolchain pinned in `src/rust-toolchain.toml` (1.95.0). These were present on the owner's Mac on 2026-12-11. The owner's rule: check machine load (`sysctl -n vm.loadavg`) before tests or heavy builds, wait while the 1-minute figure is above about 8, and never run two heavy cargo jobs at once. Cheaper aliases exist in `src/.cargo/config.toml`: `cargo t` (workspace tests without the editor), `cargo t-app` (editor lib tests), `cargo lint`, `cargo lint-app`.

The crates, with dependencies pointing left: `concat-core` (time, frames) ← `concat-doc` (the document model; every edit is a `Command`, checked before it is kept, with undo) ← `concat-host` (sessions, project folders, previews, jobs, export, Shorts logic) ← `concat-api` (JSON requests and replies) ← `concat-mcp` (the API as MCP tools for AI agents). The editor window is the `concat` crate: Slint UI under `src/crates/concat/ui/`, Rust under `src/crates/concat/src/`. This plan touches all of these: the queue is a document fact (`concat-doc`); the logic both the window and agents share lives in `concat-host`; agents reach it through `concat-api`/`concat-mcp`; the window adds the controls.

Words used here. A *sequence* is a timeline (`concat_doc::model::Sequence`, id `SequenceId`); a *Short* is a sequence 1080x1920 made by `concat_host::shorts::make`. A *lane* is a track; an *item* or *clip* is one thing on a lane (`ItemId`). A *tick* is the model's unit of time (`Tick`, `TickDur`; `TICKS_PER_SECOND` in `src/crates/concat-core`). A *picture clip* is a video or image clip (`shorts::pictures_of` finds them). The *hook* is the title clip at 0:00 of a Short with the opening line ("bad timing..."), made by `shorts::hook` as a `Command::AddTextClip`. A *template* is a `ShortTemplate` (`src/crates/concat-host/src/shorts/templates.rs`: `id`, `name`, `layout`, `hook: Option<HookPart{style, seconds}>`, `looks: Vec<Look{package, params}>`); `templates::look(model, sequence, template)` builds the layout plus colour looks for a Short. A *batch* is `Command::Batch`, several commands applied as one undo step.

The view. `View` in `src/crates/concat-doc/src/model/sequence.rs` holds `showing: Option<SequenceId>` (the timeline commands act on) and `tabs: Vec<SequenceId>` (open tabs in order). It is saved with the document and is never an undo step: `Model::carry_view(present, restored)` in `src/crates/concat-doc/src/model/mod.rs` keeps the present view across undo and redo, dropping what the restored document lacks and bringing back tabs of sequences the step restores. The check `fn view` in `src/crates/concat-doc/src/model/check.rs` refuses a dangling `showing` or tab (`Rule::Dangling { what: "view.tabs", .. }`), a tab twice (`Rule::TabTwice`) and nothing showing (`Rule::NothingShowing`). Human words for each rule are in `rule_words` in `src/crates/concat-doc/src/file/mod.rs` (an exhaustive match, so a new `Rule` variant must get an arm). The project file writes the view by hand in `put_view` and reads it in `read_view` in that same `file/mod.rs`; a field at its default is left out and reads as its default; unknown keys are kept and written back; `EDITION` stays 1.

Commands. `Command` in `src/crates/concat-doc/src/commands/mod.rs` (no serde; the JSON form is a separate `Command` in `src/crates/concat-api/src/wire.rs`, converted by `to_doc`). `DuplicateTimeline { sequence, span, frame, name }` copies a stretch into a new sequence and always sets `view.showing` to it and pushes it onto `view.tabs` (`duplicate_timeline`, `src/crates/concat-doc/src/commands/project.rs` around line 442). `RemoveTimeline`, `SelectTimeline` (shows a sequence, adding a tab if missing; view only), `MoveTimeline`. `commands::apply(draft, command)` runs `ed.apply(command)` and then `ed.follow_heard()`, a follow-up pass every command gets. `commands::made(document, command)` applies to a scratch copy; ids are minted the same way in a scratch run and a real run of the same batch, so `shorts::make` can learn ids (the Short's, the hook's) from the scratch run.

Shorts today (`src/crates/concat-host/src/shorts/mod.rs`): `make(document, sequence, (from, to), frame, name, styling: Styling, hook: Option<HookAsk>) -> Result<Made, String>` returns `Made { command: Command /* Batch[copy, look, hook] */, short, pictures, skipped }`. `next_name`, `short_frame`, `hook_for`, `hook`, `HookStyle { Bold, Plate, Pop, Classic }` (with `style.title(text) -> Title`), `DEFAULT_HOOK_SECONDS`. Tests in `src/crates/concat-host/src/shorts/tests.rs` build a `Hist` (`History<Model, Command, ()>`) with helpers `landscape()`, `portrait()`, `gameplay(h, start)`, `exec(h, command)` and `warzone_short(h, edit, hook)`.

Export. `concat_host::export::Scope { timeline: Option<SequenceId>, range }` picks what to render; `ExportSpec { output, crf, preset, codec, ten_bit, rate_mode, bitrate_kbps, color_range, hdr }`. The editor's export sheet is `src/crates/concat/src/panes/export.rs` (`ExportPane`; `begin(&mut self, studio, overwrite)` builds `Scope { timeline: None, .. }` from the showing timeline and asks `Confirm::ReplaceExport` before replacing a file; results come back as `ExportMsg::Finished`). The project's export folder is remembered in preferences (`Preferences.export_folders`, `src/crates/concat/src/prefs.rs`), else the project folder. `recommended_kbps` in `panes/export.rs` gives the bitrate for a size and rate; `EXPORT_CRF` is in `src/crates/concat/src/studio.rs`.

The editor. `src/crates/concat/ui/app.slint` shows `StartScreen` when `on-start` and `Workspace` otherwise; Rust sets it from `Studio.on_start`. The left library pane is `MediaPane` in `src/crates/concat/ui/workspace/media-pane.slint`: a strip of `LibraryTab { glyph, label, current, clicked }` chips switching a private `property <int> tab` (Media 0, Audio 8, Text 1, Captions 9, Stickers 2, Transitions 3, Effects 4, Filters 5, Adjustments 7, Templates 6; the next free number is 10), with page bodies chosen by `if root.tab == N`. Keyboard actions are declared in `ACTIONS` in `src/crates/concat/src/keymap.rs` (`Action { id, defaults }`, display name in `name(id)`) and dispatched in `Studio::shortcut` (`src/crates/concat/src/studio/keyboard.rs`). The clip right-click menu rows come from `fn menu` in `src/crates/concat/src/studio/keyframes.rs` and are handled by `Studio::clip_action`; the app menu row `new-short` is built in that file too and dispatched in `src/crates/concat/src/lib.rs`. The Shorts panel is `src/crates/concat/ui/inspector/shorts-panel.slint` (global `Shorts`) with its Rust side in `src/crates/concat/src/studio/shorts.rs` (`shorts_new`, `shorts_span`, `short_template`, `publish_shorts`, `ShortsPanel`). Timeline tabs come from `doc.view.tabs` in `publish_lanes` (`src/crates/concat/src/studio/publish.rs`).

House rules. New files start with the SPDX header (`// SPDX-License-Identifier: AGPL-3.0-or-later` and a `SPDX-FileCopyrightText` line, copied from a neighbouring file). `missing_docs` is on and warnings are errors: every public item gets a plain-English doc comment in the voice of the code around it. Log with `log::` macros, never stdout (stdout is the MCP protocol). Every string the window shows is a key in `src/crates/concat/locales/en.json`, translated into all 27 locale files; `python3 scripts/locales.py --check` must pass. Format with `rustfmt +1.95.0 --edition 2024` on the files you change only (some upstream files are not formatted; do not reformat them). No new dependencies. Commit only when the owner asks, with `git commit -s`, ending the message with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Never push or open a pull request without being asked. This is a fork of `jub0t/concat`: prefer new modules (`shorts/queue.rs`, `studio/review.rs`, `ui/review/*.slint`) to growing large files.


## Plan of Work

### Milestone 1: the queue in the document

At the end, the document can hold a queue of Shorts with statuses, saved in the project file, kept across undo exactly as tabs are, and edited by four new commands. Nothing in the window uses it yet; the proof is `concat-doc` tests.

In `src/crates/concat-doc/src/model/sequence.rs` add, beside `View`:

    pub enum QueueStatus { ToDo, Ready, Exported }        // Clone, Copy, PartialEq, Eq, Debug, Default = ToDo
    pub struct Queued {                                    // Clone, PartialEq, Eq, Debug
        pub sequence: SequenceId,
        pub status: QueueStatus,
        pub source: Option<(SequenceId, Tick)>,            // where it was cut from, for "from 06:40"
        pub hook: Option<ItemId>,                          // the Short's hook title, if any
        pub template: Option<String>,                      // the ShortTemplate id it wears, if any
    }

and give `View` a field `pub queue: Vec<Queued>` (order added). Export these from `concat_doc::model` as `View` is.

Commands, in `src/crates/concat-doc/src/commands/mod.rs`, implemented in `src/crates/concat-doc/src/commands/project.rs` beside `select_timeline`:

- `DuplicateTimeline` gains `show: bool`. True keeps today's behaviour; false leaves `view.showing` and `view.tabs` untouched. Update every constructor (search `DuplicateTimeline {`), passing `show: true` except where this plan says otherwise.
- `QueueShort { sequence: SequenceId, source: Option<(SequenceId, Tick)>, hook: Option<ItemId>, template: Option<String> }` appends a `Queued` with status ToDo. Refused ("That timeline is already in the Shorts queue.") when it is queued; refused when the sequence does not exist. Label "Queue Short".
- `SetShortStatus { sequence: SequenceId, status: QueueStatus }`. A sequence not queued is refused ("That timeline is not in the Shorts queue."). Label "Set Short status".
- `SetShortParts { sequence: SequenceId, hook: Option<ItemId>, template: Option<String> }` replaces both fields of the entry (used after a restyle or a new hook). Same refusal. Label "Update Short".
- `CloseTab { sequence: SequenceId }` takes the sequence's tab away without deleting it. Only a queued sequence may be closed this way (else refused: "Only a Short in the queue can be closed without deleting it."). If it was showing, showing moves as `remove_timeline` moves it (the tab now at its place, else the one before, else the first tab); if no tab is left, the first other sequence is shown and given a tab. Label "Close tab".

`QueueShort` appends to the view only, but it is used inside the batch that makes a Short, so it rides that batch's undo step. `SetShortStatus`, `SetShortParts` and `CloseTab` change only the view and are therefore not undo steps on their own (see Surprises).

A follow-up rule every command gets: add `fn follow_queue(&mut self) -> Result<(), CommandError>` to `Ed`, called in `commands::apply` right after `ed.follow_heard()`. It drops entries whose sequence no longer exists; clears `hook` when that item no longer exists; clears `source` when that sequence no longer exists; and when the draft's changes add, remove or replace any item on a lane of a queued sequence whose status is Exported, sets that entry to ToDo (a change that only touches the view never does this). Read the draft's changes as `check.rs` does (`ModelChanges`, `items.added/removed/replaced`) and map an item's lane to its sequence with the existing lane lookup.

The check: in `fn view` in `check.rs`, refuse a queue entry naming no sequence (`Rule::Dangling { what: "view.queue", .. }`) and a sequence queued twice (new `Rule::QueuedTwice`; add its words to `rule_words`, e.g. "it is in the Shorts queue twice"). A dangling `hook` is not refused (the follow-up clears it). Run the view check also when the queue changed (it already runs when `changes.view` is set).

Undo carry: extend `carry_view` so the queue is carried like tabs. The result's queue is the present queue minus entries whose sequence the restored document lacks, plus each entry of the restored queue whose sequence the present document lacks (a step bringing a Short back), inserted after the entry that preceded it in the restored queue. Statuses always come from the present. For an entry in both, take the present one, except that a `hook` the present has as `None` is taken from the restored entry when that item exists in the restored document.

The file: in `put_view`, write `"queue"` only when non-empty, as an array of objects `{"timeline": <id>, "status": "todo" | "ready" | "exported", "from": {"timeline": <id>, "at": <tick>}, "hook": <item id>, "template": "<id>"}`, leaving out `from`, `hook` and `template` when absent; write ids and ticks with the same `Form` helpers the file uses elsewhere (`form::always`, `Tick`'s `Form`). In `read_view`, read it back; a missing `queue` is empty; a bad entry is set aside and written back the way a bad tab is (`hold_view_part("view/queue/-", ..)`), and map the new `Rule::Dangling { what: "view.queue" }` and `Rule::QueuedTwice` in `set_aside` to dropping that entry. `EDITION` stays 1: an older build keeps the unknown `queue` key and writes it back.

Tests (new file `src/crates/concat-doc/tests/shorts_queue.rs`, using the helpers of `tests/commands.rs`: copy the `Hist`, `exec`, `try_exec`, `project` helpers or move them into a shared `tests/runs`-style module if one fits):

- `a_duplicate_not_shown_leaves_the_view_alone`: `DuplicateTimeline { show: false, .. }` leaves `showing` and `tabs` as they were and the copy exists.
- `a_queued_short_starts_to_do_and_status_is_no_step`: queue, set Ready; `h.can_undo()` steps did not grow from the status change; status is Ready.
- `undoing_the_batch_that_made_a_short_drops_its_entry_and_redo_brings_it_back`: a `Batch[DuplicateTimeline{show:false}, QueueShort]`; undo: no entry; redo: the entry is back as ToDo.
- `undo_never_changes_a_status`: make and queue (one step), set Exported, then an undoable edit elsewhere and its undo: status still Exported.
- `editing_an_exported_short_puts_it_back_to_do`: set Exported, trim a clip of the Short: ToDo. Editing the full edit's clips leaves it Exported.
- `removing_a_queued_short_drops_its_entry_and_a_deleted_hook_clears`.
- `close_tab_keeps_a_queued_short_and_refuses_others`.
- `a_short_queued_twice_is_refused`.
- In `tests/file.rs`: `a_queue_reads_back_as_it_was` (all fields, all three statuses) and `a_queue_entry_of_nothing_is_set_aside_and_written_back`.

### Milestone 2: host logic shared by the window and agents

At the end, `concat-host` can make a Short straight into the queue, restyle a queued Short with another template, edit or add its hook, trim its ends, and name its export file. Proof: `concat-host` tests.

`make` gains a final parameter `placing: Placing`, with `pub enum Placing { Show, Queue, QueueAndShow }` in `shorts/mod.rs`, because three callers want three things: the editor's Add to Shorts queue wants the Short made and not shown (`Queue`), the editor's New Short wants it queued and shown (`QueueAndShow`), and an agent chooses (`Queue` or `Show`). `Show` is today's behaviour; `Queue` passes `show: false` and appends `QueueShort`; `QueueAndShow` passes `show: true` and appends `QueueShort`. The `QueueShort` carries `source: Some((sequence, from))`, `hook` = the id the scratch run's hook command created (`Applied.created` of the hook step, when there was one) and `template` = the template's id when `Styling::Template`. `Made` gains `pub hook: Option<ItemId>`.

New file `src/crates/concat-host/src/shorts/queue.rs` (declared `pub mod queue;` in `shorts/mod.rs`), with:

    pub fn restyle(document: &Document<Model>, short: SequenceId, to: &ShortTemplate, old: Option<&ShortTemplate>) -> Result<Command, String>
    pub fn set_hook(document: &Document<Model>, short: SequenceId, text: &str, style: HookStyle, seconds: f64) -> Result<Command, String>
    pub fn trim(document: &Document<Model>, short: SequenceId, edge: Edge, delta: TickDur) -> Result<Command, String>
    pub fn layout_all(document: &Document<Model>, short: SequenceId, layout: Layout) -> Result<Command, String>
    pub fn export_path(folder: &Path, name: &str) -> PathBuf
    pub fn exported(model: &Model, sequence: SequenceId) -> Option<Command>

`restyle` reads the Short's queue entry, then for every picture clip removes effects whose `package` appears in `old`'s looks (an `UpdateClip` with the filtered `effects`), applies `templates::look(model, short, to)` on the result, and, when there is a hook and `to.hook` is set, restyles the hook (`UpdateClip { patch: ItemPatch { title: Some(style.title(current words)) } }`) and sets its length to the part's seconds (`TrimClip` of its tail); finally `SetShortParts` with the new template id. One `Batch`, built on scratch copies with `made` as `make` does, so each part sees the one before. Refused like `make` when none of the pictures can take the layout.

`set_hook` edits the existing hook (words and style through `UpdateClip.title`, length through a tail `TrimClip`) or, when the entry has none (or it was deleted), adds one with `shorts::hook` and records it with `SetShortParts`. Blank words with an existing hook remove the hook (`RemoveClips`) and record `hook: None`.

`trim` works in the Short's own time. `Edge::Tail` with delta d: every clip whose end is the Short's end gets a tail `TrimClip` of d (no ripple). `Edge::Head` with delta d > 0 (later start): every non-hook clip that starts before d gets a head `TrimClip` up to d, then every non-hook clip moves left by d (`MoveClips`), so the Short still starts at 0; the hook stays at 0. A negative head delta (earlier start, using media the clips have) moves every non-hook clip right by |d| and then extends the heads of the clips that started at 0. Clamp so no clip falls below `MIN_LEN` and no head extends past its media; refuse with a message when nothing can move. One `Batch`.

`layout_all` applies `shorts::layout` to `pictures_of(model, short)`.

`export_path(folder, "Short 3")` returns `folder/Short 3.mp4` when free, else `folder/Short 3 (2).mp4`, `(3)`, and so on; it only reads the file system. `exported(model, sequence)` returns `Some(SetShortStatus { sequence, status: Exported })` when the sequence is queued.

Tests in `src/crates/concat-host/src/shorts/tests.rs` (or a new `shorts/queue_tests.rs` included by `#[cfg(test)] mod queue_tests;`), using the existing helpers:

- `a_short_made_into_the_queue_is_one_step_and_moves_nothing`: from a landscape edit with a tab on it, `make(.., Placing::Queue)`: showing and tabs unchanged; queue has the Short as ToDo with `source == Some((edit, from))`, `hook` pointing at the title at 0, `template == Some("warzone")`; one undo removes the Short and the entry.
- `restyle_replaces_the_old_templates_looks`: Warzone then Cinematic: no effect of Warzone's looks packages remains on any picture; Cinematic's are there; the hook words are unchanged and its style is Cinematic's.
- `set_hook_edits_in_place_and_adds_when_missing`.
- `trimming_the_head_keeps_the_short_at_zero_and_the_hook_in_place`: head +2 s: the first non-hook clip starts at 0 and shows content 2 s later; the hook still starts at 0 with its length.
- `trimming_the_tail_shortens_every_lane`.
- `an_export_name_never_overwrites` (a temp folder with `Short 3.mp4` gives `Short 3 (2).mp4`).

### Milestone 3: API and MCP

At the end an agent can make a Short into the queue, read the queue, set a status, and an export of a queued Short marks it Exported. Proof: `concat-api` tests and the MCP end-to-end test.

`ShortsCreate` in `src/crates/concat-api/src/message.rs` gains `#[serde(default)] queue: Option<bool>`; `shorts_create` in `src/crates/concat-api/src/lib.rs` passes `Placing::Queue` when true, else `Placing::Show`. The reply already carries the whole document (`EditorView.project`), so the queue is readable there with no new reply type; document the `view.queue` shape in `docs/MCP.md`.

The wire `Command` in `src/crates/concat-api/src/wire.rs` gains `SetShortStatus { timeline_id: String, status: WireQueueStatus }` (`"todo" | "ready" | "exported"`, camelCase like its neighbours), converted in `to_doc`. Add `"setShortStatus"` to `VIEW_STATE` in `src/crates/concat-corpus/src/run.rs`.

API exports: when an export job whose scope names a timeline finishes successfully, and that timeline is queued in the project, apply `shorts::queue::exported` to the project (find where the API records a finished export job, near `job_status` and the `Halt` handling in `lib.rs`; record the project path and timeline on the job when it starts).

The MCP `shorts_create` description in `src/crates/concat-mcp/src/tools.rs` gets one short sentence: "queue: true makes it into the Shorts queue without showing it." Run the tool-list budget test; if it fails, shorten the new sentence and the wire op's doc comment first, then the longest existing Shorts descriptions, and record what was cut in the Decision Log.

Tests: in the `concat-api` test module, `shorts_create_can_queue_without_showing` (reply's `project.view.queue` has the Short as todo; `view.showing` is the edit), `set_short_status_through_edit_apply_is_no_undo_step`, `an_export_of_a_queued_short_marks_it_exported` (export a short range with the test encoder settings the existing export tests use). In `src/crates/concat-mcp/tests/e2e.rs`, one call of `shorts_create` with `queue: true`.

### Milestone 4: adding to the queue in the window

At the end, in the window: Shift+Q, the clip right-click menu row "Add to Shorts queue", the app menu row of the same name and a Shorts panel button beside New Short each make the Short into the queue without moving the view; New Short also queues; the Shorts library tab shows the queue and a badge; closing a queued Short's tab keeps it.

In `src/crates/concat/src/studio/shorts.rs`, factor `shorts_new` so both paths share it: `fn shorts_make(&mut self, hook: &str, look: Option<(i32, f32)>, placing: Placing)`; `shorts_new` calls it with `QueueAndShow` (and keeps its select-first-picture and seek-to-0 behaviour); new `pub fn shorts_queue(&mut self, hook: &str, look: Option<(i32, f32)>)` calls it with `Queue`, leaves selection and playhead alone, and notifies `shorts.queued` ("Added {0} to the Shorts queue"). Same refusals as New Short (`shorts.newOnShort`, `shorts.markFirst`).

Key: add `Action { id: "add-to-queue", defaults: &["shift+q"] }` to `ACTIONS` with its name key `shortcuts.addToQueue`, and handle `"add-to-queue" => self.shorts_queue("", None)` in `Studio::shortcut`. Menus: a clip-menu row `add-to-queue` in `fn menu` (enabled when `shorts_span().is_some()` and the showing timeline is not vertical), handled in `clip_action`; an app-menu row `add-to-queue` next to `new-short`, dispatched in `lib.rs`. Panel: a button "Add to queue" beside New Short in `shorts-panel.slint` (`callback queue-short(string, int, float)`), wired in `lib.rs` like `on_new_short`.

Library tab: give `LibraryTab` an `in property <int> count: 0;` drawn as a small badge (accent colour of the Export button, hidden at 0), and add a Shorts chip after Captions: `LibraryTab { glyph: <a vertical-rectangle glyph from Glyph>; label: I18n.t("shorts.queueTab"); count: Editor.shorts-left; current: root.tab == 10; clicked => { root.tab = 10; } }`. Page 10's sidebar shows "To finish" and "Exported" with counts; its body lists queue entries (name, length, "from 06:40", a status chip) with Review queue and Export all ready buttons, and each row's click opens the review screen at that Short. Publish from Rust (new `src/crates/concat/src/studio/review.rs`, `publish_queue`) an `Editor.shorts-left: int` and an `Editor.shorts-queue: [ShortRowData]` (`id`, `name`, `length` text, `from` text, `status: int`), rebuilt only when the queue or a queued sequence changes (keep one `VecModel` and `sync` it, as `publish_lanes` does with tabs). Thumbnails are not part of this plan (see Interfaces).

Tab close: in `on_tab_close_requested` in `lib.rs`, apply `Command::CloseTab` when the sequence is queued, else `RemoveTimeline` as today.

Strings (all in `en.json` and the 26 other locales): `shortcuts.addToQueue`, `shorts.addToQueue`, `shorts.queued`, `shorts.queueTab`, `shorts.toFinish`, `shorts.exported`, `shorts.statusToDo`, `shorts.statusReady`, `shorts.statusExported`, `shorts.reviewQueue`, `shorts.exportAllReady`, `shorts.fromTime`, `shorts.queueEmpty` ("Mark a highlight and press Shift+Q to queue a Short."). The earlier session translated with a helper script; any careful method is fine, `locales.py --check` must pass.

Tests (`cargo t-app`): in a `#[cfg(test)]` module of `studio/review.rs` or the existing studio tests, `queueing_leaves_the_edit_where_it_was` (showing, tabs, playhead and selection unchanged; queue has one entry; `shorts_left() == 1`) and `closing_a_queued_shorts_tab_keeps_it`.

### Milestone 5: the review screen

At the end, Review queue swaps the window to the review screen, and Back returns to the timeline that was showing.

Rust: `Studio` gains `pub review: Option<Review>` with `pub struct Review { back_to: Option<SequenceId>, at: SequenceId }` (in `studio/review.rs`). `review_open(at: Option<SequenceId>)` remembers `showing` in `back_to`, applies a new doc command `Command::ShowTimeline { sequence }` (in `commands/project.rs` beside `select_timeline`: sets `view.showing` without touching tabs; view only, so it is no undo step and the check and undo carry need nothing new; refused for a sequence that does not exist), and sets `review`. Add `a_timeline_shown_without_a_tab_is_no_step` to the Milestone 1 test file when adding it. `review_back()` shows `back_to` (or the first tab) and clears `review`. `review_step(+1 | -1)` moves to the next or previous queued Short in queue order, stopping at the ends. `review_open_in_editor()` applies `SelectTimeline` (gives the Short a tab), clears `review`. `review_mark_ready()` toggles Ready and ToDo with `SetShortStatus`. `review_delete()` asks with the existing confirmation sheet (new `Confirm::DeleteShort { sequence }`) and then applies `RemoveTimeline`, moving to the next Short or back when none is left. Controls call the Milestone 2 functions on `self.document` and `self.apply` the result: `review_template(index)` (`restyle` with the entry's old template looked up in `short_templates`), `review_layout(index)`, `review_hook(text, style, seconds)`, `review_trim(head_delta_seconds, tail_delta_seconds)`.

Slint: `app.slint` gets `in property <bool> reviewing;` and shows `ShortsReview` (new `src/crates/concat/ui/review/review.slint`) when `!on-start && reviewing`, `Workspace` when `!on-start && !reviewing`. The layout follows the mockup: a top bar (Back to "<timeline name>", "Shorts review · 2 of 3", Export all ready); a left strip of queue rows (selected row outlined in the accent); the centre reusing the workspace's preview component (`src/crates/concat/ui/workspace/preview-pane.slint`) with play/pause and Prev/Next; a right column with Trim (start and end steppers in seconds), Template, Layout, Hook words, style and seconds, then Open in editor, Mark ready, Delete Short and Export. Keyboard in review: Space plays, Left/Right arrows step Prev/Next, Escape goes back. Undo and redo work as everywhere.

Strings: `review.title` ("Shorts review"), `review.position` ("{0} of {1}"), `review.back` ("Back to {0}"), `review.prev`, `review.next`, `review.trim`, `review.start`, `review.end`, `review.openInEditor`, `review.markReady`, `review.markToDo`, `review.delete`, `review.deleteTitle`, `review.deleteMessage`, `review.export`, `review.empty` ("Nothing left in the queue.").

Tests: `review_back_returns_to_the_timeline_that_was_showing`, `review_steps_in_queue_order_and_stops_at_the_ends`, `deleting_the_last_short_leaves_review`.

### Milestone 6: one-click export and Export all ready

In `src/crates/concat/src/panes/export.rs` add `pub fn begin_short(&mut self, studio: &mut Studio, sequence: SequenceId)`: folder = the remembered export folder for this project, else the project folder; output = `shorts::queue::export_path(folder, short name)`; scope `Scope { timeline: Some(sequence), range: None }`; spec `ExportSpec { codec: H.264, ten_bit: false, hdr: false, color_range: Limited, rate_mode: Average, crf: EXPORT_CRF, preset: the sheet's preset, bitrate_kbps: recommended_kbps(1080x1920, the Short's rate), output }`; then the same spawn path `begin` uses, with the sheet open in its progress phase. Never ask to replace (the path is always free). On `ExportMsg::Finished(Ok)` for a Short, apply `shorts::queue::exported`. `pub fn begin_ready(&mut self, studio)` keeps a list of the Ready Shorts and starts the next one each time one finishes; a failure or cancel stops the run and says which Short failed. Wire review's Export and Export all ready (review top bar and Shorts tab) to these.

Tests: `an_export_path_for_a_short_is_free_and_named_after_it` at the pane level if the pane has tests; otherwise rely on Milestone 2's `export_path` test and verify in the window (Milestone 7).

### Milestone 7: walkthrough and gate

Walk through the acceptance below in the window (use the repository's `run-concat` skill; a debug build is fine), capture screenshots of the badge, the review screen and the exported file's size, then run the CI gate and write the retrospective.


## Concrete Steps

All commands from `src/` (for example `cd /Users/neutrino/personal_projects/concat/src`), after checking load:

    sysctl -n vm.loadavg        # wait while the first number is above about 8

Per milestone:

    FFMPEG_DIR=/opt/homebrew/opt/ffmpeg nice -n 10 cargo test -p concat-doc --test shorts_queue
    FFMPEG_DIR=/opt/homebrew/opt/ffmpeg nice -n 10 cargo test -p concat-doc
    FFMPEG_DIR=/opt/homebrew/opt/ffmpeg nice -n 10 cargo test -p concat-host shorts
    FFMPEG_DIR=/opt/homebrew/opt/ffmpeg nice -n 10 cargo test -p concat-api -p concat-mcp -p concat-corpus
    FFMPEG_DIR=/opt/homebrew/opt/ffmpeg nice -n 10 cargo t-app
    python3 ../scripts/locales.py --check

Expected: each new test named above passes; each fails before its milestone's change (write the tests first). `locales.py --check` exits 0.


## Validation and Acceptance

In the window (`FFMPEG_DIR=/opt/homebrew/opt/ffmpeg cargo run -p concat`), with a 16:9 project holding a 20-second gameplay clip:

1. Mark In at 2 s and Out at 8 s, press Shift+Q. A notice reads "Added Short 1 to the Shorts queue". The timeline, its tab row and the playhead are unchanged. The left pane's Shorts tab shows a badge "1"; opening it lists "Short 1 · 6s · from 0:02 · To do".
2. Mark another stretch and use the clip right-click menu's Add to Shorts queue: badge "2".
3. Press Review queue. The window shows the review screen with "Shorts review · 1 of 2", the 9:16 preview of Short 1 with its hook. Change the hook words: the preview updates; Cmd+Z undoes it. Press Next: Short 2. Press Mark ready on Short 2.
4. Press Export on Short 1. Progress shows; afterwards `Short 1.mp4` exists in the export folder, `ffprobe` reports 1080x1920, Short 1 shows Exported, the badge is "1". Trim Short 1's end by a second: it shows To do again and the badge is "2".
5. Press Export all ready: Short 2 exports to `Short 2.mp4`. Export Short 1 again: it writes `Short 1 (2).mp4`, not over the first.
6. Press Back: the full edit's timeline is showing as before. Save, close and reopen the project: the queue and statuses are as they were.
7. Open in editor on a Short gives it a tab; closing that tab leaves it in the queue.

Through MCP (or `cargo run -p concat-cli -- api '<json>'`): `shorts.create` with `"queue": true` replies with `project.view.queue` holding the new timeline as `"todo"` and `view.showing` unchanged; an `edit.apply` of `{"op":"setShortStatus","timelineId":"…","status":"ready"}` leaves `canUndo` as it was.

The CI gate, from `src/`:

    cargo fmt --check     # only files this plan changed must be clean; upstream unformatted files are known
    cargo clippy --workspace --exclude concat --all-targets -- -D warnings
    cargo clippy -p concat --lib --profile test -- -D warnings
    cargo test --workspace
    cargo test --workspace --doc
    python3 ../scripts/locales.py --check

Inputs the milestones' tests must also cover, because a person will meet them: Shift+Q with nothing marked and nothing selected (the `shorts.markFirst` notice, nothing made; test `queueing_with_no_span_makes_nothing` in Milestone 4); the full edit a Short was cut from being deleted (the Short and its entry stay, `from` disappears; test `deleting_the_source_edit_keeps_the_short` in Milestone 1); Review queue or Export all ready with nothing to act on (the buttons are disabled, and review on an empty queue shows `review.empty` with only Back; test `review_of_an_empty_queue_shows_nothing_to_do` in Milestone 5); the project closed or another opened while reviewing (`review` is cleared in the project-close path in `src/crates/concat/src/studio/project_files.rs`; test `closing_the_project_leaves_review` in Milestone 5); and a cancelled or failed export in Export all ready (nothing after it is exported, the failed Short keeps its status, the notice names it; checked in the window in Milestone 7).

On 2026-12-11 the first clippy line already failed on upstream code this branch does not touch (`clippy::result_large_err` at `src/crates/concat-host/src/net.rs:164` and `:180`, with the local 1.95.0 clippy). Do not "fix" upstream code silently: note whether it still fails and tell the owner.


## Idempotence and Recovery

All steps are code edits and tests and can be repeated. Tests use temporary folders, never the owner's projects. Window checks use a copy of a demo project in a temporary folder; project folders are locked while open (`concat.lock`), so close the window before reusing a folder. A failed export leaves no Short marked Exported. If a file-format change misbehaves, an older build still opens the project: it keeps the `queue` key untouched.


## Artifacts and Notes

The project file's view after two queued Shorts, one exported (ids illustrative):

    "view": {"showing": "tl1", "tabs": ["tl1"],
             "queue": [{"timeline": "tl2", "status": "exported", "from": {"timeline": "tl1", "at": 240000}, "hook": "it9", "template": "warzone"},
                       {"timeline": "tl3", "status": "todo", "from": {"timeline": "tl1", "at": 960000}, "hook": "it15", "template": "warzone"}]}


## Interfaces and Dependencies

No new dependencies. At the end of the work these exist:

In `concat_doc::model` (`src/crates/concat-doc/src/model/sequence.rs`): `QueueStatus { ToDo, Ready, Exported }`, `Queued { sequence, status, source: Option<(SequenceId, Tick)>, hook: Option<ItemId>, template: Option<String> }`, `View.queue: Vec<Queued>`.

In `concat_doc::commands::Command`: `DuplicateTimeline { .., show: bool }`, `QueueShort { sequence, source, hook, template }`, `SetShortStatus { sequence, status }`, `SetShortParts { sequence, hook, template }`, `CloseTab { sequence }`, `ShowTimeline { sequence }` (sets `view.showing` only; added in Milestone 5). `Rule::QueuedTwice`.

In `concat_host::shorts`: `pub enum Placing { Show, Queue, QueueAndShow }`; `make(.., hook: Option<HookAsk>, placing: Placing) -> Result<Made, String>`; `Made.hook: Option<ItemId>`. In `concat_host::shorts::queue`: `restyle`, `set_hook`, `trim`, `layout_all`, `export_path`, `exported` with the signatures given in Milestone 2.

In `concat_api`: `ShortsCreate.queue: Option<bool>`; wire `Command::SetShortStatus { timeline_id, status }`.

In the editor: `Studio::shorts_queue`, `Studio.review: Option<Review>`, `review_open/back/step/open_in_editor/mark_ready/delete/template/layout/hook/trim`, `ExportPane::begin_short`, `ExportPane::begin_ready`; keymap action `add-to-queue` (Shift+Q); Slint `LibraryTab.count`, library page 10, `ShortsReview` screen, `app.slint` `reviewing`.

Left to the builder: thumbnails for queue rows (a later improvement; rows show name, length, origin and status); exact styling within the mockup; the exact place the API notices a finished export job.


Revision note (2026-12-11): first version, written from the design agreed with the owner and a builder check of it.
