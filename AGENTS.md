# Notes for coding agents

Concat is a Rust video editor. The Cargo workspace is in `src/`, not at the repository root, so run every `cargo` command from `src/`. `src/README.md` maps the crates, and `CONTRIBUTING.md` holds the house rules. The repository's `run-concat` skill (`.claude/skills/run-concat/SKILL.md`) explains how to build and look at the editor window.

# ExecPlans

When writing complex features or significant refactors, use an ExecPlan from design to implementation, as `.agent/PLANS.md` describes. ExecPlans live in `.agent/plans/`. When asked to implement one, read `.agent/PLANS.md` and the whole plan first, then work through its milestones, keeping its `Progress`, `Surprises & Discoveries`, `Decision Log` and `Outcomes & Retrospective` sections up to date as you go.
