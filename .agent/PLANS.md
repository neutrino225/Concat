# Concat Execution Plans (ExecPlans)

This document describes the requirements for an execution plan ("ExecPlan") in this repository: a design document that a coding agent, or a person new to Concat, can follow to deliver a working feature or system change in the video editor. Treat the reader as a complete beginner to this repository. They have only the current working tree and the single ExecPlan file you give them. They have no memory of earlier plans, earlier conversations or any outside context.

ExecPlans live in `.agent/plans/`, named `YYYY-MM-DD-<short-slug>.md` (for example `.agent/plans/2026-12-10-shorts-editor.md`). The file holds the ExecPlan alone, with no surrounding code fence.


## How to use ExecPlans and PLANS.md

When authoring an ExecPlan, follow this file to the letter. If it is not in your context, read the whole of it again first. Read the source the plan touches thoroughly, and keep re-reading it, so the plan is accurate. Start from the skeleton at the end of this file and fill it in as you research.

When implementing an ExecPlan, do not stop to ask the user for "next steps": go on to the next milestone. Keep every section up to date, and at every stopping point add to or split the entries in `Progress` so they say plainly what is done and what is next. Resolve ambiguities yourself, record how you resolved them in the `Decision Log`, and commit often. The exceptions are the ones this repository and its owner set: never push, open a pull request, publish a release, or delete files you did not create without the owner asking for it in so many words.

When discussing an ExecPlan, record every decision in its `Decision Log`, so it is always clear why the plan changed. ExecPlans are living documents. It must always be possible to restart the work from the ExecPlan alone.

When a design has hard requirements or real unknowns (a model's accuracy on gameplay footage, whether the renderer can do something at 4K 60, whether FFmpeg exposes a stream property), use milestones to build a proof of concept or a "toy implementation" that shows whether the idea holds. Read the source of the crates involved, including vendored ones under `src/patches/`, and include prototypes to guide the full implementation.


## Requirements

These are not negotiable:

- Every ExecPlan must be fully self-contained. In its current form it contains all the knowledge and instructions a novice needs to succeed.
- Every ExecPlan is a living document. Whoever works on it revises it as progress is made, as things are discovered and as decisions are settled. Each revision stays fully self-contained.
- Every ExecPlan must let a complete novice implement the feature end to end with no prior knowledge of this repository.
- Every ExecPlan must produce behaviour someone can watch working - in the editor window, through the API or MCP, or in an exported file - not merely code changes that "meet a definition".
- Every ExecPlan must define every term of art in plain language, or not use it.

Purpose and intent come first. Begin by explaining in a few sentences why the work matters to someone editing video with Concat: what they can do after the change that they could not do before, and how to see it working. Then take the reader through the exact steps to get there: what to edit, what to run, and what they should observe.

The agent carrying out your plan can list, read and search files, run the project and run tests. It knows no earlier context and cannot infer what you meant in an earlier milestone. Repeat every assumption you rely on. Do not point to blogs or outside documentation. If knowledge is needed, put it in the plan in your own words. If an ExecPlan builds on an earlier ExecPlan that is checked in under `.agent/plans/`, refer to it by path. If the earlier one is not checked in, include everything relevant from it. A design document under `docs/` may be named for history, but the ExecPlan must not depend on the reader opening it.


## What every Concat ExecPlan must restate

A beginner will not know these things, and each one has broken builds or reviews before. Repeat whichever ones apply, in your own words, in `Context and Orientation` or `Concrete Steps`:

- **Where the workspace is.** The git root and the Cargo workspace are different folders. Every `cargo` command runs from `src/`, not the repository root.
- **What a build needs.** FFmpeg 7 or newer (development libraries; `brew install ffmpeg` on macOS), `cmake` and a C++ toolchain (whisper.cpp is compiled in), and the pinned Rust toolchain in `src/rust-toolchain.toml`. Say whether the plan has checked that these are present.
- **The crate map** and which way dependencies point. `concat-core` (time, frames) ← `concat-doc` (the document model; every edit is a `Command` checked before it is kept, with undo) ← `concat-host` (sessions, project folders, previews, jobs) ← `concat-api` (JSON requests and replies) ← `concat-server` (the API on a socket) and `concat-mcp` (the API as MCP tools for AI agents). `concat-render`, `concat-export`, `concat-effects`, `concat-media` (the only crate that knows FFmpeg) and `concat-vision` (ONNX models) sit under `concat-host`. The editor window is the `concat` crate, written in Slint (`.slint` files under `src/crates/concat/ui/`) with its Rust side under `src/crates/concat/src/`. Nothing may make `concat-core` depend on media.
- **Which surfaces a feature reaches.** A user-facing feature in Concat usually needs up to four layers: the edit in `concat-doc` or `concat-host`, a method in `concat-api`, a tool in `concat-mcp`, and controls in the editor window. Say which ones this plan touches and why. When the window and an agent should behave the same, put the logic below both, in `concat-host` or `concat-doc`, and have both call it.
- **House rules.**
  - Every new file starts with the SPDX header (`// SPDX-License-Identifier: AGPL-3.0-or-later` and a `SPDX-FileCopyrightText` line).
  - `missing_docs` is on and warnings are errors, so every public item needs a doc comment, in plain English, in the voice of the code around it.
  - Log through `log::` macros, never stdout. Stdout is the MCP protocol.
  - Every string the window shows is a locale key in `src/crates/concat/locales/en.json`; run `python3 scripts/locales.py`.
  - A new model goes in `models/manifest.toml`; check it with `python3 scripts/models.py --check`.
  - Code is formatted by rustfmt at width 100.
  - Add no new dependencies unless the plan argues for them.
  - Commit with `git commit -s`.
- **Tool budgets.** The MCP tool list has a size test (`the_tool_list_fits_an_agents_context` in `src/crates/concat-mcp/src/schema.rs`). New tools need short descriptions, and a plan that adds tools says what it will do if that test fails.
- **Staying close to upstream.** This repository is a fork of `jub0t/concat`. Prefer new files and new modules to edits in large existing files. Prefer composing existing edit commands to changing the project file format or the renderer. Record any deliberate divergence in the `Decision Log`.


## Formatting

The format and envelope are simple and strict. When an ExecPlan is shared in a message, it is one fenced code block labelled `md`, starting and ending with triple backticks, with no further triple-backtick fences inside. Show commands, transcripts, diffs and code as indented blocks inside that single fence. When an ExecPlan is written to its own file under `.agent/plans/`, leave the outer fence off. Put two newlines after every heading, use `#`, `##` and so on, and write lists with correct syntax.

Write in plain prose. Prefer sentences to lists. Avoid checklists, tables and long enumerations unless brevity would hide the meaning. Checklists are allowed only in the `Progress` section, where they are required. Narrative sections stay prose-first.


## Guidelines

Self-containment and plain language matter most. If you introduce a phrase that is not ordinary English ("keyframe", "lane", "content time", "tick", "echo", "batch command"), define it at once and show the reader where it appears in this repository by naming the files or types. Do not write "as defined previously" or "according to the architecture doc"; put the explanation here, even if you repeat yourself. Concat's own words are worth defining every time. For example: a *lane* is a track on the timeline; an *item* or *clip* is one thing placed on a lane; a *tick* is the model's unit of time (`TICKS_PER_SECOND` in `src/crates/concat-doc/src/time.rs`); and *content time* is a clip's own clock, which starts at the clip's `offset` rather than at its place on the timeline.

Avoid the common failures. Do not rely on undefined jargon. Do not describe "the letter of a feature" so narrowly that the code compiles but does nothing useful. Do not leave key decisions to the reader. Where there is ambiguity, resolve it in the plan and say why you chose that path. Explain what the user sees in full; specify incidental implementation details sparingly.

Anchor the plan in observable outcomes. Say what the user can do afterwards, the commands to run and the output they should see. Phrase acceptance as behaviour a person can check rather than as internal attributes. For example: "after `cargo run -p concat-cli -- api '{\"method\":\"shorts.window\",...}'` the reply contains `\"layout\":\"crop\"`", or "in the editor, choosing Crop on a 16:9 clip in a 1080x1920 project fills the monitor with no black bars"; not "added a ShortsWindow struct". If a change is internal, explain how its effect can still be shown, for instance by tests that fail before the change and pass after it.

Name repository context explicitly. Give files with full repository-relative paths, name functions and modules exactly, and say where new files go. When several areas are touched, include a short orientation paragraph explaining how they fit together, so a novice can find their way. When running commands, show the working directory and the exact command line. When outcomes depend on the environment (macOS versus Linux, a GPU versus none, a model downloaded or not), state the assumptions and give alternatives where reasonable.

Be idempotent and safe. Write steps so they can be run more than once without damage or drift. If a step can fail halfway, say how to retry or adapt. Concat project folders are locked while open (`concat.lock`), so a test or a manual check that opens a project must close it or use a fresh folder under a temporary directory. Never point a test at the owner's real projects. If a destructive step is ever needed, spell out the backup or the safe fallback.

Validation is not optional. Include instructions to run the tests, to start the system where that applies, and to watch it do something useful. For Concat, choose from these levels and use every one the feature reaches:

- **Unit and command tests.** Run them with `cargo test -p <crate>` from `src/`. Command-level tests for the document live in `src/crates/concat-doc/tests/`.
- **The API without a window.** `cargo run -p concat-cli -- api '<json>'` sends one request. `cargo run -p concat-cli -- api < file.jsonl` sends several.
- **MCP.** Use the end-to-end test in `src/crates/concat-mcp/tests/e2e.rs`, or point a client at `concat --mcp`.
- **Pictures.** A `preview.frame` request (MCP `preview_frame`) shows the composited frame at a time. The golden image corpus is in `src/crates/concat-corpus`.
- **The editor window.** Use `cargo run --profile quick -p concat` (the repository's `run-concat` skill describes this). Say exactly what to click and what should appear, and capture screenshots when a tool for it is available. Do not claim that window behaviour works unless someone has seen it.
- **The CI gate before finishing.** Run from `src/`:
  - `cargo fmt --check`
  - `cargo clippy --workspace --exclude concat --all-targets -- -D warnings`
  - `cargo clippy -p concat --lib --profile test -- -D warnings`
  - `cargo test --workspace` (or `cargo nextest run --workspace --profile ci`)
  - `cargo test --workspace --doc`
  - `python3 scripts/locales.py --check` if any strings changed

Show expected outputs and error messages, so a novice can tell success from failure.

Capture evidence. When steps produce terminal output, short diffs or logs, include them as indented examples. Keep them short and focused on what proves success. If you need to include a patch, prefer file-scoped diffs or small excerpts that a reader can recreate by following your instructions, rather than large pasted blobs.


## Milestones

Milestones are narrative, not bureaucracy. If you break the work into milestones, introduce each with a short paragraph:

- the scope
- what will exist at the end that did not exist before
- the commands to run
- the acceptance you expect to see

Keep it readable as a story: goal, work, result, proof. Progress and milestones are different things: milestones tell the story, and progress tracks the fine-grained work. Both must exist. Never shorten a milestone for the sake of brevity, and do not leave out details that a later implementer could need.

Each milestone must be independently verifiable and must move the overall goal forward. In Concat, a good order usually runs from the inside out:
1. the model or host logic, with its tests
2. the API method
3. the MCP tool
4. the window's controls
5. anything that runs as a long background job, such as a model over video frames

Each step is usable on its own: an agent can use the API before the window has a button.


## Living plans and design decisions

- ExecPlans are living documents. As you make key design decisions, update the plan to record both the decision and the thinking behind it. Record every decision in the `Decision Log` section.
- ExecPlans must contain and maintain four sections: `Progress`, `Surprises & Discoveries`, `Decision Log`, and `Outcomes & Retrospective`. None of them is optional.
- When you discover something that shaped your approach, capture it in `Surprises & Discoveries` with a short piece of evidence; test output is ideal. Examples: how the renderer actually composes a picture, a clamp in a command, an undo or inverse that behaves unexpectedly, a performance cost, a test budget near its limit.
- If you change course mid-implementation, record why in the `Decision Log` and reflect the consequences in `Progress`. Plans are guides for the next contributor as much as checklists for you.
- When a major task or the whole plan is complete, write an `Outcomes & Retrospective` entry. Summarise what was achieved, what remains and what you learned.


## Prototyping milestones and parallel implementations

Prototyping milestones are acceptable, and often encouraged, when they reduce the risk of a larger change. Examples:
- running a vision model over ten frames of real footage to see whether it finds anything
- trying two ways of expressing a layout and comparing them with `preview.frame`

Keep prototypes additive and testable. Label them clearly as prototyping, describe how to run them and see their results, and state the criteria for keeping or discarding them.

Prefer additive changes followed by subtractions that keep the tests passing. Parallel implementations are fine when they reduce risk or let tests keep passing during a migration. An example is keeping an adapter beside an older path. Describe how to validate both paths and how to retire one safely. When several new libraries or feature areas are involved, consider spikes that test the feasibility of each one on its own.


## Skeleton of a good ExecPlan

    # <Short, action-oriented description>

    This ExecPlan is a living document. The sections `Progress`, `Surprises & Discoveries`, `Decision Log`, and `Outcomes & Retrospective` must be kept up to date as work proceeds. It is maintained in accordance with `.agent/PLANS.md` at the repository root.

    ## Purpose / Big Picture

    Explain in a few sentences what someone editing with Concat gains after this change and how they can see it working. State the user-visible behaviour: in the window, through the API or MCP, or in an exported file.

    ## Progress

    Use a list with checkboxes to summarise the fine-grained steps. Document every stopping point here, even if that means splitting a partly completed task into two ("done" and "remaining"). This section must always reflect the actual current state of the work.

    - [x] (2026-12-10 13:00Z) Example completed step.
    - [ ] Example incomplete step.
    - [ ] Example partly completed step (completed: X; remaining: Y).

    Use timestamps to measure the rate of progress.

    ## Surprises & Discoveries

    Document unexpected behaviour, bugs, optimisations or insights found during implementation. Give short evidence.

    - Observation: …
      Evidence: …

    ## Decision Log

    Record every decision made while working on the plan in this format:

    - Decision: …
      Rationale: …
      Date/Author: …

    ## Outcomes & Retrospective

    Summarise outcomes, gaps and lessons learned at major milestones or at completion. Compare the result against the original purpose.

    ## Context and Orientation

    Describe the current state relevant to this task as if the reader knows nothing. Name the key files and modules by full path. Define every non-obvious term. Restate whichever of the points under "What every Concat ExecPlan must restate" in `.agent/PLANS.md` apply. Do not refer to earlier plans that are not checked in.

    ## Plan of Work

    Describe in prose the sequence of edits and additions. For each edit, name the file and location (function, module) and what to insert or change. Keep it concrete and minimal.

    ## Concrete Steps

    State the exact commands to run and the working directory for each (usually `src/`). When a command produces output, show a short expected transcript the reader can compare against. Update this section as work proceeds.

    ## Validation and Acceptance

    Describe how to exercise the system and what to observe, at every level the feature reaches: tests, the API through `concat-cli`, MCP, and the editor window. Phrase acceptance as behaviour, with specific inputs and outputs. For tests, write "run <command> and expect <N> passed; the new test <name> fails before the change and passes after".

    ## Idempotence and Recovery

    Say which steps can be repeated safely. If a step is risky, give a safe retry or a rollback. Keep the environment clean afterwards: projects closed, temporary folders removed.

    ## Artifacts and Notes

    Include the most important transcripts, diffs or snippets as indented examples. Keep them short and focused on what proves success.

    ## Interfaces and Dependencies

    Be prescriptive. Name the crates, modules and types to use and why. Specify the types, traits and function signatures that must exist at the end of each milestone, with stable paths such as `concat_host::shorts::layout`. For example:

    In src/crates/concat-host/src/shorts.rs, define:

        pub fn layout(model: &Model, items: &[ItemId], layout: &Layout) -> Applied;

If you follow the guidance above, a single stateless agent, or a human novice, can read your ExecPlan from top to bottom and produce a working, observable result. That is the bar: self-contained, self-sufficient, novice-guiding, outcome-focused.

When you revise a plan, make sure the change is reflected across every section, including the living-document sections. Write a note at the bottom of the plan describing the change and the reason for it. ExecPlans must describe not just the what but the why of almost everything.
