# Rail effects and interactions inventory (T0, S7)

Source: `C:/DESARROLLO - ALEX/Gentleman-Terminal` (`src/ui/*.ts`, `src/styles*.css`). Reference only; port natively to GPUI, all strings in Spanish (S8).

## Global behavior
- Rail width 400 px, vertical scroll, scrollTop preserved on repaint. No drag/resize. Hide/show via toggle + Ctrl+Shift+B (GPUI: already has right-sidebar toggle).
- Persisted: dock prefs (tab Files/Changes, list/tree), MCP "conectar al iniciar". In memory only: expanded rows, filters, periods, ordering, skills scope, MCP results, memory cache.
- Motion modes: quality = all animations; performance = no scan/sparks/per-letter typing/current-row pulse; potato/reduced-motion = static, clocks tick 1 s. Port: honor an equivalent setting if the terminal has one, else quality.
- Tooltips: native `title` only. No context menus. Keyboard: Enter/Space on expandable heads, provider chips, project rows; switches stop propagation.

## Cards (common)
- Card `.pn`: hover border pink 32 %, 160 ms transition. Title chip with accent gradient and glowing dot. Rows `.rw.it` hover bg white 3 %; `.cur` pink band with left border and 2.6 s pulse (`rlcur`, 9 %->16 %).
- Live clocks (`data-since`) tick 60 ms fast / 1 s potato; running items show an animated orb glyph, finished show check + mm:ss.

## SESSION
- Read-only: where, project, context (meter, >=85 % turns yellow), profile (tooltip). Session line: "sesion activa · api · version", `stale` dims (opacity .8) when snapshot.
- Expandable rows (chevron, hover/focus bg, click/Enter/Space, state in memory): global, proyectos, memory, mcp, skills. skills has 8-cell ratio bar; mcp has pips + lightning button.

## CONSUMO GLOBAL
- Period chips hoy/7d/30d/total (tab, selected). Provider rows are toggle buttons (include/exclude; last active cannot be excluded; excluded opacity .38). Provider colors: anthropic #FF4F9A, openai #A6E3A1, google #A9C7EE, others ink.
- Cost bars per provider (8 cells green->red). Cards TOKENS / COSTO with sub-text ("~ tok por $", "n de m proveedores"). Token type bars: entrada #A9C7EE, salida #FF4F9A, cache leida #C49BFF, cache escrita #E0C27A, with %. POR PROYECTO top 5 + "+N mas" (only with all providers active). Sparkline "COSTO · ultimos 14 dias" (min height 6 %, peak class, per-day tooltip). "ritmo ~ $/dia". Footer with session share and sources.

## INVERSION POR PROYECTO
- Own period state. Order radio costo/tokens. Rows are expandable buttons (open state kept): detail = respuestas, prom. tokens, costo por respuesta, % costo, % tokens, origen. Current project bold. Top 8 + "+N mas"; "sin consumo en este periodo". Footer "periodo · costo · tokens · N proyectos · fuente".

## MEMORIA
- Cards GUARDADAS / PROYECTOS, POR PROYECTO top 5 with 10-cell bar, RECIENTES 4 rows (type + title). Status notes: reading / error / source. 60 s cache, fetched when the panel is built. No input, no handlers.

## MCP
- "Conectar todos" (parallel probe; disabled + "conectando..." while running). Per-server reprobe button (disabled while probing). Status dot: ok green, auth yellow, failed red, "..." running. Row tooltip = error. "iniciar sesion" only for auth state; after login re-probe every 5 s up to 36 times. Switch "conectar al iniciar" (persisted; connects once per list). Header lightning button connects all (stops propagation); `.run` state fixed yellow. Pips pulse while connecting (0.7 s alternate). Error red / hint yellow messages. Panel state survives repaints.

## SKILLS
- Scope radio terminal/proyecto (proyecto disabled without project). Counter "n distintas". Filters todas/activas/inactivas/usadas (con conteo). Fixed order: usos desc, ultimo uso, nombre. Row: green + bg if read < 600 s, dim if off, tooltip description/path. Switch toggle (optimistic, reverts on error, "rige desde la proxima sesion"). Usage bar 14 cells, count and "hace ...". Error line role=alert.

## HEADS-UP / AGENTS / ODD / RDD / TODO
- HEADS-UP: yellow "!" rows, no handlers. AGENTS: running = orb + live clock + `.cur`; finished = static clock + model meta; tooltips only.
- ODD: switch on/off/"..." busy (ignored while pending, progress cursor, opacity .65), phase rows with orb/clock. Off state gray. RDD: same switch + caret opening layers card (global / repo rows, "activar/desactivar" button, "cambiando..." while pending).
- TODO: list max ~6 rows, scrollable; footer "↓ N mas · scroll"; "expandir/contraer" toggle; row states done / active orb / paused / pending; header n/m 4-cell meter.

## Files / Changes (project card)
- Tabs Files/Changes with count badge (persisted). Buttons list/tree (aria-pressed) and refresh (forces read). Rows with hover and tooltip (path + type), indent by depth; folders collapse/expand; breadcrumbs + "Subir"; no open action; cwd change resets state.

## Hero
- 9 s synchronized loop, 27 s background cross-fade. Non-interactive. Border pink 28 % (55 % when working). Monitor: typing lines, scan 4.5 s, key/finger press, progress bar 1.2 s, chips/caret animations; label live/idle. Alan: breathing 4.5 s, head 9 s, blink, mustache, glasses, wink, eyebrows. Rose: halo 3 s, bloom, petals, unroll 9 s, rings, stem glow. Engram octopus/elephant: jump 4.5 s, head, eyelid, trunk, ears. Repaint keeps node and phase. Performance modes disable scan/sparks.

## Badge
- `v{version} · {commit}[*]` chip with tooltip (commit, dirty, build date), bottom of the rail.
