# Shorts queue: design

Date: 2026-12-11. Branch: `feat/shorts-editor`. Builds on the Shorts editor
of `.agent/plans/2026-12-10-shorts-editor.md` (New Short, Short templates,
the Shorts panel, export of a chosen timeline).

## Why

The owner edits long first-person Warzone recordings and cuts several
YouTube Shorts out of each. Today New Short makes the Short and switches to
it at once, which breaks the flow of editing the full video: every
highlight means leaving the edit, styling a Short, exporting, and coming
back. The owner wants to keep editing the full video, drop highlights into
a queue as they find them, and later work through the queue in one
focused pass: adjust each Short, preview it, export it.

Success: during an edit, a highlight goes into the queue in one key press
without the view moving; the Shorts tab on the left shows how many are
left; a review screen steps through them one by one; each can be exported
on its own or all the ready ones together; the queue survives closing the
project.

## Goals

- **Add to Shorts queue** from the full edit: the marked In/Out span, or
  else the span of the selected clips (exactly the span New Short uses
  today, `Studio::shorts_span`). The Short is made at once with the chosen
  template and hook (exactly as New Short makes it, `shorts::make`), but
  the view does not move: no tab opens, the showing timeline and the
  playhead stay where they were, and a notice says “Added Short N to the
  queue”.
- A **Shorts icon tab** in the left library pane, with a count badge of the
  queued Shorts not yet exported, a compact list of the queue, and a
  **Review queue** button.
- A **review screen** (the owner chose this over a list that opens Shorts
  in the normal editor): the whole window shows one queued Short at a time
  with a large 9:16 preview, a strip of the queue down the left, Prev and
  Next, and only the Short controls on the right (trim of its two ends,
  template, layout, hook text, hook style and seconds). Buttons: **Open in
  editor**, **Mark ready**, **Export**, and in the top bar **Back to
  [timeline]** and **Export all ready**.
- Each queued Short has a status: **To do** (new), **Ready** (the owner
  marked it), **Exported** (an export of it finished). Exporting sets
  Exported whether or not it was Ready.
- The queue and statuses are saved with the project.
- MCP: `shorts_create` gains `queue: true` (make the Short into the queue
  without showing it); the queue and statuses can be read and a status set
  through MCP.

## Non-goals

- A Short that follows later edits of the full video. **Decided: snapshot.**
  A queued Short copies its stretch when it is added (as New Short does
  now); later edits to the full video do not reach it.
- Changing several queued Shorts at once (one template on all of them).
- Uploading to YouTube, titles, descriptions, scheduling.
- Reordering the queue by drag (it is in the order Shorts were added).

## Anti-goals (a failure even if it works)

- Adding to the queue changes the full edit, moves its playhead, or
  switches the timeline. The whole point is not to interrupt the edit.
- Undo un-marks an export, or brings back a status the owner already
  changed. Statuses are workflow, not edits.
- A queued Short is lost when the project is closed and opened again.
- The tab row fills with one tab per queued Short.

## Constraints and facts about the code today

- A Short is its own `Sequence` (timeline), 1080×1920, made by
  `concat_host::shorts::make`, applied as one undo step (`Command::Batch`).
  That batch begins with `DuplicateTimeline`, which today always sets
  `view.showing` to the copy and pushes it onto `view.tabs`
  (`concat-doc/src/commands/project.rs`).
- `View { showing, tabs }` (`concat-doc/src/model/sequence.rs`) is saved
  with the document and is never a step of undo. `Model::carry_view` keeps
  the present view across undo/redo, dropping what the restored document
  lacks and bringing back tabs of sequences the step restores. The check
  (`model/check.rs`) refuses a dangling `showing`/tab and a tab twice; it
  does not require every sequence to have a tab.
- Closing a timeline tab deletes that timeline (with a confirmation). There
  is no "open but tabless" timeline today. A queued Short will be the
  first: a sequence that exists with no tab.
- The window shows either the start screen or the workspace
  (`ui/app.slint`, `on-start`). The review screen is a third screen of the
  same kind.
- Export can already render a chosen timeline
  (`concat_host::export` `timeline: Option<SequenceId>`, used by MCP
  `export_start`).
- Keys: **Q is taken** (delete left). Shift+Q is free by default.
- Every user-facing string goes through `I18n` in all 27 locales
  (`locales.py --check` must pass).

## Approaches considered

Where the queue and the statuses live:

1. **In the document's view, saved, outside undo (chosen).** `View` gains
   the queue, kept by `carry_view` the way tabs are. Undo of "add to queue"
   removes the Short (its timeline goes with the undone batch, so its queue
   entry drops), but undo never changes a status.
2. On each Short's `Sequence`, as part of the document and of undo.
   Simpler, but Cmd+Z after an export would put the Short back to To do.
3. Editor memory only. The queue would empty when Concat closes.

The owner chose 1.

How queued Shorts are worked through (owner chose B):

- A. A list in the Shorts tab; clicking opens the Short as a normal
  timeline tab with the whole editor.
- **B. A review screen (chosen)**, with Open in editor for anything the
  Short controls don't cover.

## The design

### Document (`concat-doc`)

- `View` gains `queue: Vec<Queued>`, `Queued { sequence: SequenceId,
  status: QueueStatus }`, `QueueStatus { ToDo, Ready, Exported }`. In the
  order added. Saved in the project file alongside the view's tabs, with a
  file-format change handled as the format already handles new view
  fields (a file without it reads as an empty queue).
- Check: a queue entry naming no sequence is dangling; a sequence queued
  twice is refused.
- `carry_view` carries the queue the way it carries tabs: the present
  queue, minus sequences the restored document lacks, plus entries the
  restored document had for sequences the step brings back, at their
  place. Statuses always come from the present.
- `DuplicateTimeline` gains a way to make the copy **without showing it**
  (e.g. `show: bool`, default true so existing files and callers keep their
  meaning), and a way to put the copy in the queue as To do. Removing a
  timeline drops its queue entry.
- New view-only commands (not undo steps, like `SelectTimeline`): set a
  queued Short's status; close a queued Short's tab without deleting it.
  (Deleting a Short is the existing `RemoveTimeline`, which also drops its
  queue entry.) `SelectTimeline` on a queued Short works as today (shows it,
  gives it a tab); the Short stays in the queue.

### Host (`concat-host::shorts`)

- `make` gains the choice to make the Short queued and unshown (passed
  through to `DuplicateTimeline`). Its one-undo-step property holds.

### Editor (`concat`)

- **Add to Shorts queue**: Shift+Q (a new keymap action), the timeline's
  right-click menu, and a button in the Shorts panel beside New Short. Uses
  the panel's current template and hook settings, like New Short. Refused
  with the same notices as New Short (no span, already vertical).
- **Shorts icon tab** in the left library pane, placed right after
  Captions so it is not behind the scroll arrow. Badge: count of queue
  entries not Exported (hidden at 0, using the existing count support of
  the library tabs). Body: the queue as a list (9:16 thumbnail, name, span
  length, status chip), grouped as To finish / Exported, plus **Review
  queue** (and Export all ready).
- **Review screen**, a third window screen beside start and workspace.
  - Entering remembers the timeline that was showing; **Back** returns to
    it. While reviewing, `view.showing` is the reviewed Short, with no tab.
    (Builder: the remembered timeline is editor state; if the project is
    saved while reviewing, `showing` is saved as the Short, and that is
    acceptable.)
  - Left strip: the queue, each with thumbnail and status; click to jump.
  - Centre: preview of the Short with play/pause and a time readout; Prev
    and Next step through the queue in order, wrapping is not needed.
  - Right: trim of the Short's start and end (moving the first/last clips'
    edges, within the media they have, as one undo step each); the Shorts
    panel controls that exist today (template, layout, hook text/style/
    seconds) acting on the reviewed Short.
  - **Open in editor**: leaves review and shows the Short as a normal tab
    (`SelectTimeline`), still queued.
  - **Mark ready** toggles Ready/To do.
  - **Export**: exports this Short at once with the fixed Shorts settings
    (see Owner's answers), never overwriting; on success sets Exported. **Export all ready**: queues an export of every Ready Short,
    one after another, each setting Exported as it finishes. Progress uses
    the existing export progress UI.
  - Undo/redo work on the reviewed Short's edits as anywhere else.
- Every new string in all 27 locales.

### MCP (`concat-api`, `concat-mcp`)

- `shorts_create`: optional `queue` (default false). With true, the Short
  is made queued and unshown; the result still names it.
- A way to read the queue (ids, names, statuses), and to set a status:
  either a new `shorts_queue` tool or fields on `project_get`/
  `timeline_read`. (Builder's call which, kept consistent with the
  existing tool style in `docs/MCP.md`.)
- Exporting a queued Short through `export_start` with its `timeline` sets
  it Exported, as the editor does.

### Tests

- Doc: queue survives save/load; dangling/twice refused; undo of an add
  removes the entry; undo never changes a status; a redo that brings a
  Short back brings its entry back; removing a timeline drops its entry;
  making a Short unshown leaves `showing` and `tabs` untouched.
- Host: `make` queued is one undo step and leaves the view alone.
- API: `shorts_create` with `queue`; reading and setting statuses.
- Editor: the badge count, add-to-queue leaves the playhead and timeline,
  review enter/back restores the timeline.
- Respect the project's test-cost rules (`cargo t`, `cargo t-app`; check
  machine load before running).

## Settled after the builder check (designer's calls, owner to check)

- **Review controls edit the Short itself.** Today the Shorts panel only
  styles a Short while making it. In review it must change a made Short:
  - Changing the template *replaces* the Short's look: the effects the old
    template added are removed, the new template's layout and effects go
    on every picture clip. Hand-set pans and crops on those clips are reset
    by a template change (the panel says so). Trims and hook text stay.
  - Layout applies to every picture clip of the Short (no selection
    needed).
  - The hook fields edit the Short's existing hook (words, style,
    seconds), and add one if it has none. To find it again, `Queued`
    records the hook's clip id (`hook: Option<ItemId>`); a hook deleted by
    hand is simply none.
  - Each change is one undo step. This is new host work (re-apply a
    template; find and replace the hook) and the largest piece of the plan.
- **Leaving the queue, tabs and project.**
  - Closing the tab of a *queued* Short only closes the tab; the Short stays
    in the queue (a new close-tab-only path). Closing a tab of an
    unqueued timeline still deletes it, as today.
  - Review and the Shorts tab offer **Delete Short** (with the usual
    confirmation, one undo step), for a highlight that turned out bad.
  - There is no "take out of the queue but keep": a Short leaves the queue
    by being deleted. (A tabless, unqueued timeline would be unreachable.)
- **Trim** is in the Short's own time (0:00 to its end). Moving the start
  trims every lane's clips at that edge and shifts everything so the Short
  still starts at 0; the hook stays at 0. Moving the end trims every lane's
  clips at the end. Limited by the media the clips have. The queue list
  and strip also show where the Short came from ("from 06:40"), so
  `Queued` records its source: `source: Option<(SequenceId, Tick)>`
  (display only; a deleted source just hides it).
- **Editing an Exported Short** (any undoable change to its timeline) sets
  it back to To do, so the badge and Export all ready notice it again.
- **MCP queueing** follows the existing rule of `docs/MCP.md`: agents edit
  projects of their own, not the one open in the window. Shorts an agent
  queues show in the editor when that project is opened. Live updating of
  the open window (#337) is out of scope.

## Owner's answers (2026-12-11)

- **Export of a Short is one click, no dialog.** Fixed Shorts settings:
  1080×1920, H.264 at high quality, the frame rate of the source recording
  (the Short's own sequence rate). Written to the project's export folder
  (the folder the project remembers; the project folder's default if none),
  named after the Short. **Never overwrites**: a taken name becomes
  "Short 3 (2)", "Short 3 (3)" and so on. **Export all ready** runs them one
  after another through the existing export progress display, which blocks
  the window while it runs; that is accepted.
- **New Short also queues.** A Short made by New Short joins the queue as
  To do and is then shown in its tab, as today. `shorts_create` from MCP
  queues too when `queue` is true; without it, the Short is made and shown
  as today and not queued. Shorts in projects made before this feature are
  not brought into the queue.

## Left to the builder

- Exact file-format spelling of the queue and its version handling.
- Thumbnail source for queue items (a frame from the Short).
- Exact review-screen layout within the mockup
  (`2026-12-11-shorts-queue-mockup.html`, beside this file; option B),
  styled with the editor's existing components.
- MCP surface shape for reading/setting the queue (see above).
