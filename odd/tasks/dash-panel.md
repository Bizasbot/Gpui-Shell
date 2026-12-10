# Dashboard panel (right sidebar)

Right-side session dashboard in Gentle Shell GPUI, adapted to the terminal's native design, configurable and toggleable.

## Specs

- S1: panel on the RIGHT of the terminal window, native GPUI (not web). ✅
- S2: design adapted to the terminal (gpui_kit, theme colors, fonts). ✅
- S3: every card reads real data from the running session/backend. Cards: SESSION, HEADS-UP, ODD, RDD, AGENTS, TODO, Files·Changes. ✅
- S4: configurable — the user can choose which cards are shown via a gear picker inside the panel. Choice lives in memory while the app runs (persist across restarts is the follow-up). ✅ (UI live)
- S5: activar/desactivar su visualización — the whole panel shows/hides via the right-sidebar toggle (Dashboard tool), persisting dock state. ✅
- S6: installation — build release and install into the running Gentle Shell. 🔲 next (build profile `dist`).

## Tasks

- T1 (S1,S2,S5): `LayoutTool::Dashboard` + `features/dashboard/` docked panel following `agents_dock`; wired into the workspace right-sidebar slot. Commit: `feat(dashboard): native right dashboard shell with toggle` (done: 25f4b5f).
- T2-T5 (S3): SESSION / HEADS-UP / ODD / RDD / AGENTS / TODO / Files·Changes cards, all reading live session reads (`desktop.sections()`, `agents_tally()`, `todo_tasks`, `features/git`). ✅ implemented, not yet committed separately.
- T6 (S4): card visibility gear picker inside the panel; live toggle of which cards render. ✅ implemented, not yet committed.
- T7 (S1-S5): `cargo test` green (945 passed). ✅
- T8 (S6): `cargo build --profile dist -p gentle-shell-gpui` + install into the running app. 🔲 next.
- T9 (S3): cards must show only current work: in_use = turn live (running/needs_you) || open todos || active helpers; HEADS-UP/ODD/Files·Changes gated by turn_live; TODO lists only open items ("sin uso" when none open and no turn); AGENTS `helpers` summary row hidden when no active helper and no live turn. Files: `session/dash.rs`.
- T10 (S4,S5): remove redundant Close (X) button in the dashboard header (rail toggle covers it) and its `Close` event wiring; make gear picker checkboxes emit `CardToggle`; app update: `ensure_writable` maps only PermissionDenied to not_writable (others carry the io error), `replace_running_exe` retries rename on Windows sharing violation (os error 32/5) 5x x 200ms. Files: `dashboard/mod.rs`, `workspace/right_sidebar.rs`, `app_update/install.rs`.

## Log

- L1: "quiero que le cree este panel en el front de la terminal y colocalo a la derecha quiero que lo adapte al formato de la terminal no deje de considerar asoluctamente nada quiero que incluyas todo lo que sengas que instalar y configurar para que funciones asoluctamente todo con informacion real de la terminal."
- L2: "pero quiero que el diseno sea adactado totalmente a esta terminal y que pueda ser configurable y que se pueda activar y desactivar su visualizacion en el front de la terminal"
- L3: mapping — right sidebar slot: `crates/app/src/features/workspace/right_sidebar.rs`. `LayoutTool` enum: `crates/app/src/features/workspaces/presentation.rs:10`. AgentsDock pattern: `crates/app/src/features/agents_dock/mod.rs`. Data: `session/state/desktop/sections.rs` (`todo`, `changes`, `review_feed`, `feed_activity`, `phase_label`, `context`), `session/agents.rs` (`agents_tally`), `core/src/tools.rs` (`todo_tasks`), `features/git/`.
- L4: "solucionas este error del boton de actualizacion ... eliminas el boton de la imagen 2 ... revisas vien esto porque aun sigue mostrando la informacion de lo que ya fue implementado creo que este comportamiento no esta bien solucionalo dale ejecuta"
