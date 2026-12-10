# Shorts editor: vertical layouts for 16:9 gameplay

Date: 2026-12-10 · Branch: `feat/shorts-editor` · Fork: `neutrino225/Concat`

## Intent

The owner posts Warzone gameplay to YouTube and wants to turn it into
YouTube Shorts (9:16) inside Concat, by hand in the editor and through an
AI agent over MCP. Today Concat can make a 1080x1920 project and place a
16:9 clip in it, but the clip lands letterboxed: a thin strip in the
middle. Turning it into a good vertical cut means working out scale and
offset numbers by hand, clip by clip, and keyframing pans as numbers that
mean nothing in terms of the source picture.

Success: open a 9:16 project with gameplay on the timeline, pick
**Crop** (gameplay fills the screen around the crosshair) or **Fit + blur**
(whole gameplay, blurred copy behind it), apply it to every clip in one
step, and pan the crop to the minimap or the killfeed at the moments that
need it. Through MCP, an agent does the same with three or four calls.

## Goals (v1)

1. **Crop layout** - a clip's picture fills a vertical frame, showing a
   window of the source chosen by its centre and a zoom. Default: centred
   (the crosshair).
2. **Fit + blur layout** - the whole 16:9 picture, fitted to the width,
   over its own blurred, enlarged copy. Optional zoom (to trim the HUD
   edges) and a vertical shift (to leave room for a hook title).
3. **Apply to many clips at once** - a whole cut of gameplay, one undo step.
4. **Pan keys in source terms** - "at 0:12 look at x=0.85, y=0.2, zoom
   1.4" in shares of the source picture, written as ordinary keyframes.
5. **Editor UI** - a Shorts section in the clip inspector with the
   layout choice and a small picture of the source at the playhead with
   a draggable, resizable window rectangle; "Add pan key here".
6. **MCP tools** for all of the above.
7. **Auto-follow** (last milestone, may slip to v2) - track a person
   through a clip with the person-segmentation model already in the app
   and write smoothed pan keys. Useful for talking/IRL footage, not for
   gameplay.

## Non-goals (v1)

- Face cam layouts (picking a webcam box inside the video and stacking
  it). The owner does not record a face cam yet. The design must not make
  it harder later (see "Later").
- Transcription-driven features (highlight finding, silence cutting,
  word-by-word captions) - planned for later.
- Floating insets (a cropped minimap over the crop) - later.
- Changes to the project file format, the renderer, or the document
  model. Everything is written as existing edit commands.
- A new "Shorts mode" for the whole window.

## Anti-goals

- A layout that shows black edges when panned or zoomed. The window is
  always clamped inside the source.
- Edits that need several undos to take back. One action, one undo step.
- Numbers in the UI or the API that are in frame terms (offsets, scale)
  when the user is thinking in source terms ("the top-right corner").
- Diverging from upstream more than needed: new code lives in new files
  where possible, so pulling `jub0t/concat` stays easy.

## Constraints (from the codebase)

- Picture geometry (`concat-render/src/plan.rs`, `Geometry::of`; mirrored
  in `concat/src/studio/stage.rs:80`): crop -> **fit (contain)** into the
  frame -> scale about the centre -> offset. Offsets are shares of the
  frame's width/height from centre, positive right/down, clamped to ±3;
  scale is clamped to 0.05-8. Crop is **not** animatable; scale and
  offsets are (`Animated<f64>`, `SetClipKey`).
- Blurred fill already exists: `Picture.background = Some(Background::Blur
  { amount })` on an item ("its own frame, enlarged to cover and
  blurred").
- One API call is one undo step only if it applies one doc command;
  `Command::Batch` groups commands but cannot name ids minted inside it.
  The layouts here mint nothing, so `Batch` is enough.
- Keyframe `at` is content time (`Tick`); the wire form is a 0-1 share of
  the clip (`wire.rs:2296`). Clips may have speed changes.
- MCP tool list must stay under the schema budget test
  (`schema.rs:460`: 190 KB total, 72 KB per tool) - it is near the limit,
  so new tools need short schemas.
- House rules: SPDX header on new files, `missing_docs` with
  `-D warnings`, plain-English doc comments in the surrounding voice,
  `log::` not stdout, every UI string a locale key
  (`scripts/locales.py`), rustfmt width 100, no new dependencies, commits
  signed off (`-s`).
- Building locally needs `cmake` (whisper.cpp), which is not installed on
  the owner's Mac yet (`brew install cmake`); FFmpeg 9 and Rust are.

## Approaches considered

**A. Layouts as ordinary clip edits (chosen).** A Shorts module computes
scale/offset/background values and keyframes from a source-space window
and applies them as normal edit commands in one batch. No file-format or
renderer change; works on any existing project; easy to keep in step with
upstream. Trade-off: the applied result is plain keyframes - to change a
layout you re-apply it, rather than editing a stored "window" setting.

**B. A stored, animatable source window on every clip.** A new keyframed
property in the document, drawn by both renderers, editable directly on
the monitor. Cleaner to edit afterwards, but roughly three times the work
(file format, CPU and GPU render paths, validation rules) and a large
drift from upstream.

The owner left the choice to us ("pick whichever is best"); A was picked
because it delivers the Warzone workflow fastest, and B can still be
layered on later without throwing A away.

## Design

### The window (shared vocabulary)

A **window** is the part of the source the vertical frame shows:

- `x`, `y` - its centre, as shares of the source's width and height
  (0-1). Default 0.5, 0.5.
- `zoom` - 1 is the largest window of the frame's aspect that fits in
  the source (for 16:9 into 9:16: the full source height, 31.6% of its
  width). 2 is half that size each way. Range 1 to the most the scale
  clamp allows (8 / cover-scale; about 2.5 for 1920x1080 into
  1080x1920).

Mapping a window to the clip's picture (no crop used, so everything
stays animatable). With source `W x H`, frame `Fw x Fh`, any existing
crop `c` leaving `cw x ch` of the source:

```
fit    = min(Fw/cw, Fh/ch)                  // the renderer's contain fit
cover  = max(Fw/(cw*fit), Fh/(ch*fit))      // scale at which it covers
scale  = cover * zoom
shown  = (cw*fit*scale, ch*fit*scale)       // drawn picture size, px
offset_x = (0.5 - x) * shown.w / Fw
offset_y = (0.5 - y) * shown.h / Fh
```

`x`, `y` are first clamped so the window stays inside the source
(`|offset_x| <= (shown.w - Fw) / (2*Fw)`, same for y), which is what
keeps black edges out. Existing crop is respected, not cleared: `x`, `y`
are shares of the cropped picture. The inverse mapping (picture ->
window) exists too, so the UI can draw the current window from a clip's
values.

This lives as pure functions in **`concat-host/src/shorts.rs`** with unit
tests, including one that checks the result against the renderer's own
`Geometry::of` so the maths cannot drift from what is drawn.

### Layouts

- **Crop** `{ x, y, zoom }` - sets `scale` and `offset_x/offset_y` to the
  window, **clears their existing keys**, and clears `background`. It
  also **resets stretch to 1 and rotation to 0** (and clears their keys):
  the renderer multiplies scale by stretch and turns the picture, either
  of which would bring black edges back. Leaves opacity, flips, crop,
  stabilize and effects alone. With a flip, `x`/`y` are measured on the
  picture as it is seen (mirrored), because that is what the user drags
  over. *(Builder's calls.)*
- **Off** - scale 1, offsets 0, stretch 1, rotation 0, their keys
  cleared, `background` back to following the sequence's: the clip
  as Concat first places it.
- **Fit + blur** `{ blur, zoom, shiftY }` - `scale = zoom` (default 1,
  i.e. fitted to width), `offset_x = 0`, `offset_y = shiftY` (share of
  frame height, default 0, e.g. -0.1 to lift the gameplay for a title),
  `background = Blur { amount: blur }` (default 0.6). Clears scale/offset
  keys.

Both apply to a list of clips as one `Command::Batch` of
`SetClipTransform`/`ClearClipKeys`/`UpdateClip` commands. Clips that are
not pictures (sound, titles, shapes) are skipped and reported, not
refused, so "apply to everything on the lane" just works.

### Pan keys

Once a value has any keys, the renderer ignores its plain value
(`concat/src/studio/doc_view.rs:541`), so a single key would move the
window for the whole clip. A pan is therefore a **move**, not a bare key:

`shorts.pan { clipId, moves: [{ time, x, y, zoom, glide? }] }`

- `time` is timeline seconds; it becomes content time by the clip's
  start/offset shift (speed does not change where keys land).
- Each move means "be at this window from `time` on". Before it, the
  window is whatever it was. It writes a key at `time - glide` holding
  the window the clip shows there, and a key at `time` with the new
  window, on `Scale`, `OffsetX`, `OffsetY`.
- `glide` is seconds, default **0.4** (a quick camera move); **0 means a
  cut**, written as two keys one tick apart because the model has no hold
  ease. *(Builder's call: both are offered so the owner can choose per
  move; glide is the default.)*
- Glide keys use an ease-in-out Bézier (`Ease::Bezier` with the
  app's own ease-in-out handles if one exists, else `(0.42,0,0.58,1)`).
  The API and model default is linear, so the ease is set explicitly.
- If the clip had no keys yet, a key at the clip's start holds its
  current window, so the clip starts where the layout put it.
- One batch, one undo. A move outside the clip is refused with the clip's
  span in the message.
- Note: `SetClipSpeed` keeps keys at their share of the clip, so changing
  a clip's speed after panning moves the pans along the timeline. This is
  existing behaviour and is left alone.

### Auto-follow (last milestone)

`shorts.follow { clipId, zoom?, smoothing? }` - in `concat-host`, decode
the clip's used range at ~4 frames/s with `Decoder` scaled small,
run `Segmenter` (person model if installed, else the compiled-in selfie
model) to get each frame's mask, take the mask's weighted centre (no
person found -> hold the last centre), smooth with a dead zone so the
camera holds still on small moves and glides on big ones, reduce to the
fewest keys within a tolerance, and write them as `shorts.pan`. Runs as a
job with progress like stabilize/cutout. Gameplay will mostly find no
person and stay centred - documented, not a bug.

### API (`concat-api`)

New `Request` variants (doc comment on every field, since schemas and MCP
descriptions are generated from them), each added to `contract.rs`'s
`reply_schema`:

- `shorts.layout { path, clipIds, layout: Crop{x,y,zoom} | FitBlur{blur,zoom,shiftY} | Off }`
  - replies a new `Reply::ShortsApplied { view, skipped: [clipId] }`.
- `shorts.pan { path, clipId, moves }` - replies `Reply::View`.
- `shorts.window { path, clipId, time }` - reads the layout a clip shows
  at a time (inverse mapping), for agents and the UI. Read-only. Replies a
  new `Reply::ShortsWindow { layout: "crop"|"fitBlur"|"off"|"custom",
  x, y, zoom, blur?, shiftY? }`.
- `shorts.follow` - last milestone; job-shaped like other long work.

Nothing about the layout is stored; it is read back from the clip's
values. A clip with a blurred background reads as **Fit + blur**; one
whose picture covers the frame with stretch 1 and rotation 0 reads as
**Crop**; scale 1 and offsets 0 with no blur reads as **Off**; anything
else (a hand-placed picture) reads as **Custom**, and the inspector then
shows the selector with nothing chosen and no window rectangle until a
layout is applied. *(Builder's call.)*

### MCP (`concat-mcp`)

Tools `shorts_layout`, `shorts_pan`, `shorts_window` (reading),
later `shorts_follow`, declared with `method(..)` so schemas come from
the API. A sample per tool in `samples()`. Descriptions short (schema
budget). If the budget test still fails, raise its limit by the measured
amount with a comment, as earlier entries in that test did - this is a
fork, and three small tools are worth it. *(Builder's call.)* `docs/MCP.md` gets a "Shorts" row and a three-call recipe:
`project_set_video` 1080x1920 -> `shorts_layout` -> `shorts_pan` ->
`preview_frame` to check.

### Editor UI (`concat` crate)

A **Shorts** section in the clip inspector, shown for picture clips:

```
Shorts ─────────────────────────────
Layout   [ Crop ][ Fit + blur ][ Off ]
┌──────────────────────────────┐
│ source frame at playhead     │
│        ┌─────┐               │  drag to move, corner to zoom
│        │ win │               │
│        └─────┘               │
└──────────────────────────────┘
[Centre]  [Add pan key here]  [Apply to all clips on lane]
Fit + blur:  Blur ▭▭▭▭  Zoom ▭▭▭▭  Shift ▭▭▭▭
```

- The picture is the clip's frame at the playhead (existing still/frame
  helpers), the rectangle drawn from `shorts.window`'s maths.
- Dragging moves the window live (an echo, like other inspector
  dragging) and commits one undo step on release. If the clip has pan
  keys, a drag at the playhead edits/creates the key there.
- The rectangle has the frame's aspect, so it is always valid.
- Strings are locale keys (English filled in; other languages fall back).
- The existing monitor and stage code is not changed in v1.

### Later (kept possible, not built)

- **Face cam**: a second picture clip from the same media with a static
  crop of the webcam box, placed in a top band; same window maths with a
  target box instead of the whole frame. Needs a "duplicate clip to a new
  lane above" step (one doc command, so ids are not a problem).
- Insets (minimap), transcription features, safe-zone guide on the
  monitor, a "YouTube Short" project preset.

## Testing

- `concat-host`: unit tests for the window maths - centre default, clamp
  at every edge, zoom bounds, existing crop, inverse round-trip, and
  agreement with `concat_render::plan::Geometry::of` (no black edges at
  the clamp limits).
- `concat-doc`/`concat-api` command-level tests: layout on several clips is
  one undo step; non-picture clips skipped and reported; a pan move
  leaves the window unchanged before `time - glide` and reaches the
  target at `time`; glide 0 cuts; the first move adds a start hold;
  out-of-range move refused; a stretched/rotated clip gets no black edges
  after Crop.
- Auto-follow: decoded file times map back to content time through the
  clip's speed (and speed curves) - tested on a sped-up clip.
- `concat-mcp`: samples + schema tests pass; budget test passes; e2e adds
  a Shorts layout and a `preview_frame` that is not letterboxed (top and
  bottom rows not black).
- UI: verified in the running app (the repo's `run-concat` skill) on a
  real 16:9 clip in a 1080x1920 project.
- CI parity: `cargo fmt --check`, clippy with `-D warnings` (both
  invocations), `cargo nextest run --workspace`, `scripts/locales.py
  --check`.

## Left to the builder

- Exact Slint component structure and where in the inspector the
  section sits.
- Smoothing/dead-zone constants and key reduction for auto-follow.
- Whether `shorts.layout` accepts "all picture clips on a lane" as a
  shorthand or the UI expands it into ids (either is fine).
