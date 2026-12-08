# Dashboard panel (right sidebar)

Right-side session dashboard in Gentle Shell GPUI, adapted to the terminal's native design, configurable and toggleable.

## Specs

- S1: "quiero que le cree este panel en el front de la terminal y colocalo a la derecha" — a dashboard panel on the RIGHT of the terminal window, native GPUI (not web).
- S2: "quieres que lo adapte al formato de la terminal" — the design must use Gentle Shell's existing UI kit (gpui_kit components, theme colors, fonts), not a foreign look.
- S3: "que funciones absolutamente todo con información real de la terminal" — every card reads real data from the running session/backend: no mock rows. Cards: SESSION (where, project, context, profile, memory/engram, mcp), HEADS-UP, ODD (phase steps when active), RDD (watch state), AGENTS (subagents/jobs), TODO (live tasks), Files·Changes (git status of the tab's project).
- S4: "que pueda ser configurable" — the user can choose which cards are shown; the choice persists across restarts.
- S5: "que se pueda activar y desactivar su visualización en el front de la terminal" — a toggle shows/hides the whole panel (like the existing sidebar toggle), persisting the state.
- S6: installation — the built app must be installable into the running Gentle Shell the same way previous releases were (packaging scripts / setup flow already in the repo).

## Tasks

- T1 (S1,S2,S5): add `LayoutTool::Dashboard` + new feature `features/dashboard/` with a docked panel view following the `agents_dock` pattern; wire toggle into the workspace right-sidebar slot. Commit: `feat(dashboard): native right dashboard shell with toggle`.
- T2 (S3): SESSION card fed by session state (cwd, project, context tokens, profile/model, engram status, mcp count). Commit: `feat(dashboard): session card`.
- T3 (S3): HEADS-UP + ODD + RDD cards from live agent state (blocked/pending, odd phase feed, rdd/review mode when reported). Commit: `feat(dashboard): heads-up, odd, rdd cards`.
- T4 (S3): AGENTS + TODO cards (agents tally from session; `tools::todo_tasks`). Commit: `feat(dashboard): agents and todo cards`.
- T5 (S3): Files·Changes card from `features/git` status of the tab's cwd. Commit: `feat(dashboard): files changes card`.
- T6 (S4): card visibility config + persistence (`settings.json` section), a small configure popover. Commit: `feat(dashboard): configurable cards`.
- T7 (S1-S5): tests per card + toggle/config persistence; `cargo test`. Commit: `test(dashboard): card and persistence tests`.
- T8 (S6): build release and install into the running app via the repo's install flow. Commit: none (release step).

## Log

- L1: "quiero que le cree este panel en el front de la terminal y colocalo a la derecha quiero que lo adapte al formato de la terminal no deje de considerar asoluctamente nada quiero que incluyas todo lo que sengas que instalar y configurar para que funciones asoluctamente todo con informacion real de la terminal."
- L2: "pero quiero que el diseno sea adactado totalmente a esta terminal y que pueda ser configurable y que se pueda activar y desactivar su visualizacion en el front de la terminal"
- L3: mapping — right sidebar slot: `crates/app/src/features/workspace/right_sidebar.rs` (LayoutTool switch, ensure_sidebar_* pattern, ACTIVITY_BAR_WIDTH 42). `LayoutTool` enum + ALL + label/icon/docked: `crates/app/src/features/workspaces/presentation.rs:10-80`. AgentsDock reference: `crates/app/src/features/agents_dock/mod.rs` (follow(SessionView), Close event). Data: todo `state.rs:77` + `crates/core/src/tools.rs:125 todo_tasks`; session stats `session/rpc.rs:904`; agents `session/agents.rs:233,952`; git `features/git/`; engram protocol `core/src/engram.rs`; herdr `core/src/herdr.rs`. Workspace state flags `workspace/mod.rs:503-511,700-704`; render `workspace/render.rs:113-256`.
