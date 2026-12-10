# Dashboard rail port (Gentleman Terminal rail -> Gentle Shell GPUI right panel)

Port the rich right "rail" of Gentleman Terminal into the native GPUI Dashboard panel. Branch: `feat/dashboard-rail-port`. Reference implementation: `C:/DESARROLLO - ALEX/Gentleman-Terminal/src/ui/rail.ts` (+ `railhero.ts`, `usagepop.ts`, `memorypop.ts`, `mcppanel.ts`, `skillspop.ts`, `src/styles-rail*.css`), Rust data readers in `Gentleman-Terminal/src-tauri/src/{usage,railsrc,mcp,skills}.rs`.

## Specs

- S1: "mo quiero este diseno que me creaste del panel de la derecha que me creaste en la terminal gpui. el panel que qiuiero que necesito que tu me implemente es este panel de la derecha de esta terminal." The panel lives in THIS terminal (Gentle Shell GPUI), native GPUI, replacing the plain card look with the rail design (pill-title cards: SESSION, HEADS-UP, ODD, RDD, AGENTS, TODO, Files/Changes).
- S2: "quiero que la instale y ña configures completa." Built (`dist` profile), installed and configured end to end.
- S3: SESSION card rows as in the rail: where, project (+branch), context bar, profile, global (Σ tokens + $ total), proyectos (current project tokens + $), memory (engram connected / saved), mcp (n/n conectados + dots), skills (installed / active / used). Rows with detail are expandable (chevron).
- S4: Expandable detail panels: CONSUMO GLOBAL (hoy/7d/30d/total, tokens, costo, por proveedor), INVERSION POR PROYECTO (hoy/7d/30d/total, costo/tokens, ranking with bars and %), MEMORIA, MCP (Conectar todos, per-server tools/latency), SKILLS (ambito, filtros, most-used first).
- S5: Real data, read natively in Rust (no dependency on Gentleman Terminal running): session logs for usage, engram for memory, MCP config probe, skills directories.
- S7: "quiero que le implemente todos los efectos y que tengan todas las interacciones que actualmente tiene el panel en esta terminal y implementalo en la nueva terminal gpui" Every effect (hover, animation, glow, transitions, toggles, tooltips) and every interaction of the current rail (expand/collapse, click include/exclude providers, period filters hoy/7d/30d/total, costo/tokens switch, ODD/RDD switches, MCP connect all / per-server reprobe, skills filters/toggles, tabs Files/Changes, etc.) is reproduced natively. Exhaustive inventory: T0.
- S8: "sobre todo todo debe de estar en espanol" Every user-visible string of the panel (titles, row labels, buttons, tooltips, placeholders, states such as done/waiting, update footer, popovers) is in Spanish. Code, identifiers and commits stay in English.
- S6: Delivery by tranches (user choice): 1) SESSION card rows + rail style; 2) detail panels; 3) hero + version badge.

## Tasks

- T0 (S7): inventory every effect and interaction of the Gentleman Terminal rail with path:line (read-only); it drives T2/T3 scope.
- T1 DONE (S1,S3,S5,S6,S8): commits 053de68..8c616e5 on feat/dashboard-rail-port. (S1,S3,S6): rail-style pill-title cards and SESSION rows with real values (global/proyectos/memory/mcp/skills summaries). Files: `crates/app/src/features/dashboard/`, `crates/app/src/features/session/dash.rs`, new data modules in `crates/core/`. Commit: pending.
- T2a (S4,S7,S8): expandable-row infrastructure (open state in memory, chevron rotation, hover/focus, keyboard Enter/Space), shared widgets (period chips/tabs, meter bars, switch, pill, sparkline), panel host with STUB files per panel (`dashboard/panels/{usage,projects,memory,mcp,skills}.rs`) pre-registered so later workers edit only their own file; interactions/effects of other cards per inventory (ODD/RDD switches + RDD layers card, TODO scroll/expand + footer, Files/Changes tabs+list/tree+refresh, agents/phase live clocks, current-row pulse, card hover). Commit: pending.
- T2b (S4,S5,S7,S8): CONSUMO GLOBAL + INVERSION POR PROYECTO panels (`panels/usage.rs`, `panels/projects.rs`, core aggregation). Commit: pending.
- T2c (S4,S5,S7,S8): MEMORIA + SKILLS panels (`panels/memory.rs`, `panels/skills.rs`, skill toggle persistence). Commit: pending.
- T2d (S4,S5,S7,S8): MCP panel with live probe (`panels/mcp.rs`) + mcp row "N/M conectados" and pips. Commit: pending.
- T3 (S1,S6): hero banner + version badge. Commit: pending.
- T4 (S2): `cargo build --profile dist -p gentle-shell-gpui`, install into the running app, report truthfully. Commit: pending.

## Log

- L1: "imagen 1..8 ... mo quiero este diseno que me creaste del panel de la derecha que me creaste en la terminal gpui. el panel que qiuiero que necesito que tu me implemente es este panel de la derecha de esta terminal. quiero que la instale y ña configures completa. en la terminal de la derecha de laterminal gpui se creativo en esta creaccion en la  nueva terminal."
- L2: "el panel debe de crearlo en esta terminal" (image: Gentle Shell GPUI window with the plain Dashboard on the right).
- L4: "quiero que le implemente todos los efectos y que tengan todas las interacciones que actualmente tiene el panel en esta terminal y implementalo en la nueva terminal gpui"
- L5: "sobre todo todo debe de estar en espanol"
- L3: user decisions: write in the GPUI repo authorized (own branch, commits per unit); data read directly in Rust; delivery by tranches.
