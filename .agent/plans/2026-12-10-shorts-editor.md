# Turn 16:9 gameplay into YouTube Shorts: vertical layouts, pans and auto-follow

This ExecPlan is a living document. The sections `Progress`, `Surprises & Discoveries`, `Decision Log`, and `Outcomes & Retrospective` must be kept up to date as work proceeds. It is maintained in accordance with `.agent/PLANS.md` at the repository root.


## Purpose / Big Picture

The owner of this fork records Warzone gameplay at 16:9 (landscape, for example 1920x1080) and wants to publish YouTube Shorts, which are 9:16 (portrait, 1080x1920). Concat can already make a 1080x1920 project and put a landscape clip in it. But the clip lands letterboxed: a thin strip across the middle with black above and below. Getting a proper vertical cut today means typing scale and position numbers by hand, clip by clip, and keyframing pans as numbers that mean nothing in terms of the original picture.

After this work there are three new options. Someone editing in the Concat window, or an AI agent driving Concat over MCP, can choose any of them for one clip or for every clip on a track at once:

- **Crop** makes the gameplay fill the whole vertical frame, showing a window of the original picture. The window is centred on the crosshair by default, can be moved and zoomed, and can be panned over time ("at 0:12 glide over to the minimap").
- **Fit + blur** shows the whole 16:9 picture across the middle over a blurred, enlarged copy of itself. The picture can be zoomed a little to trim the HUD (heads-up display: the on-screen health, ammo and minimap overlay) and shifted up to leave room for a title.
- **Off** puts the clip back the way Concat first places it.

Each choice is one undo step.

The last milestone adds **auto-follow**, which tracks a person through a clip with a model already in the app and writes pans automatically. It is useful for talking or real-life footage, and of little use for gameplay, which rarely shows a person.

To see it working at the end:
1. Open Concat and make a 1080x1920 project.
2. Drop in a 16:9 clip and select it.
3. Open the Video tab's new "Shorts" section and press Crop. The monitor fills with no black bars.
4. Drag the rectangle drawn over the small source picture to the right edge. The monitor pans right, still with no black edge.
5. Move the playhead and press "Add pan key here". Playback now glides between the two framings.

An agent does the same with the MCP tools `shorts_layout`, `shorts_pan` and `shorts_window`, and checks the result with `preview_frame`.


## Progress

- [x] (2026-12-10) Forked `jub0t/concat` to `neutrino225/Concat` and cloned it to `~/personal_projects/concat`, with `upstream` set to the original. Work happens on branch `feat/shorts-editor`.
- [x] (2026-12-10) Researched the document model, renderer geometry, API, MCP and editor wiring. Findings are recorded below.
- [x] (2026-12-10) Design agreed with the owner (approach "ordinary clip edits"; see the Decision Log). The design note is at `docs/superpowers/specs/2026-12-10-shorts-editor-design.md`, kept for history only; this plan does not depend on it.
- [x] (2026-12-10 22:20) Prerequisite: `cmake` 4.5.1 installed with Homebrew (one retry after a dropped download). FFmpeg is found with `FFMPEG_DIR=/opt/homebrew/opt/ffmpeg` because `pkg-config` was not installed. Built with the stable toolchain (1.100.1) while the pinned 1.95.0 downloaded.
- [x] (2026-12-10 22:30) Milestone 1: window maths in `concat-host`, with tests, including agreement with the renderer. Commit 5c72df5a.
- [x] (2026-12-10 22:30) Milestone 2: the Crop, Fit + blur and Off layouts as one edit; reading a layout back. Commit 5c72df5a.
- [x] (2026-12-10 22:30) Milestone 3: pan moves written as eased keyframes, plus `key_window` for editing the framing at one time. 25 tests pass. Commit 5c72df5a.
- [x] (2026-12-10 22:32) Milestone 4: API methods `shorts.layout`, `shorts.pan` and `shorts.window`; 47 `concat-api` tests pass. Commit 068b05c8.
- [x] (2026-12-10 22:33) Milestone 5: MCP tools `shorts_layout`, `shorts_pan` and `shorts_window`, an end-to-end test, and `docs/MCP.md`; the tool-list budget test still passes unchanged. Commit 8e882b26.
- [x] Milestone 6 (seen in the running app 2026-12-11, see Milestone 11's walkthrough): the Shorts section in the editor's clip inspector, verified in the running app. (2026-12-11) Written and type-checked with `cargo +stable check -p concat`; not yet seen in the running app. A demo is easy to make: a 9:16 project with a 1920x1080 clip, through `concat-cli api`.
- [x] (2026-12-11; built and tested in the gate run below) Code review done by an independent reviewer; its fixes were at first written but NOT yet compiled or tested, because building moved to the owner's PC. Next: run `cargo test -p concat-host --lib shorts`, `cargo test -p concat-api --lib` and `cargo test -p concat-mcp`, then `cargo check -p concat`, and fix whatever fails. The fixes:
  - pans are now a decoded track, rewritten whole on each edit, so holds follow edits and inserts; clips keyframed by hand are refused;
  - zoom is capped so offsets stay within the document's ±3;
  - the window drag is measured on the fixed picture (it jittered before);
  - pressing the layout already shown changes nothing (it wiped pans before);
  - Apply to lane skips the selected clip and clips that pan;
  - locked lanes are respected;
  - flipped clips are mirrored in the panel;
  - the Enhance jump index is fixed for the new section;
  - failed decodes are cached and the stale picture is cleared;
  - several selected clips are handled;
  - the API keeps the previous move's zoom and gives the skip reasons;
  - the MCP and docs wording on x and y is fixed.
- [x] (2026-12-10) Milestone 7: deferred without a prototype; see the Decision Log.
- [x] (2026-12-11 01:10) Review fixes built and tested on the pinned 1.95.0 toolchain: concat-host shorts 30/30, concat-api 49/49, concat-mcp 11/11 and e2e 4/4, `cargo check -p concat` clean. Commit 43dc5a2b.
- [x] (2026-12-11) Milestone 8: `duplicateTimeline` in concat-doc, with four tests (whole copy, span with keys, links re-tied, empty span refused). Commit b5976ddc.
- [x] (2026-12-11) Milestone 9: `export::Scope` and `export::scoped`; `export.run` and `export_start` take `timeline`, `from`, `to`. A real render of 1.5–3.5 s of a timeline not showing is 2 s of the right frames. Commit 7293d69a.
- [x] (2026-12-11) Milestone 10: `shorts.create` / `shorts_create`; the end-to-end test makes a Short of a landscape project and exports only it at 180x320. Commit 614a3463.
- [x] (2026-12-11) Milestone 11: In/Out marks (I, O, Alt+X, and Edit menu rows), tinted on the ruler; New Short in the Edit menu and the Shorts panel; the Export dialog's Timeline and Range rows. `cargo check -p concat` clean.
- [x] (2026-12-11) Gate on the Mac: `cargo fmt --check` is clean on every file this branch touches (the diffs left are in files `main` has unformatted); both clippy commands are clean except `clippy::result_large_err` in `concat-host/src/net.rs`, which `main` fails too; tests of concat-doc, concat-host, concat-api, concat-mcp and concat-export pass; `concat` passed 283 of 284 before the translations were added (the one failing was the locale test they fix), and its rerun was stopped before it finished; doc tests pass; `locales.py --check` passes.
- [x] (2026-12-11) Two gaps the gate found: `shorts.create` had no reply in the API contract (`contract.rs`), and the 26 shipped translations lacked the 25 Shorts, marks and export-range strings, which `i18n.rs`'s test requires. Both fixed; the translations reuse each locale's own words for timeline, clip and key.
- [x] (2026-12-11) Milestone 11 seen in the running app, on a 1920x1080 project with a 12 s clip (the dev build wrapped as "Concat Dev.app" so the screen tools could reach it):
  - I and O at about 2 s and 6 s tint the ruler between them; the Edit menu lists Mark In, Mark Out, Clear In and Out, and New Short from In to Out.
  - New Short makes a "Short 1" tab at 1080x1920, 3 s 27 frames long, the clip cropped to fill (scale 316%), with the notice "Made Short 1...".
  - Export > Timeline "Short 1 · 1080 × 1920" wrote a 1080x1920 file of 3.93 s that fills the frame with no bars.
  - On Timeline 1 the Range row offers "In to Out (0:02.0 – 0:06.0)"; the file is 1920x1080, 3.93 s, and its first frame matches the source at 2.1 s.
  - The Shorts tab's button makes "Short 2" with Crop on; in a Short with no marks it reads "New Short from selected clips".
- [x] (2026-12-11) Three things the walkthrough found, fixed and seen again: the size estimate and the "Mbps on average" used the whole timeline's length with a range chosen (now `ExportPane::seconds`; ~4 MB and 8.0 Mbps, ffprobe 8.03); the layout control's first choice read "off" (now `shorts.off`, each locale's `settings.off` word). `concat` tests 290/290 after them.
- [x] (2026-12-11) On real footage: 20 s of the owner's 2560x1440 60 fps Warzone gameplay. Select the clip, Edit > New Short from selected clips, Export > Short 1: a 1080x1920 60 fps file, 20.0 s, 1200 frames, sound kept, 12.2 Mbps (30 MB). The centred crop keeps the crosshair, gun, enemy and compass in frame; the minimap and kill feed at the edges are cut, as a centred 9:16 crop of 16:9 must be.
- [x] Milestone 12: an ambient background. (2026-12-11) `Background::Ambient` runs through the file, check, tidy, wire, flatten and `with_backdrops`; the Canvas background choice has Ambient (mode 4) sharing the blur's Softness slider. The export test adds an ambient case: each corner is under 0.8 of the blur's luma and keeps the picture's dominant channel, and the monitor agrees with the file. Saturation was lowered to +25 (see Surprises).
- [x] Milestone 13: the Fit layout, sizes from 0.5, three fills. (2026-12-11) `Layout::Fit { fill, size, shift_y }` and `Fill` replace `FitBlur`; the API takes `fit` and still takes `fitBlur`; `shorts.window` reports `fit` with `fill`, `amount` or `colour`, `size` and `shiftY`. The panel reads Off | Crop | Fit, then Fill (a select: Blur, Ambient, Colour), Softness or a colour field, Size (0.5 to 3) and Shift. The keys `shorts.fitBlur` and `shorts.blur` were removed; the slider reuses `clipInspector.softness`.
- [x] Milestone 14: hooks. (2026-12-11) `shorts::hook` and `HookStyle`; API `shorts.hook` (reply line in `contract.rs`), MCP `shorts_hook` with a sample in the tool test, docs. The panel's Hook section: a text field, Bold | Plate | Pop, Length (1 to 10 s) and Add hook, which selects the new title. Eleven new labels in all 26 locales; five reuse the locale's existing words (Fit, Fill, Size, Length, Bold).
- [x] Milestone 15: on the owner's footage. (2026-12-11) Through `concat-cli api`: `shorts.create` 0 to 20 s with `fit` (ambient, size 0.8, shiftY 0.1), then `shorts.hook` (Pop, "He had no idea I was there"), then `export.run` on the Short alone. The file is 1080x1920, 60 fps, 20.0 s, 1200 frames, rendered in 8 s. At 1 s the hook shows in two lines in the room above the picture; at 5 s it is gone; the picture is 80% of the width over a soft copy of itself. At softness 0.6 the ambient spread is wide enough to read as a near-even wash of the scene's colour; a lower softness keeps more shape. The panel itself was type-checked but not clicked through in the window.
- [x] Milestone 16: an edge line around the picture. (2026-12-11) `Picture::edge`, `Edge { color, width }` (0 to `EDGE_MOST` 0.05), the file field, the check, `ItemPatch::edge` and the API clip patch's `edge`. The export carries `ExportClip::edge`; `resolve` keeps a `Behind { backdrop, edge }` per clip in place of the backdrop alone, and `with_backdrops` draws `PlannedLayer::edge` between the background and the picture. The test `an_edge_lines_the_picture_in_the_export` passes: orange just outside the picture's top and bottom, the picture inside, black beyond.
- [x] Milestone 17: the Gameplay look. (2026-12-11) `Layout::Fit` and `Read::Fit` carry `edge`, and Crop and Off clear it; `DEFAULT_EDGE_COLOUR` #ff5a1f and `DEFAULT_EDGE_WIDTH` 0.003. API `fit` takes `edgeColour` and `edgeWidth` and `shorts.window` reports them. `HookStyle::Classic` (white Anton, black outline, shadow, the casing typed) in the core, the API and the panel. The panel's Fit section has an Edge line switch, a colour and a width. The darker fill is Ambient at 0.15, set by the template rather than a new fill.
- [x] Milestone 18: Short templates, with Warzone built in. (2026-12-11) `concat_host::shorts::templates`: TOML files with a layout, a hook style and length, and looks (effect packages with knob values). Four built-ins under `concat-host/short-templates/` (Warzone, Gameplay, Cinematic, Full frame), the user's in `<config>/short-templates/`, one of the same id taking a built-in's place. `apply` puts the layout, looks (a package already on the clip is not added twice) and a hook on a Short in one undo step; `from_clip` and `save` make a user's. API `shorts.create` takes `template` and `hookText`; `shorts.templates` and `shorts.saveTemplate`; MCP `shorts_templates` and `shorts_save_template`. The panel's Template select (remembered in preferences as `shortTemplate`, Warzone when unset) drives New Short, which also places the Hook field's words; a name field and Save as template save the selected clip's look. Shorts tests 45, API 52, MCP 16 pass.
- [x] Milestone 18a: colour looks. (2026-12-11) Four filter packages on a new Gaming shelf: Dynamic Vibrance (adaptive saturation that lifts dull colours most and holds skin, an even boost on top, a little local contrast), Gameplay Clarity (vibrance 60%, shadows lifted, midtone clarity, a light sharpen: the shooter filter recipe), HDR Pop (a local tone map with detail and colour) and Cinematic Gameplay (a restrained teal and warm split, a film curve, lifted blacks, a vignette). Each has probes pinned from the GPU's own output; effects tests 78 pass. The Warzone template adds Dynamic Vibrance at boost 50, saturation 25.
- [x] Milestone 18b: whole-video templates. (2026-12-11) The clip inspector's picture panel has a Template slot switch for a clip that shows a file (`SetMediaPlaceholder` on its file), which only the phone had. A template can be saved with `fitSlots`: filled, each slot is tail-trimmed with ripple to its file's end, longer or shorter, and with the lanes linked what follows (an end title, a CTA after it) moves with it. The Templates page has the switch, on by default, and a hint; API `template.save` takes `fitSlots`. The fill and the trims are one batch, which also lets a file shorter than its slot fill it (before, the fill was refused as a window past its source). Test `a_fitted_slot_takes_its_files_length_and_what_follows_moves`.
- [x] Milestone 19: the Warzone template on the owner's footage. (2026-12-11) Through `concat-cli api`: `shorts.templates` lists Warzone, Gameplay, Cinematic and Full frame; `shorts.create` 0 to 20 s of the fight with `template: "warzone"` and `hookText: "bad timing..."`, then `export.run` on the Short alone. The file is 1080x1920, 60 fps, 20.0 s, 1200 frames. At 1 s the hook reads "bad timing..." as typed, in the room above the band; the band is the gameplay at 1.8 with an orange line along its top and bottom over a dark glow of the scene; the colour is visibly richer than the earlier hand-made version. At 8 s the hook is gone. Tests of concat-doc, concat-host, concat-api, concat-mcp, concat-export, concat-effects and concat-render pass with none failing.
- [x] (2026-12-11) Gate after milestones 16 to 19: both clippy commands clean (three lints in this work fixed: two `sort_by_key`, one negated float comparison); every file this work touched is formatted (the diffs left are `main`'s); tests of concat-doc, concat-host, concat-api, concat-mcp, concat-export, concat-effects, concat-render and concat (284) pass; `locales.py --check` passes.
- [x] (2026-12-11) Review fixes, from a read-only review of milestones 1 to 19. New Short is one step everywhere: `shorts::make` works the copy, its look (template or layout) and its hook out in turn on scratch copies (`commands::made`) and returns one batch, so one undo takes the whole Short, a refused layout or hook leaves no Short behind (an agent's retry no longer makes "Short 2"), the hook is measured against the picture as the layout sizes it (before, Warzone's hook was placed against the unzoomed picture and a two-line one ran into the band), and `hookText` goes on with any layout, `off` included. `templates::apply` takes the document for the same reason. The edge line is a ring - the box with the picture's box cut out by an inverted rectangle mask - so it does not show through a faded, blended or see-through picture, and a wipe crosses it in step with the picture (`backdrop_transitions`) instead of being dropped. The panel's hook look and length now drive New Short and follow the template picked until set by hand; the hook's words empty once used; New Short is off on a timeline that is already vertical, so a second press does not copy the Short. Fitted slots move every clip after them on every lane: the ripples run on a scratch copy and the clips they left behind (unlinked lanes, a slot off the first lane) are moved after them in the same batch.
- [x] (2026-12-11) Cheaper local tests: `cargo t`/`cargo lint` (and `t-app`/`lint-app`) aliases that leave the window crate out; `debug = "line-tables-only"` for dev and test; randomised tests a tenth of their cases unless `CI` or `CONCAT_FULL_TESTS` is set (`PROPTEST_CASES` wins); the GPU suites that draw every package or check a blur against a CPU Gaussian only with `CONCAT_HEAVY_GPU`, `CONCAT_REQUIRE_GPU` or `CI`. concat-doc, concat-effects and concat-render's tests went from 101 s to 17 s here.
- [ ] Final: the app walkthrough of the new panel controls (Edge line, Classic, Template, Save as template, Template slot, the Templates page's switch) on the final build. They type-check and their edits are tested, but have not been clicked in the window.


## Surprises & Discoveries

- Observation: The render crate's slow tests were not the ones that walk every effect package (under a second together) but three blur tests checking the GPU against a directly summed Gaussian on the unoptimised CPU: 45 s, 43 s and 17 s.
  Evidence: `RUSTC_BOOTSTRAP=1 <test binary> -Z unstable-options --report-time`, sorted.
- Observation: A tail trim without ripple stops at the next clip, so fitting a slot needs the ripple; and a ripple moves other lanes only when linkage is on and the slot is on the first lane (`place.rs`). The unlinked case failed the fitted-slot test until the follow-up moves were added.
  Evidence: the test with the moves switched off: "Longer false: both moved with it", the overlay left at 4 s.

- Observation: Before this work, every export rendered the whole timeline showing, from 0 to its end; nothing chose another timeline or a stretch.
  Evidence: `concat_host::export::request_for` read `view.showing`; `ExportSpec` had no timeline or range; the dialog's Resolution row is "a fact, not a choice". `flatten::clips_of` and `ExportRequest::effect_time_offset` existed for consolidation only.
- Observation: A split copies a clip's link as it is, so after cutting a span the sound's tail stays tied to the picture's head, which the span then removes, and `removeClips` unties it. Links must be re-tied to the kept pieces before the removal.
  Evidence: the test `a_copy_keeps_its_links_among_the_copies` failed until `retie` ran before `remove_clips`.
- Observation: Every shipped translation must carry every key the source asks for, or `concat`'s test `every_shipped_locale_parses_names_itself_and_keys_off_the_inventory` fails; `locales.py --check` still exits 0 then, so it is not enough on its own. Every API method also needs a reply line in `contract.rs`.
  Evidence: the gate on 2026-12-11 failed on 25 missing keys in all 26 locales (including Milestone 6's Shorts panel strings) and on "no reply stated for `shorts.create`".

- Observation: The renderer fits a picture *inside* the frame (contain), never covering it, and only then applies the clip's scale. That is why a 16:9 clip in a 9:16 project is letterboxed.
  Evidence: `src/crates/concat-render/src/plan.rs`, `Geometry::of` (around line 632). The same rule is mirrored for the window in `src/crates/concat/src/studio/stage.rs` around line 80, and in `FrameClip` in `src/crates/concat-doc/src/commands/look.rs` around lines 400-420, which computes `fit = (fw / w).min(fh / h)`.
- Observation: A clip's crop cannot be keyframed, but its scale and its two offsets can. So pans must move and scale the picture, not change the crop.
  Evidence: in `Picture` (`src/crates/concat-doc/src/model/item.rs` around line 311), `crop` is `Option<Crop>`, while `scale`, `offset_x` and `offset_y` are `Animated<f64>`.
- Observation: Once a number has any keyframe, its plain value is ignored for the whole clip. A single pan key would therefore move the framing everywhere, not just from that moment on.
  Evidence: `src/crates/concat/src/doc_view.rs` lines 541-542 return the keys' value and fall back to the plain value only when there are no keys.
- Observation: The default easing everywhere is linear, not smooth.
  Evidence: `Ease::default()` is `Ease::LINEAR` (`src/crates/concat-doc/src/model/animated.rs` around line 104). The API's key ease also defaults to linear (`src/crates/concat-api/src/wire.rs` around lines 302 and 1974).
- Observation: A clip's speed does not change where its keyframes sit on the timeline. Content time is timeline time shifted by the clip's start and offset. Speed only maps content time to the source file's time.
  Evidence: `src/crates/concat-doc/src/model/item.rs` lines 36-37 and around line 253 (`MediaCut.time`). Also note that `SetClipSpeed` keeps keys at their share of the clip (`src/crates/concat-doc/src/commands/mod.rs` around line 787), so changing a clip's speed after panning moves the pans with it. That is existing behaviour and is left alone.
- Observation: A blurred fill behind a picture already exists per clip. "Fit + blur" needs no new rendering.
  Evidence: `Background::Blur { amount }` in `src/crates/concat-doc/src/model/sequence.rs` around line 113 is documented as "the item's own frame, enlarged to cover and blurred". A clip holds one in `Picture.background`.
- Observation: `Command::Batch` applies many commands as one undo step, but its commands are built before it runs, so none of them can name an id that an earlier command in the same batch creates.
  Evidence: `src/crates/concat-doc/src/commands/mod.rs` around lines 367 and 1209, and `Applied` around line 1037. The layouts here create nothing, so `Batch` is enough.
- Observation: The MCP tool list is close to its size limit.
  Evidence: the test `the_tool_list_fits_an_agents_context` in `src/crates/concat-mcp/src/schema.rs` (around line 460) allows 190 KB in total and 72 KB per tool.
- Observation: The owner's Mac has FFmpeg 9 and Rust, but not `cmake`, which the whisper.cpp build needs.
  Evidence: `which cmake` printed nothing on 2026-12-10.
- Observation: The network on the owner's Mac ran at about 30 KB/s while this was built. `brew install cmake` broke off mid-download once and had to be resumed, and the pinned toolchain (1.95.0) was not installed, only `cargo-clippy`. The work was compiled and tested with the installed stable toolchain (1.100.1) while 1.95.0 downloaded in the background.
  Evidence: `~/.rustup/toolchains/1.95.0-aarch64-apple-darwin/bin` held only `cargo-clippy` and `clippy-driver`; curl to GitHub measured 28 KB/s; brew failed with `curl: (92) HTTP/2 stream 1 was not closed cleanly`.
- Observation: The renderer rounds the fitted picture to whole pixels before scaling, so the scale that covers the frame is not the ideal ratio. A 1920x1080 picture in a 1080x1920 frame is fitted to 1080x608 (not 607.5), so the cover scale is (1920 + 2 * 0.05) / 608, not 3.1605.
  Evidence: `Geometry::of` in `src/crates/concat-render/src/plan.rs` rounds `fitted`; the test `agrees_with_renderer` in `src/crates/concat-host/src/shorts/tests.rs` checks the window maths against it.
- Observation: In the ambient background, +35 saturation put back as much light as -1 EV took away in a saturated corner: a red corner came out [237, 0, 0] against the blur's [214, 26, 25]. Exposure alone did darken it. Measured as luma (Rec. 709) rather than a channel sum, with saturation +25, the ambient corner is clearly darker and still the picture's own colour.
  Evidence: the ambient case of `a_background_fills_the_bars_in_the_export_and_the_monitor` in `src/crates/concat-host/tests/export.rs`.
- Observation: The test `logs::tests::a_run_opens_with_what_a_report_is_asked_first_and_ends_in_order` in `concat-host` failed once in a full run (a panic written from another thread was missing from the log file) and passed alone. It shares the process-wide logger with other tests; this work does not touch it.
  Evidence: `src/crates/concat-host/src/logs.rs` around line 241.
- Observation: A filter's knob may not be called `intensity`: every filter takes one by that name, the mix. The catalogue refuses the package and every effects test fails with it.
  Evidence: `concat.dynamic-vibrance` first had `intensity`; it is `boost` now.
- Observation: `concat-cli check` refuses a package under `concat.` (the app's own author), so a built-in's probes are read off a copy renamed `me.*`; the shader is the same, so the numbers are.
  Evidence: the probes in `concat-effects/packages/concat.{dynamic-vibrance,gameplay-clarity,hdr-pop,cinematic-game}/fixtures.toml`.
- Observation: A new picture package needs a bundled card, or `every_built_in_picture_package_ships_a_card` fails. `scripts/bundle-cards.sh` replaces every card from this machine's app data, so the four new cards were drawn with the ignored test `draw_every_card` into a scratch folder and only those four copied.
  Evidence: `src/crates/concat/cards/concat.{dynamic-vibrance,gameplay-clarity,hdr-pop,cinematic-game}.jpg`.
- Observation: Filling a slot with a file shorter than the slot's clip was refused (`WindowPastSource`), because the document is checked after the fill.
  Evidence: `a_fitted_slot_takes_its_files_length_and_what_follows_moves` before the fill and trims were one batch.
- Observation: `put_key` replaces any key within `HAIR` (1 ms) of the new one, inclusive. Two keys exactly 1 ms apart are therefore one key, so a "cut" cannot be written as keys 1 ms apart.
  Evidence: `put_key` in `src/crates/concat-doc/src/commands/look.rs`. A cut is written 2 ms apart (`CUT` in `concat_host::shorts`).


## Decision Log

- Decision: Short templates are TOML files of their own, not project template bundles.
  Rationale: A Short template is a look put on footage that is already cut (a layout, a hook's style, colour looks), and applies to any Short; a project template is a whole edit with slots. The text presets already set the pattern (built-ins embedded, the user's in the config folder), and TOML is what a person can edit by hand.
  Date/Author: 2026-12-11, Claude.
- Decision: The "RTX Dynamic Vibrance" look is written from what the filter does, not from published numbers.
  Rationale: NVIDIA publishes no parameters for it. Warzone filter guides agree on vibrance near 60%, a light sharpen (20 to 36%), some clarity and lifted shadows, which Gameplay Clarity follows; Dynamic Vibrance follows the behaviour (adaptive saturation that spares skin and already-strong colour).
  Date/Author: 2026-12-11, Claude.
- Decision: Fitting slots to their files is a flag saved with a template, on by default on the desktop.
  Rationale: A template cut to music needs its slot lengths kept; a gameplay template with an end title needs the slot to take the match's length. The flag keeps the first as it was for bundles saved before.
  Date/Author: 2026-12-11, Claude.

- Decision: Build the layouts by composing existing edit commands (scale, offsets, keyframes, background), not by adding a new keyframable "source window" property to the document and the renderers.
  Rationale: This delivers the workflow fastest, needs no change to the project file format or to the CPU and GPU renderers, works on existing projects, and keeps the fork easy to update from upstream. The cost is that a layout is not stored: to change one, you re-apply it. The owner left the choice to us ("pick whichever is best").
  Date/Author: 2026-12-10, Claude with the owner.
- Decision: v1 covers Crop (first priority), Fit + blur, Off, pans, the API, MCP and the editor UI. Auto-follow comes last and may slip. Face cam layouts, transcription features (highlights, silence removal, word-by-word captions) and floating insets such as a cropped minimap are out of scope.
  Rationale: The owner said Crop comes first, that both looks are wanted, that they do not record a face cam yet, and that transcription is for later. They want to use the features themselves as well as through an agent.
  Date/Author: 2026-12-10, owner.
- Decision: Describe the framing as a *window* in source terms: centre `x` and `y` as shares (0 to 1) of the picture, and `zoom`. Never ask users or agents for raw offsets.
  Rationale: People think "show the top-right corner", not "offset_x = -0.41".
  Date/Author: 2026-12-10, Claude.
- Decision: Crop and Fit + blur reset stretch to 1 and rotation to 0 and clear their keys. Flips, opacity, crop, stabilize and effects are left alone. With a flip, `x` and `y` are measured on the picture as it is seen (mirrored).
  Rationale: The renderer multiplies scale by stretch and rotates the picture, and either could bring black edges back. Flipped pictures are dragged by what the user sees.
  Date/Author: 2026-12-10, Claude.
- Decision: A pan is a *move*: "be at this window from time T". It writes a key holding the previous framing at T minus the glide, and a key with the new framing at T. The default glide is 0.4 seconds with an ease-in-out curve. A glide of 0 is a cut, written as two keys 1 ms apart, because the model has no "hold" easing. The first pan on a clip also keys the clip's start with its current framing.
  Rationale: A bare key would move the framing for the whole clip (see Surprises). Both glide and cut are offered so the owner can choose per move.
  Date/Author: 2026-12-10, Claude.
- Decision: Nothing records which layout a clip has. It is read back from the clip's values:
  - a blurred background reads as Fit + blur;
  - a picture covering the frame with stretch 1 and rotation 0 reads as Crop;
  - scale 1 with offsets 0 and no background reads as Off;
  - anything else reads as Custom.
  Rationale: This follows from the first decision.
  Date/Author: 2026-12-10, Claude.
- Decision: The shared logic lives in a new module, `concat_host::shorts`.
  Rationale: `concat-host` sits below both `concat-api` (agents) and `concat` (the window), so both call the same code. It can also reach `concat-render`, for a test that checks the maths against the renderer, and `concat-vision`, for auto-follow.
  Date/Author: 2026-12-10, Claude.
- Decision: If the new MCP tools push the tool-list size test over its limit, raise the limit by the measured overage, rounded up to the next KB, with a comment naming the Shorts tools.
  Rationale: This is a fork, earlier entries in that test did the same, and three small tools are worth it.
  Date/Author: 2026-12-10, Claude.
- Decision: Plans follow `.agent/PLANS.md` (ExecPlans), replacing the earlier checklist plan format.
  Rationale: The owner asked for this format, tailored to the product.
  Date/Author: 2026-12-10, owner.
- Decision: A cut (glide 0) is written as two keys 2 ms apart, not 1 ms.
  Rationale: Keys within `HAIR` (1 ms) of each other merge (see Surprises).
  Date/Author: 2026-12-10, Claude.
- Decision: `pan` refuses a clip that has no keys yet and does not read as Crop: "Pan moves need the clip in the Crop layout: apply Crop first." It does not apply Crop on the caller's behalf.
  Rationale: Silently re-laying-out a Fit + blur or hand-placed clip would surprise the caller. The fix is one call away.
  Date/Author: 2026-12-10, Claude.
- Decision: `shorts.window`'s `time` is optional and defaults to the clip's first frame. `shorts.pan`'s `zoom` is optional and defaults to the zoom the clip shows at that move's time.
  Rationale: The common questions are "what does this clip show" and "pan sideways, keep the zoom".
  Date/Author: 2026-12-10, Claude.
- Decision: The API tests live in `concat-api/src/lib.rs`'s own test module, next to the other request tests. The MCP end-to-end test decodes `preview_frame`'s PNG to check that the letterbox bars are gone, so `png` became a dev-dependency of `concat-mcp`. `summary::view` passes a reply's `skipped` list through, so an agent sees why a clip was left out.
  Rationale: The tests check what the user sees (no black bars), not only the numbers. The skipped list is the only way an agent learns a clip was not a picture.
  Date/Author: 2026-12-10, Claude.
- Decision: In the editor, dragging the window on a clip that already pans changes the keys at the playhead (`shorts::key_window`) instead of adding a move with a glide of `HAIR` as first planned. No `shorts_release` callback: `Studio::apply_knob` already folds edits of one knob that come within a moment of each other into one undo step.
  Rationale: A move with a tiny glide would write a hold key 1 ms before the playhead on every drag event. Editing the key in place is what a person dragging expects.
  Date/Author: 2026-12-10, Claude.
- Decision: In the Export dialog, picking a timeline shows it (selectTimeline, view state, no undo step) rather than the sheet sizing a timeline that is not showing.
  Rationale: The sheet's size, rate, bitrate and preview all read the timeline showing; switching it keeps every one of them right without threading a timeline through each.
  Date/Author: 2026-12-11, Claude.
- Decision: `shorts.create` is two undo steps, the copy and then the layout.
  Rationale: A batch cannot name ids minted inside it, and the layout names the copy's clips.
  Date/Author: 2026-12-11, Claude.
- Decision: In and Out are view state kept per timeline in the editor, not in the document.
  Rationale: Like the playhead, they are where the person is working, not part of the edit; nothing else in the project file would read them.
  Date/Author: 2026-12-11, Claude.
- Decision: The Fit layout's Fill is a select rather than three swatches, and a colour fill uses the inspector's ColourField rather than a fixed row of swatches.
  Rationale: The select and the colour field are the controls the Canvas background panel already uses for the same choice, so the two panels read alike, and a colour field allows any colour.
  Date/Author: 2026-12-11, Claude.
- Decision: A hook is placed by the first picture's numbers when the hook is added, and does not follow later layout changes.
  Rationale: The hook is an ordinary title clip, so the owner can move or restyle it like any other; tying it to the picture would make it a new kind of clip.
  Date/Author: 2026-12-11, Claude.
- Decision: Export a Short both ways: as a timeline of its own made from a range, and as a marked range of any timeline. Both are built on one new document edit, `duplicateTimeline` with an optional span, and range export runs it on a scratch copy of the document.
  Rationale: The owner chose "Both". Cutting with the document's own split keeps keys, speed, fades and transitions right; trimming flattened export clips would have to redo each of those by hand. Nested timelines exist in the model, but nothing can make one and the exporter skips them.
  Date/Author: 2026-12-11, owner and Claude.
- Decision: Defer Milestone 7 (auto-follow a person) without building the prototype.
  Rationale: Auto-follow tracks a *person* with the segmentation model. The owner's footage is first-person Warzone gameplay with no face cam, where the player is never on screen, so person segmentation has nothing to follow; the plan already expected gameplay to "find little or nothing". The prototype's pass test also needs a talking-head clip the owner does not record. Revisit when a face cam is recorded, or with a different signal for gameplay (for example motion or the action's saliency), as a plan of its own.
  Date/Author: 2026-12-10, Claude.
- Decision: The Shorts section decodes the source picture only while the section is open and the editor is not playing. The picture is cached and decoded again only when the source time moves by 1/100 s or the file changes.
  Rationale: `publish_lanes` runs on every playhead move, and decoding a frame on each one would slow scrubbing for everyone, including people who never open the section.
  Date/Author: 2026-12-10, Claude.


## Outcomes & Retrospective

(2026-12-11, after Milestone 11) A Short can now be exported alone, two ways: as a 9:16 timeline of its own made from a stretch of the edit (`shorts.create`, or New Short in the editor), and as an In-to-Out range of any timeline (`export_start` with `timeline`, `from`, `to`, or the Export dialog's Timeline and Range rows). Everything is tested except the look of the editor controls. Still open: that walkthrough on the PC, and `net.rs`'s clippy lint, which belongs to `main`.

(2026-12-11, interim) Milestones 1-5 are done and tested: the Shorts maths, layouts and pans in `concat-host`, the three API requests and the three MCP tools, with an end-to-end test showing the letterbox bars gone from a cropped preview. Milestone 6 is written and type-checks. Milestone 7 is deferred (see the Decision Log). The review fixes listed under Progress are untested; building and the final gate move to the owner's PC.

Known gaps still open:
- the Shorts panel decodes its still on the UI thread, now cached per 1/10 s;
- the `quick` profile failed on this Mac with `can't find crate for slint_macros` while compiling `slint` itself, before any of this work, while the dev profile got past it;
- the CI gate (fmt, clippy, workspace tests, `locales.py --check`) has not been run.


## Context and Orientation

Concat is a desktop video editor written in Rust. The git repository root is `~/personal_projects/concat`, but the Cargo workspace (the set of Rust crates built together) is in `src/`, and every `cargo` command in this plan runs from `src/`. A build needs:
- FFmpeg 7 or newer with development files (installed on the owner's Mac as FFmpeg 9 via Homebrew);
- `cmake` and a C++ compiler, because the whisper.cpp speech library is compiled in. `cmake` is missing, so install it with `brew install cmake`;
- the Rust toolchain pinned in `src/rust-toolchain.toml` (1.95.0), which `rustup` fetches automatically.

The crates this plan touches, and how they relate (each depends on the ones after it):

- `src/crates/concat` is the editor window. Its screens are written in Slint, a UI language whose `.slint` files live under `src/crates/concat/ui/`. Its Rust side is under `src/crates/concat/src/`, where the `Studio` type holds the open project and turns button presses into edits.
- `src/crates/concat-mcp` is the MCP server. MCP (Model Context Protocol) is how AI agents such as Claude call tools. Started as `concat --mcp`, it turns each tool call into one request to `concat-api`.
- `src/crates/concat-api` is Concat's JSON API: a `Request` enum of methods named like `area.verb` (`src/crates/concat-api/src/message.rs`), answered by `Api::run` in `src/crates/concat-api/src/lib.rs`. A command-line tool sends it requests: `cargo run -p concat-cli -- api '<json>'`.
- `src/crates/concat-host` holds sessions (an open project with its undo history), media helpers, previews and background jobs. The new module `concat_host::shorts` goes here.
- `src/crates/concat-doc` is the project document. A project is a `Model` with media (`Media`, which records each file's pixel `size` when probed), sequences (timelines, each with a `frame` size such as 1080x1920), lanes and items. Every change is a `Command` that is checked before it is kept, and every applied command is one undo step.
- `src/crates/concat-render` draws frames. `concat-vision` runs ONNX models (ONNX is a portable neural-network file format), including person segmentation.

Terms used in this plan, all from `concat-doc`:

- **Lane:** a track on the timeline.
- **Item, or clip:** one thing placed on a lane. Its fields (`src/crates/concat-doc/src/model/item.rs` around line 29) are:
  - `lane`;
  - `start` (where it begins on the lane);
  - `len` (its length);
  - `offset` (where in its own content it begins);
  - `content` (what it shows: `Content::Media(MediaCut)` for a cut of a file; also titles, shapes, nested sequences and so on);
  - `picture` (how its picture is placed).
- **Tick:** the model's unit of time. There are 705,600,000 per second (`TICKS_PER_SECOND` in `src/crates/concat-doc/src/time.rs`). Use `Tick::from_display_seconds` and `display_seconds` to convert.
- **Content time:** a clip's own clock. Timeline time `t` inside a clip is content time `offset + (t - start)`. Keyframes are stored in content time.
- **Keyframe, or key:** a value at a moment, which the number moves towards from the previous key along an easing curve (`Ease::Bezier { x1, y1, x2, y2 }`, as CSS timing functions work). An animated number is `Animated<f64> { value, keys }`.
- **`HAIR`:** 1 ms (`concat_doc::commands::HAIR`). A new key within `HAIR` of an existing one replaces it.

How a picture is placed: the `Picture` struct (`src/crates/concat-doc/src/model/item.rs` around line 311) holds `offset_x`, `offset_y`, `scale`, `rotation`, `stretch_x`, `stretch_y` and `opacity` (all animated), plus `flip_h`, `flip_v`, `crop: Option<Crop>` and `background: Option<Background>`. The renderer uses them in this order (`Geometry::of` in `src/crates/concat-render/src/plan.rs`):
1. Cut the crop off the source. `Crop { left, top, right, bottom }` are shares of the source's width and height; at least 0.1 of each side must remain.
2. Fit what remains inside the frame, whole, centred. The fitted size is the cropped size times `min(frameW / croppedW, frameH / croppedH)`.
3. Multiply that size by `scale` (and by `stretch_x` or `stretch_y` on each axis) about its centre.
4. Place the centre at `(frameW/2 + offset_x*frameW, frameH/2 + offset_y*frameH)`, so offsets are shares of the frame, positive right and down.

The model clamps offsets to ±3, scale to 0.05-8 and stretch to 0.1-10 (`SetClipTransform` in `src/crates/concat-doc/src/commands/mod.rs` around line 806).

The edit commands this plan composes, all in `src/crates/concat-doc/src/commands/mod.rs`:
- `SetClipTransform { item, offset_x, offset_y, rotation, scale, stretch_x, stretch_y }` (each part an `Option<f64>`; `None` leaves it alone).
- `SetClipKey { item, property: KeyProperty, at: Tick, value, ease }`, with `at` in content time.
- `ClearClipKeys { item, property }`.
- `UpdateClip { item, patch: ItemPatch }`, where `ItemPatch.background: Option<Option<Background>>`. `Some(None)` means "follow the sequence's background".
- `Command::Batch { commands }`.
- `KeyProperty` names the numbers: `Scale`, `OffsetX`, `OffsetY`, `Rotation`, `StretchX`, `StretchY`, `Opacity`, `Volume`.

An existing command, `FrameClip` (`src/crates/concat-doc/src/commands/look.rs` around lines 375-435), already does "fit" and "fill" for one clip and shows how to find a clip's media size, crop and frame. Read it before Milestone 1.

How the API applies an edit: `Api::apply_doc(path, command)` in `src/crates/concat-api/src/lib.rs` (around line 816) applies one document command to the open session as one undo step and returns an `EditorView`, a snapshot of the project for the caller. Wire-level ids are strings, parsed with the `id()` and `item()` helpers in `src/crates/concat-api/src/wire.rs` (around lines 2220 and 2286).

How the window applies an edit: `Studio::apply(Command)` in `src/crates/concat/src/studio/edit.rs` (around line 434) applies one command. `Studio::apply_knob(key, command)` in `src/crates/concat/src/studio/backdrop.rs` (around line 289) folds a stream of edits from one dragged control into one undo step. `Studio::frame_selected` in the same file is a small example of a button that edits the selected clip, and the `Backdrop` Slint global, wired in `src/crates/concat/src/lib.rs` around line 1481 with the `on_lanes!` macro, is the pattern for a panel's callbacks. The clip inspector's Video tab lists its sections in `src/crates/concat/ui/workspace/config-pane.slint` (around line 417: `["Basic", "Enhance", "Adjust", "Animate"]`) and shows one per `if root.showing == "...":` branch (around line 892).

House rules that apply to every file touched:
- Start new files with the SPDX header lines `// SPDX-License-Identifier: AGPL-3.0-or-later` and `// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors`.
- Give every public item a plain-English doc comment, because `missing_docs` is on and warnings fail the build.
- Log only through `log::` macros; stdout carries the MCP protocol.
- Make window text a locale key in `src/crates/concat/locales/en.json`, then run `python3 scripts/locales.py`.
- Format with rustfmt at width 100.
- Add no new dependencies.
- Commit with `git commit -s`, ending the message with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.


## Plan of Work

The work goes from the inside out, so that each milestone can be used and tested before the next one exists.

**Milestone 1: the window maths.** Create `src/crates/concat-host/src/shorts.rs` and add `pub mod shorts;` to `src/crates/concat-host/src/lib.rs` in alphabetical order. The module defines a *window*: the part of the source picture the vertical frame shows. Its `x` and `y` give its centre as shares of the (cropped) source, and `zoom` is its size, where 1 is the largest window of the frame's shape that fits inside the source and 2 is half that each way. For a 1920x1080 source in a 1080x1920 frame, zoom 1 is the full height and 31.6% of the width. The module also defines a `Fit`, which holds the cropped source size and the frame size in pixels, and computes the picture's placement from a window without using the crop, so the result can be keyframed. The formulas, with `cw x ch` the cropped source and `Fw x Fh` the frame:

    fit      = min(Fw/cw, Fh/ch)                 // the renderer's contain-fit
    cover    = max(Fw/(cw*fit), Fh/(ch*fit))     // the scale at which the picture just covers the frame
    max_zoom = max(8.0 / cover, 1.0)             // scale may not exceed 8
    zoom     = clamp(zoom, 1, max_zoom)
    scale    = cover * zoom
    shown_w  = cw*fit*scale ;  shown_h = ch*fit*scale
    offset_x = (0.5 - x) * shown_w / Fw
    offset_y = (0.5 - y) * shown_h / Fh
    then clamp |offset_x| <= (shown_w - Fw) / (2*Fw) and |offset_y| <= (shown_h - Fh) / (2*Fh)

The last clamp is what keeps black edges out. Because the window is measured in the cropped picture, any crop the clip already has is respected and kept. The inverse, `window_of`, turns a clip's scale and offsets back into a window, or returns nothing if the picture does not cover the frame. `fit_of` reads a clip's media size, crop and its sequence's frame from the `Model`, the way `FrameClip` does. When the clip has no picture, or its media has no probed size, it returns a `Skip` reason instead of an error, so callers can carry on with other clips.

**Milestone 2: layouts.** In the same module, add `Layout` (Crop with a window, FitBlur with blur, zoom and shift_y, or Off) and a function `layout` that takes the model, a list of clip ids and a layout, and returns one `Command::Batch` plus the list of clips it skipped and why. For every clip that can take it, the batch does the following:
1. Clear the keys on Scale, OffsetX, OffsetY, Rotation, StretchX and StretchY.
2. Set the transform:
   - **Crop:** the window's scale and offsets, rotation 0, stretch 1.
   - **FitBlur:** scale `zoom` clamped to 1-8, offset_x 0, offset_y `shift_y` clamped to ±0.5, rotation 0, stretch 1.
   - **Off:** scale 1, offsets 0, rotation 0, stretch 1.
3. Set the background with `UpdateClip`: none (follow the sequence) for Crop and Off, and `Background::Blur { amount: blur clamped to 0-1 }` for FitBlur.

The defaults are blur 0.6, zoom 1 and shift_y 0. Also add `read`, which reports which layout a clip shows at a content time, using the same keyed-value lookup the renderer uses (so a panned clip reads correctly mid-pan). The classification rules are in the Decision Log; a hand-placed picture reads as Custom.

**Milestone 3: pans.** Add `Move` (a timeline time, a window and a glide duration), the constants `DEFAULT_GLIDE` (400 ms) and `PAN_EASE` (`Ease::Bezier { x1: 0.42, y1: 0.0, x2: 0.58, y2: 1.0 }`, the standard ease-in-out), and `pan`, which turns a list of moves on one clip into one `Command::Batch` of `SetClipKey` commands on Scale, OffsetX and OffsetY. Because the tests below do not pin the algorithm down, here it is exactly:

    sort the moves by time
    if the clip has no keys yet on Scale, OffsetX or OffsetY:
        key the clip's first content tick (item.offset) with its current window, linear ease
    for each move, in order:
        refuse unless item.start <= move.time <= item.start + item.len, with the message
            "That time is outside the clip, which runs from {start:.2}s to {end:.2}s."
        t     = item.offset + (move.time - item.start)          // content time
        glide = HAIR if move.glide is zero, else move.glide
        from  = the later of (t - glide) and the previous move's t (or item.offset for the first)
        if from < t: key `from` with the window the clip shows at `from`, linear ease
        key `t` with the move's window, PAN_EASE

The "window the clip shows at `from`" is computed from the keys written so far in this same call, not from the model, because the earlier keys are not applied yet. Keep a running list of the keys you will write and evaluate it, or apply the moves one at a time to a scratch copy of the model. Either is fine; record which you chose in the Decision Log.

**Milestone 4: the API.** In `src/crates/concat-api/src/message.rs`, add three `Request` variants, each with a doc comment on every field (the API's JSON schema and the MCP tool descriptions are generated from them):

- `shorts.layout` takes `path`, `clipIds` and `layout`. The `layout` is tagged by `kind`, with optional values that default as above: `{"kind":"crop","x":0.5,"y":0.5,"zoom":1}`, `{"kind":"fitBlur","blur":0.6,"zoom":1,"shiftY":0}`, or `{"kind":"off"}`. It replies with a new `Reply::ShortsApplied`, holding the `EditorView` and `skipped: [{clipId, reason}]`. If every clip was skipped, it fails with "None of those clips is a picture that can take a vertical layout."
- `shorts.pan` takes `path`, `clipId` and `moves: [{time, x, y, zoom?, glide?}]`. Times and glides are in seconds, and times are timeline time. A missing zoom keeps the zoom the clip shows at that time, and a missing glide is 0.4. It replies `Reply::View`.
- `shorts.window` takes `path`, `clipId` and `time`. It is read-only and replies with a new `Reply::ShortsWindow { layout: "crop"|"fitBlur"|"off"|"custom", x?, y?, zoom?, maxZoom?, blur?, shiftY? }`.

Add each method name to `reply_schema` in `src/crates/concat-api/src/contract.rs`; a test there fails for any method without one. Add the arms to `Api::run` in `src/crates/concat-api/src/lib.rs`, applying through `apply_doc`.

**Milestone 5: MCP.** In `src/crates/concat-mcp/src/tools.rs`, add `shorts_layout` and `shorts_pan` with the `method(..)` builder, and `shorts_window` with `method(..).reading().idempotent()`. Add one sample call per tool to `samples()`; the schema tests use the samples. Keep each description to one or two sentences saying that times are timeline seconds and that x and y are shares of the source picture. Extend `src/crates/concat-mcp/tests/e2e.rs` with an agent-style run that checks the picture is not letterboxed. Add a "Shorts" row and a short recipe to `docs/MCP.md`.

**Milestone 6: the editor.** Add the Slint component `ShortsPanel` and a `Shorts` global in a new file, `src/crates/concat/ui/inspector/shorts-panel.slint`. The panel shows:
- the source frame at the playhead, about 320 px wide;
- over it, a rectangle with the frame's shape, sized `1/zoom` of the largest one that fits. Dragging its body moves it, and dragging a corner zooms it;
- under it, three layout buttons (Crop, Fit + blur, Off) and the buttons Centre, "Add pan key here" and "Apply to all clips on lane";
- blur, zoom and shift sliders, shown only for Fit + blur.

For a Custom clip, show the buttons with none selected and no rectangle.

Add "Shorts" after "Basic" in the Video tab's sections for non-shape clips, and its `if root.showing == "Shorts":` branch, in `src/crates/concat/ui/workspace/config-pane.slint`. Re-export the global the way `Backdrop` is. Add `src/crates/concat/src/studio/shorts.rs` with these `Studio` methods:

- **`shorts_refresh`** fills the global from the selection and the playhead, using `read`. For the picture, it maps the playhead to content time with `doc_view::content_at`, then to the file's time through the clip's `MediaCut.time`, then calls `concat_host::media::still_at(path, seconds, 320)` and `host::image_of`. It refreshes on selection change and when the playhead settles, using the same trigger the `Backdrop` panel uses.
- **`shorts_choose`** applies a layout to the selected clips.
- **`shorts_drag`** and **`shorts_release`** handle dragging. While dragging, `apply_knob` is called with the key `"shorts-window"`, so a drag is one undo step. On a clip without pan keys, the drag applies Crop with the new window. On a clip with keys, it applies `pan` with one move at the playhead and glide `HAIR`, which edits the key there.
- **`shorts_centre`** moves the window back to the centre.
- **`shorts_add_pan`** adds a move at the playhead with `DEFAULT_GLIDE`.
- **`shorts_apply_to_lane`** applies the current layout to every clip on the selected clip's lane.
- **`shorts_set_blur`** sets the blur, zoom and shift for Fit + blur.

Wire the callbacks in `src/crates/concat/src/lib.rs` next to the `Backdrop` wiring. Put every label in `src/crates/concat/locales/en.json` under keys starting `shorts.`.

**Milestone 7: auto-follow, a prototype first.** Start by checking whether the model finds the subject at all, then build the feature only if the prototype passes.

*Prototype.* Write a throwaway test, marked `#[ignore]`, in `src/crates/concat-host/src/shorts/follow.rs`. Turn `shorts.rs` into `shorts/mod.rs` if needed. The test:
1. decodes ten frames, one per second, of a talking-head clip and of a gameplay clip, using `concat_media`'s `Decoder::open(path, DecodeOptions::default().starting_at(..).scaled_to(w, h))` with `next_frame()`, as `src/crates/concat-host/src/stabilize.rs` does around lines 176-200;
2. runs `concat_vision::segment::Segmenter`, using `selfie()` (compiled in, no download) or `person(file)` when the downloaded person model is present (see `Cutouts::downloaded` in `src/crates/concat-host/src/cutout.rs` around line 117);
3. calls `begin()`, then `mask(&frame)`;
4. prints each mask's weighted centre.

Keep the feature only if the talking-head centres follow the person within about 0.05 of the eye. Gameplay is expected to find little or nothing, which is acceptable. Record the result in Surprises & Discoveries.

*Build*, if the prototype is kept. Write `follow(model, item, zoom, progress, cancel) -> Result<Vec<Move>, String>`:
1. Sample the clip's used range at 4 frames per second, decoded at 256 px on the short side.
2. Take each mask's weighted centre. A frame with no person holds the previous centre; the very first holds the middle.
3. Move the target only when the centre leaves a dead zone of 0.06 around it, so the camera holds still on small moves.
4. Smooth with an exponential filter, α = 0.3.
5. Drop points with Ramer-Douglas-Peucker at a tolerance of 0.02. This line-simplification method removes points that lie within the tolerance of the line between their neighbours.
6. Make each remaining point a `Move` with a 0.5 s glide.
7. Map decoded file times back to content time through `MediaCut.time`, which accounts for speed and speed curves.

Expose it as the API method `shorts.follow`. It runs as a background job with progress and done or failed events, shaped like the stabilize job's. Add the MCP tool `shorts_follow`, and a "Follow person" button in the panel.

**Milestones 8 to 11: exporting a Short on its own.** Added 2026-12-11 at the owner's request: "I should be able to export shorts without having to export the entire project". Today every export renders the whole timeline that is showing, from 0 to its end (`concat_host::export::request_for` reads `view.showing`; `ExportSpec` has no timeline or range). The owner chose both remedies: a Short as a timeline of its own, made from a stretch of the main edit, and exporting a marked range of any timeline.

Both rest on one new document edit, so the cutting is done by the document's own split, which already keeps keyframes, speed, fades and transitions right, rather than by trimming flattened export clips by hand.

**Milestone 8: `duplicateTimeline` in `concat-doc`.** Add `Command::DuplicateTimeline { sequence, span: Option<(Tick, Tick)>, frame: Option<Frame>, name: Option<String> }`, implemented in `src/crates/concat-doc/src/commands/project.rs` beside `add_timeline`. It:
1. mints a sequence that copies the source's background, linkage and markers, with the given frame (else the source's) and name (else "<source name> copy");
2. copies every lane in order (visible, muted, captions kept) and every item on them with `copy_of`, remapping `link.to` and `heard.clip` to the copies (or dropping them when their clip was not copied);
3. with a span, splits every copied item at its two ends with `split_one`, removes what falls outside, and moves what is left back by the span's start, together with the markers;
4. shows the new timeline in a tab of its own and answers with its id.

It is one undo step. It refuses an unknown timeline and an empty or reversed span. Tests in `src/crates/concat-doc/tests/commands.rs`: a whole copy is equal apart from ids; a span keeps a clip's keys at the same picture moment and its speed; links follow; undo removes everything.

**Milestone 9: export a chosen timeline and range.** `ExportSpec` (in `concat-host`) gains `timeline: Option<String>` (a sequence id) and `from`/`to: Option<f64>` (timeline seconds). `request_for` and the out-of-process `export_apart::Order` export the named timeline, else the one showing. With a range, they work on a scratch copy of the document: apply `duplicateTimeline` with the span, then flatten the new sequence, with `effect_time_offset` set to the range's start so shader clocks keep their place. The API's `export.run` and the MCP `export_start` tool get the fields through `ExportSpec`. Tests: an export of 2 to 4 seconds is 2 seconds long; a named, non-showing timeline is the one rendered.

**Milestone 10: a Short from a range.** In `concat_host::shorts`, `short_from(model, sequence, span, frame) -> Vec<Command>` is a two-step recipe: `duplicateTimeline` with the span and a 1080x1920 frame (else the given one), then `layout(Crop)` over the picture clips it made. These are two steps because a batch cannot name ids minted inside it. Add the API request `shorts.create { path, timeline?, from, to, width?, height?, layout? }`, answering with the new timeline's id and the skipped clips, and the MCP tool `shorts_create`. The owner's flow for agents becomes: `shorts_create` for each highlight, `shorts_pan` where needed, then `export_start` with `timeline`.

**Milestone 11: the editor.**
- In and Out marks on the timeline: the keys I and O set them at the playhead and Alt+X clears them, and the ruler shades the span between them. The marks are view state kept in `Studio`, not in the document.
- "New Short from In to Out" in the Shorts section, and in the timeline's context menu when there is a span. Without marks, the span of the selected clips is used.
- The Export dialog gains "Timeline" (the tabs) and "Range: Whole timeline / In to Out", the latter enabled only when marks are set.


**Milestones 12 to 15: sizing, fills and hooks.** Added 2026-12-11 at the owner's request, after cutting a Short from their own Warzone footage: "there should be an option to let me resize the video and even if its short of the frame the rest can be filled with blur or ambient effect or something like that and there should be a way to add title or hook or something like that easily". The owner chose: all three fills (blur as now, a new ambient, a solid colour); a size that also goes below full width; and a hook that is a big title in the band above the picture for the first few seconds, from a few styles.

**Milestone 12: an ambient background.** A clip's `Background` (`src/crates/concat-doc/src/model/sequence.rs`) gains `Ambient { amount }`: the clip's own picture enlarged to cover, blurred more than `Blur` at the same amount, darkened and with its colours lifted, the look of YouTube's ambient mode. It is written in the project file as the choice `ambient` with one float (`file/form.rs`), checked as a unit like `Blur` (`model/check.rs`), carried through `commands/look.rs`, the API's wire model (`concat-api/src/wire.rs`) and `concat-export/src/flatten.rs` as `ExportBackdrop::Ambient { amount }`. The renderer is not changed: `concat_export::with_backdrops`, the one function the monitor and the export both draw backgrounds with, draws an ambient background as a `Backdrop::Blur` at `AMBIENT_SPREAD` (1.6) times the blur's sigma and then appends one pass of the built-in `concat.adjust` package (exposure -1 stop, saturation +35, vignette 35) to that background layer's effects. The clip inspector's Canvas background choice (`studio/backdrop.rs`, numbered 0 black, 1 blur, 2 colour, 3 still) gains 4 ambient with the blur's amount slider. Tests: the file round-trips `ambient`; a rendered frame with an ambient background is darker at its edges than the same frame with a blur background, and more saturated than a plain darkening would be.

**Milestone 13: one Fit layout, any size, three fills.** In `concat_host::shorts`, `Layout::FitBlur { blur, zoom, shift_y }` becomes `Layout::Fit { fill, size, shift_y }` with `Fill::Blur(amount)`, `Fill::Ambient(amount)` or `Fill::Colour(Color)`. `size` is a factor over the fitted size from `MIN_SIZE` (0.5: half the frame's width for a landscape clip in a portrait frame) to 8; 1 is full width. `read` answers `Read::Fit` with the same fields, from the clip's background. The API's `ShortsLayoutSpec` gains `fit { fill?, amount?, colour?, size?, shiftY? }` (fill `blur`, `ambient` or `colour`; blur 0.6 when absent), and `fitBlur` stays accepted with its old fields for the agents already written against it. `ShortsWindowInfo` reports `fit` with `fill`, `amount`, `colour`, `size` and `shiftY`. The MCP descriptions and `docs/MCP.md` follow. In the Shorts tab the layouts read Off, Crop and Fit; under Fit come a Fill choice (Blur, Ambient, Colour), an Amount slider for blur and ambient or a row of colour swatches for colour, a Size slider from 0.5 and a Shift slider. Tests: size 0.5 places the picture at scale 0.5; each fill sets its background; `read` returns what `layout` wrote; a `fitBlur` request still lays out a blur.

**Milestone 14: hooks.** `concat_host::shorts::hook(model, sequence, text, style, seconds) -> Result<Command, String>` makes one `AddTextClip` at the timeline's start, `seconds` long (3 when absent, held to the timeline's length), on a free lane above everything, in the band above the picture: when the picture clip under the start is in the Fit layout, the title is centred in the gap between the frame's top and the picture's top if that gap is at least an eighth of the frame, and otherwise at -0.36 of the frame's height from centre, over the top of the picture. Three `HookStyle`s give the title its look, all centred, wrapped at 88% of the frame's width and set in fonts Concat ships: `Bold` (Anton, white, black outline, shadow), `Plate` (Archivo Black, black on a yellow plate) and `Pop` (Anton, yellow, thick black outline). The API request `shorts.hook { path, timelineId?, text, style?, seconds? }` answers with the title's id; the MCP tool `shorts_hook` calls it. The Shorts tab gains a Hook section: a text field, the three styles, a seconds field and an Add hook button, which adds the hook and selects it, so the text inspector opens on it for any further change. Tests: the hook lands at 0 for 3 s above the picture; a 2 s Short gets a 2 s hook; with the picture shifted down, the hook sits in the gap; each style is the look it says.

**Milestone 15: on the owner's footage.** On the 20 s Warzone clip: a Short with Fit, Ambient, size 0.8 and shift 0.1, and a Pop hook; export it and check that the hook shows at 1 s and is gone at 5 s, that the picture is smaller than the frame's width, and that the fill around it is a soft, darker copy of the picture.

**Why milestones 16 to 19.** The owner showed two of their own Shorts (youtube.com/shorts/KwlqJvJBgIM and 3US1r-bBfu8). Both lay gameplay out the same way: zoomed to about 1.8 times the fitted size so it fills the width with its sides cut off, a band about 57% of the frame's height, centred over a dark blurred copy of itself, with a thin orange line along the band's top and bottom edges and a hook in the room above, in an Impact-like face that keeps the casing typed ("bad timing..."). Fit at size 1.8 already gives the band. The owner asked for the rest, and for the whole look saved as a template named "warzone" that New Short can start from.

**Milestone 16: an edge line.** A picture gains `edge: Option<Edge>` (`concat-doc` `model/item.rs`), `Edge { color, width }` with the width a share of the frame's height (0 to 0.05). It is written as the field `edge`, checked, patched through `ItemPatch::edge` and the API's clip patch, and flattened to `ExportClip::edge`. `resolve` keeps an `edges` map beside `backdrops`, and `with_backdrops` (the one place the monitor and the export add layers behind a picture) draws an edge as a solid layer between the background and the picture: `PlannedLayer::edge` in `concat-render/src/plan.rs` sizes a small solid frame to the picture's own box plus the width on every side, through the picture's own transform, so it follows the picture's size, offset, pans and rotation. Where the picture runs off the frame (its sides, at size 1.8) the line shows only along the edges that are inside it. Test: an export of a Fit 1.8 picture with an orange edge is orange just outside the band's top and bottom, the picture inside, and the fill further out.

**Milestone 17: the Gameplay look.** `Layout::Fit` gains `edge: Option<Edge>`, written by `layout` and read back by `read`; Crop and Off clear a picture's edge. The API's `fit` spec takes `edgeColour` and `edgeWidth`, and `shorts.window` reports them. The darker fill is Ambient at a low softness (0.15), which a render on the owner's footage showed to be the dark, still-recognisable copy of the references, so no new fill is added. `HookStyle::Classic` is Anton, white, a black outline and a shadow, in the casing typed. The panel's Fit section gains an Edge row: on or off, its colour and its width.

**Milestone 18: Short templates.** `concat_host::shorts::templates`: a `ShortTemplate { id, name, layout, hook }` where `hook` is a style and a length, read from TOML the way caption styles and text presets are. The built-in ones ship in `concat-host/short-templates/` and are embedded: "Warzone" (Fit, Ambient 0.15, size 1.8, centred, an orange #ff5a1f edge 0.003 wide, a Classic hook for 3 s) and "Full frame" (a centred crop). A user's are `*.toml` files under `<config>/short-templates/`, and `save` writes one there from the selected clip's layout and the Hook section's style and length. In the Shorts tab a Template choice heads the panel: picking one lays out the selected clips with it and sets the Hook section's style and length, and New Short makes the Short with the template picked. A name field and Save as template keep the current look. The API's `shorts.create` takes `template` (an id or a name) and `hookText`; `shorts.templates` lists them; the MCP tools follow. Tests: the built-ins parse; a template saved and read back is the same; a template applies its layout and edge; `shorts.create` with the Warzone template and a hook text makes the Short with both.

**Milestone 19: on the owner's footage.** The 20 s fight made with the Warzone template and the hook "bad timing...", exported, and set beside the references.

## Concrete Steps

All commands run from `~/personal_projects/concat/src` unless they say otherwise.

Prerequisite, once:

    brew install cmake
    cargo build -p concat-host

Expect a long first build (several minutes) ending in `Finished`. If it fails on FFmpeg, run `brew install ffmpeg` and retry.

Milestone 1. Write the tests named under Validation into a `#[cfg(test)] mod tests` in `src/crates/concat-host/src/shorts.rs` first, then:

    cargo test -p concat-host shorts

Expect compile errors before the implementation, and afterwards:

    test result: ok. 9 passed; 0 failed

(the count grows as later milestones add tests). Commit:

    git add src/crates/concat-host
    git commit -s -m "feat(shorts): window maths for vertical layouts"

Milestones 2 and 3 use the same command and commit as `feat(shorts): crop, fit + blur and off layouts as one edit` and `feat(shorts): pan moves as eased keys`.

Milestone 4:

    cargo test -p concat-api

The new tests live in `src/crates/concat-api/tests/shorts.rs`. Build their project around a real 16:9 test video, prepared the same way `src/crates/concat-mcp/tests/e2e.rs` prepares its media.

Then try it by hand. Write a file `$TMPDIR/shorts.jsonl` with one request per line:
1. `project.create` (location: a fresh temporary folder; video: 1080x1920);
2. `media.import` of a 16:9 file;
3. `edit.apply` with `addClip`;
4. `shorts.layout` with `{"kind":"crop"}` on that clip;
5. `shorts.window` at time 1.0.

The clip's id comes from the view that the `addClip` line returns, so run the first three lines, read the id, then add lines 4 and 5. Run:

    cargo run -p concat-cli -- api < $TMPDIR/shorts.jsonl

The last line of output should contain `"layout":"crop"`.

Milestone 5:

    cargo test -p concat-mcp

Expect all tests to pass, including `the_tool_list_fits_an_agents_context`. If that test fails, apply the Decision Log rule and record the measured sizes in Surprises & Discoveries.

Milestone 6:

    cargo build --profile quick -p concat
    python3 scripts/locales.py --check
    cargo clippy -p concat --lib --profile test -- -D warnings
    cargo run --profile quick -p concat

Then do the window walkthrough under Validation.

Final gate:

    cargo fmt --check
    cargo clippy --workspace --exclude concat --all-targets -- -D warnings
    cargo clippy -p concat --lib --profile test -- -D warnings
    cargo test --workspace
    cargo test --workspace --doc
    python3 ../scripts/locales.py --check

The scripts live at the repository root, so from `src/` they are `../scripts/`. Equivalently, run them from the repository root as `python3 scripts/locales.py --check`.


## Validation and Acceptance

**Milestone 1 tests** go in `concat-host`, using `LAND = Fit { source: (1920.0, 1080.0), frame: (1080.0, 1920.0) }`:

- `cover_of_landscape_in_portrait`: `LAND.cover()` is 3.1605 (that is, 1920/607.5) to within 1e-6.
- `default_window_is_centred`: scale is about 3.1605 and both offsets are 0.
- `window_clamped_at_edges`: at x = 0 the picture moves right by the full allowance, at x = 1 left by the same amount, and offset_y is 0 at zoom 1.
- `zoom_clamped`: zoom 100 gives scale 8 and zoom 0.2 gives the cover scale.
- `round_trip`: `window_of(placement(w))` returns the clamped `w` to within 1e-9, for x and y in {0.2, 0.5, 0.8} and zoom in {1, 1.7}.
- `tall_source_has_no_room`: a 1080x1920 source in a 1080x1920 frame has cover 1, gives offset_x 0 at x = 0.9, and produces nothing NaN.
- `not_covering_reads_none`: `window_of(1.0, 0.0, 0.0)` is none.
- `fit_of_respects_crop`: a 1920x1080 clip cropped 0.25 from the left gives a source of 1440x1080. Build the model with a small helper copied from `src/crates/concat-doc/tests/commands.rs` lines 25-111 (`project()`, `video()`, `exec()`).
- `agrees_with_renderer`: build a `concat_render::plan::PlannedLayer::picture(..)` with the computed scale and offsets, and check that `Geometry::of(&layer, 1920, 1080, 1080, 1920)` covers the whole 1080x1920 frame at x = 0, x = 1 and the maximum zoom. This is the test that proves "no black edges" against the real drawing code.

**Milestone 2 tests** use a model with two video clips, one title, one sound-only clip, and one video whose media has no size:

- `crop_on_many_is_one_batch`: both videos change, and one undo restores both.
- `skips_non_pictures`: the title and the sound clip are reported as "not a picture", the sizeless video as "no size", and the rest still apply.
- `crop_resets_stretch_and_rotation`: a clip with stretch 1.3, rotation 10° and an OffsetX key ends with stretch 1, rotation 0 and no keys, and reads back as Crop.
- `fit_blur_sets_background`: applying blur 0.6, zoom 1, shift -0.1 reads back as exactly those values.
- `off_restores_first_placement`: Crop then Off reads back as Off.
- `hand_placed_reads_custom`: scale 0.5 with offset 0.2 reads as Custom.

**Milestone 3 tests** use a clip on the timeline from 2 s to 12 s with offset 0 and Crop applied:

- `move_holds_before_and_arrives_at_time`: a move at 7 s to x = 0.9 with a 0.4 s glide reads centred at 6.5 s and at x = 0.9 at 7 s.
- `first_move_adds_start_hold`: a key exists at the clip's first content tick, centred.
- `zero_glide_cuts`: the two keys are 1 ms apart. The reading is centred at 2 ms before the move and at x = 0.9 at it.
- `pan_keys_use_smooth_ease`: the arriving key's ease equals `PAN_EASE`.
- `moves_out_of_order_and_crowded`: moves given as 9 s then 8.8 s, each with 0.4 s glides, are sorted. The 9 s move's hold key sits at 8.8 s, not 8.6 s, and every key time strictly increases.
- `edges_and_outside`: moves at exactly 2.0 s and 12.0 s are accepted. A move at 12.001 s is refused with a message containing "2.00s to 12.00s".

**Milestone 4 tests** go in `src/crates/concat-api/tests/shorts.rs`:

- `layout_crop_then_window_reads_it`: layout "crop", x 0.5, y 0.5, zoom 1, and `maxZoom` above 2.
- `layout_reports_skipped`: a title is reported with its id.
- `pan_then_window_at_time`: after a pan, the window at the move's time has x 0.9.
- `layout_is_one_undo`: one `edit.undo` restores both clips.
- The existing contract test, which checks that every method has a reply schema, passes.

**Milestone 5:**
- The tool schema and sample tests pass, including `every_tool_has_a_schema`, `every_sample_fits_its_schema`, `a_wrong_argument_is_refused` and the size test.
- The e2e test sets the project to 1080x1920, applies `shorts_layout` crop to its clip, and calls `preview_frame`. The top and bottom 5% of the frame's rows are not all black, which proves the picture is no longer letterboxed.

**Milestone 6 is accepted in the running window.** On a 1080x1920 project holding a 1920x1080 clip, with that clip selected:
1. Video tab, Shorts section: a small source picture shows the current frame.
2. Press Crop: the monitor fills from edge to edge, and a rectangle of 9:16 shape sits centred on the small picture.
3. Drag the rectangle fully right: the monitor shows the right side of the gameplay, still with no black edge.
4. Undo once: it goes back to centred.
5. Move the playhead 3 s on and drag the rectangle to the top-right, then press "Add pan key here". Play from the start: the view glides there over about 0.4 s and stays.
6. Press Fit + blur: the whole picture shows across the middle over a blurred copy. Move the Shift slider up and the picture moves up.
7. Press Off: back to the letterboxed strip.
8. Select a second clip on the same lane, press Crop, then "Apply to all clips on lane": both fill the frame, and one undo reverts both.

Take screenshots of steps 2, 3 and 6 when a screenshot tool is available. Otherwise ask the owner to look, and record what they saw in `Artifacts and Notes`.

**Milestone 7:**
- The prototype's printed centres are recorded.
- The unit tests pass:
  - `centre_of` on a synthetic mask with a block on the right gives about 0.8;
  - `smooth` holds still inside the dead zone and is monotone on a step;
  - the point reduction keeps both endpoints;
  - mapping file time to content time is right at speed 2×.
- On a talking-head clip, `shorts_follow` writes fewer than one key per second, and playback keeps the person framed.


## Idempotence and Recovery

Every milestone is additive: new files, new enum variants and new tools. If a milestone has to be redone, `git restore` its files or reset to the previous milestone's commit on `feat/shorts-editor`; nothing outside this branch changes. Applying a layout twice gives the same result as applying it once, because each application clears the keys it owns before writing. Tests and manual checks must create projects in a fresh temporary folder and close them (`project.close`), because Concat locks open project folders with a `concat.lock` file. If a run dies, the lock is released when the process exits; delete the temporary folder. Never open the owner's real projects from a test. The first build downloads prebuilt Skia binaries and compiles whisper.cpp. If it fails partway, re-running `cargo build` resumes.


## Artifacts and Notes

Facts gathered during research, kept so the implementer need not re-derive them.

The `FrameClip` fit rule, from `src/crates/concat-doc/src/commands/look.rs`:

    let fit = (fw / w).min(fh / h);
    let (pw, ph) = (w * fit, h * fit);

The renderer's crop rectangle, from `src/crates/concat-render/src/plan.rs`. At least a tenth of each side remains:

    let cw = ((1.0 - self.left - self.right).max(0.1) * w).max(1.0).min(w - x);

The clip background, from `src/crates/concat-doc/src/model/sequence.rs`:

    /// The item's own frame, enlarged to cover and blurred. `amount` is from 0 to 1.
    Blur { amount: f64 },

Evidence from the milestones (test output, screenshots, measured MCP schema sizes) is added here as it is produced.


## Interfaces and Dependencies

No new dependencies. `concat-host` already depends on `concat-doc`, `concat-render`, `concat-media` and `concat-vision` (with its `infer` feature).

At the end of Milestone 3, `src/crates/concat-host/src/shorts.rs` (or `shorts/mod.rs`) defines:

    pub struct Window { pub x: f64, pub y: f64, pub zoom: f64 }          // Default: 0.5, 0.5, 1.0
    pub struct Fit { pub source: (f64, f64), pub frame: (f64, f64) }
    pub struct Placement { pub scale: f64, pub offset_x: f64, pub offset_y: f64 }
    pub enum Skip { NotPicture, NoSize, Missing }                         // impl Display
    pub fn fit_of(model: &Model, item: ItemId) -> Result<Fit, Skip>;
    impl Fit {
        pub fn cover(&self) -> f64;
        pub fn max_zoom(&self) -> f64;
        pub fn placement(&self, window: Window) -> Placement;
        pub fn window_of(&self, scale: f64, offset_x: f64, offset_y: f64) -> Option<Window>;
    }
    pub enum Layout { Crop(Window), FitBlur { blur: f64, zoom: f64, shift_y: f64 }, Off }
    pub struct Applied { pub command: Command, pub skipped: Vec<(ItemId, Skip)> }
    pub fn layout(model: &Model, items: &[ItemId], layout: &Layout) -> Applied;
    pub enum Read { Crop(Window), FitBlur { blur: f64, zoom: f64, shift_y: f64 }, Off, Custom }
    pub fn read(model: &Model, item: ItemId, at: Tick) -> Result<Read, Skip>;   // `at` is content time
    pub struct Move { pub time: Tick, pub window: Window, pub glide: TickDur }  // `time` is timeline time
    pub const DEFAULT_GLIDE: TickDur;   // 400 ms
    pub const PAN_EASE: Ease;           // Bezier 0.42, 0.0, 0.58, 1.0
    pub fn pan(model: &Model, item: ItemId, moves: &[Move]) -> Result<Command, String>;

Here `Model`, `ItemId`, `Tick`, `TickDur`, `Ease` and `Command` are the `concat_doc` types of those names.

At the end of Milestone 4, `concat_api::Request` has `ShortsLayout`, `ShortsPan` and `ShortsWindow`, serialised as `shorts.layout`, `shorts.pan` and `shorts.window`, and `concat_api::Reply` has `ShortsApplied(Box<ShortsApplied>)` and `ShortsWindow(ShortsWindowInfo)`, shaped as described in Plan of Work.

At the end of Milestone 5, `concat-mcp` lists the tools `shorts_layout`, `shorts_pan` and `shorts_window`.

At the end of Milestone 6, `src/crates/concat/ui/inspector/shorts-panel.slint` exports `ShortsPanel` and `global Shorts`:

    in property <int> layout;                // 0 Off, 1 Crop, 2 FitBlur, 3 Custom
    in property <image> source;
    in property <float> x, y, zoom, max-zoom, blur, zoom-fit, shift, aspect;
    callback choose(int); callback drag(float, float, float); callback release();
    callback centre(); callback add-pan(); callback apply-to-lane();
    callback set-blur(float, float, float);

These are wired to the `Studio` methods `shorts_refresh`, `shorts_choose`, `shorts_drag`, `shorts_release`, `shorts_centre`, `shorts_add_pan`, `shorts_apply_to_lane` and `shorts_set_blur` in `src/crates/concat/src/studio/shorts.rs`.

At the end of Milestone 7, if built, there is also `concat_host::shorts::follow(model: &Model, item: ItemId, zoom: f64, progress: &dyn Fn(f32), cancel: &AtomicBool) -> Result<Vec<Move>, String>`, the API method `shorts.follow` (a job) and the MCP tool `shorts_follow`.


---

Revision note (2026-12-10): First version. It replaces a checklist-style plan at `docs/superpowers/plans/2026-12-10-shorts-editor.md` (deleted, never committed) with this ExecPlan, because the owner asked for plans in the `.agent/PLANS.md` format, tailored to Concat. The content is the same design, made self-contained: the research findings moved into Surprises & Discoveries and Context and Orientation, and the decisions into the Decision Log.
