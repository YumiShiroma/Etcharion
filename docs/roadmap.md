# Roadmap

Stages are numbered `0.0.1`, `0.0.2`, … and are labels in this document and in
`docs/metrics-log.md`, not `Cargo.toml` versions: the workspace stays on
`0.0.1` while the stages accumulate. `0.1.0` is declared by the maintainer, not
by the roadmap: a closed backlog or a green gate does not start it, and no tag,
version bump or `publish = false` removal happens before that explicit command.
When the command comes, the version and the annotated tag change together.

Stage numbers are labels, not a contract: a gap is a stage that was renumbered
or dropped, not missing work. 0.0.806, 0.0.811, 0.0.827–0.0.829 and
0.0.850–0.0.860 were never assigned, and the table below is the one chronology.

## Status
| Stage | Status |
|---|---|
| 0.0.1 | **done** — Gerber and Excellon parse, the egui shell draws the board at 198.9 fps offscreen and 60 fps in a window |
| 0.0.2 | **done** — picking, measurement, level of detail and D-code labels |
| 0.0.3 | **done** — project v6 interop, layer and aperture tables, themes, property editing and archive v6 (ADR 0006) |
| 0.0.4 | **done** — move, rotate, mirror, delete, width, undo and redo, rebuild on edit |
| 0.0.5 | **done, one gap parked** — writers are byte-identical on every standard aperture; rounded pads still differ by the reference's corner sampling (parked, #18) |
| 0.0.6 | **done for geometry** — ODB++ and IPC-2581 read and write; nets and stackup are not modelled yet, so those sections are counted and reported rather than stored |
| 0.0.7 | **done** — net-aware rules, two profiles, JSON and Markdown reports; parity with the reference is recorded under 0.0.79 |
| 0.0.8 | **done for the core** — arrays, rails, fiducials, V-cut; mill tabs, mouse bites, venting and panel re-editing remain |
| 0.0.9 | **done** — stackup rows, auto-build, validation and an isometric preview; artwork arrived in 0.0.82 |
| 0.0.10 | **done** — connectivity extraction, IPC-D-356 comparison, test points and net-aware DFM |
| 0.0.11 | **done for the model** — library model, package, import/export, search and authoring operations; dialogs and a Manager window remain (#12) |
| 0.0.12 | **done for the CLI** — recipes, batch mode, JSON schemas for every report; a documented Rust API surface is still open |
| 0.0.13 | **done** — shell, six modes, overlay panels and a layout that survives a restart |
| 0.0.14 | **done for the CAM surface** — grouped layers, tabbed table, edit verbs; property editing remains |
| 0.0.15 | **done** — Analysis mode with profile selection, findings card and one-click netlist; IPC-D-356 stays on the CLI |
| 0.0.16 | **done for the interface** — Panelize builds and checks a panel; tabs, mouse bites and re-editing remain |
| 0.0.17 | **done for the modes** — Aperture and Component read the library and apply items; authoring dialogs remain |
| 0.0.18 | **done for the generator** — Stencil mode derives paste from copper and reports release metrics; recipes and home plates remain |
| 0.0.19 | **done** — film compensation grows copper and scales the film about the origin; per-layer datum and region growth remain |
| 0.0.20 | **done** — stackup editor with live validation and preview; per-row layer links and materials |
| 0.0.21 | **done** — command palette, help window and the view shortcuts that were documented but missing |
| 0.0.22 | **done** — named workspaces store layout, mode and theme next to the layout file |
| 0.0.23 | **done** — stencil recipes and the aperture and footprint authoring dialogs |
| 0.0.24 | **done** — V5 console chrome, stage ribbon, scene grid and inspector hero |
| 0.0.25 | **done** — persisted theme and mode, edge stubs, per-mode inspector cards and table detail |
| 0.0.26 | **done for writers** — committed corpus, `xtask legacy` byte comparison and a CI job; info and DFM JSON follow |
| 0.0.27 | **done for geometry** — revision diff, text and JSON reporting, `etcharion diff`; nets and components remain |
| 0.0.28 | **done** — DFM and netlist run on workers with progress; the board snapshot is still a clone |
| 0.0.29 | **done for ODB++** — component model, ODB++ import with pins and nets, `parts`, Component mode; IPC-2581 and assembly checks remain |
| 0.0.30 | **done for reading** — IPC-2581 components with pins and nets; component writing, BOM and assembly checks remain |
| 0.0.31 | **done** — net-aware clearance and annular ring; mask, silkscreen, via and waivers remain |
| 0.0.32 | **done** — larger type, wider gutters, content-sized stacks, contextual toolbar, snapping |
| 0.0.33 | **done for aspect** — drill aspect ratio; mask and silkscreen rules remain |
| 0.0.34 | **done** — tool modes before actions, explicit snap toggles and a fixed inspector width |
| 0.0.35 | **done** — mask expansion, silkscreen width and silkscreen over pads |
| 0.0.36 | **done for four** — `info`, `debris`, `accept` and `batch`; `testpoints` and `export-3d` remain |
| 0.0.37 | **done for test points** — probe candidates with nets and CSV; `export-3d` remains |
| 0.0.38 | **done** — board extrusion to OBJ and STL |
| 0.0.39 | **done** — components round-trip through ODB++ and IPC-2581; `bom` output |
| 0.0.40 | **done** — assembly sanity checks and pick-and-place CSV |
| 0.0.41 | **done** — DFM waivers with layer and position matching |
| 0.0.42 | **done** — pour boundary clearance, holes included; pour-to-pour remains |
| 0.0.43 | **done for inspection** — `parse`, `native`, `schema` and export aliases |
| 0.0.44 | **done** — `stencil`, `check-nets`, `subtract`, `intersect` and reference aliases |
| 0.0.45 | **done** — orbitable 3D envelope in the shell and draggable panel widths |
| 0.0.46 | **done** — pour-to-pour clearance, mask webs, hole spacing |
| 0.0.47 | **done for the editor** — pin nets are editable in Component mode; project persistence remains |
| 0.0.48 | **done for components** — project archives carry components and pins; layer edits remain |
| 0.0.49 | **done** — panels scroll inside their rectangles, fixed grid pitch, snap crosshair |
| 0.0.50 | **done** — fit on resize, correct zoom scale and nearest-vertex snapping |
| 0.0.51 | **done** — pad-over-trace picking, object snap follows the picked object, refit on resize |
| 0.0.52 | **done** — slider zoom anchored at the cursor, hard panel widths |
| 0.0.53 | **done** — pinch zoom anchored at the pointer, settable board origin |
| 0.0.54 | **done** — 16 crates and 39 edges; empty `columnar`/`cli` retired, unused edges removed |
| 0.0.55 | **done** — camera controller extracted; pan, slider zoom and fit are unit-tested |
| 0.0.56 | **done** — shell split into camera, canvas, chrome, panels, windows |
| 0.0.57 | **done** — command dispatch 192 lines; implementations grouped in `cli/` |
| 0.0.58 | **done for DFM** — rules split into six modules; IPC-2581 parser next |
| 0.0.59 | **done** — theme styles applied only on change |
| 0.0.60 | **done** — IPC-2581 state machine split into start/empty/end handlers |
| 0.0.61 | **done for grid snap** — pure snap helper and test; board snapshot and translation cache remain |
| 0.0.62 | **done** — `egui_kittest` harness; mode chips, stages, tool buttons and the shortcut table are tested |
| 0.0.63 | **done** — `cargo xtask check` and the code-shape ratchet; AGENTS.md records the test rules |
| 0.0.64 | **done** — literal-text gate, git hooks, `cargo deny` fixed and wired, CLI/undo/i18n rules |
| 0.0.65 | **done** — `check-dupes`: the egui family at one version, enforced instead of printed |
| 0.0.66 | **done** — panel export keeps instance names; panel DFM is net-aware |
| 0.0.67 | **done** — pointer profiles: wheel zooms for a mouse, two-finger scroll pans for a touchpad |
| 0.0.68 | **done** — round trip investigated: arcs flatten once, the second pass is a fixed point |
| 0.0.69 | **done** — workers share an `Arc<Board>`; translations measured and left alone; palette module |
| 0.0.70 | **done** — tabs, mouse bites, vents, rotation and bad-board marks |
| 0.0.71 | **done** — layer, library and panel commits; film, paste and library actions are undoable |
| 0.0.72 | **done** — layer name/purpose/side and object aperture/polarity editors, all undoable |
| 0.0.73 | **done** — `release` writes artwork, reports, BOM, positions and a hashed manifest |
| 0.0.74 | **done** — `info` report parity on both fixtures; drills and bounds aligned |
| 0.0.75 | **done** — the project archive stores edited layers (ADR 0006) |
| 0.0.76 | **done** — diff compares components, pin nets and connectivity counts |
| 0.0.77 | **done** — library package, import/export, stencil and symbol authoring, search |
| 0.0.78 | **done** — shell tails: active layer, open/save dialogs, recent files, drag and drop |
| 0.0.79 | **done for the corpus** — DFM outcomes: limits, classification, rule names, exact geometry |
| 0.0.80 | **done** — conformance: cited requirements, boundary rule cases (all fabricator limits covered), Ucamco corpus, KiCad DRC, matrix and CI; oracle demoted to legacy |
| 0.0.81 | **done** — fuzzing found and fixed two parser panics; criterion benches, dhat budgets, property tests, weekly bench CI job; three opt-in widget snapshots with a lavapipe CI job |
| 0.0.82 | **done** — 3D preview: copper artwork on the visible face, stackup thickness with a visual stretch, shaded solid and a snapshot |
| 0.0.83 | **done** — Gerber display: every layer visible by default, draw order by kind, copper-first pick, no geometry LOD |
| 0.0.84 | **done** — pointer control: wheel pan, Shift/ctrl modifiers, right-click pick, box selection, always-on crosshair |
| 0.0.85 | **done** — origins: space, grid, film box, panel array, datum; markers, snapping and archive persistence |
| 0.0.86 | **done** — zoom anchor: cursor (default), view centre or space origin |
| 0.0.87 | **done** — one `View` transform for grid, markers, picking and the wgpu board; fit no longer shifts the camera |
| 0.0.88 | **done** — grid and origin markers drawn in the board's wgpu pass |
| 0.0.89 | **done** — object snapping to vertices and edges, Tab cycling, multi-selection summary and the full object inspector |
| 0.0.90 | **done** — crosshair in the board pass, exact flash boxes, polygon hit fix, grid follows any step |
| 0.0.91 | **done** — the board pass no longer mirrors Y against the pointer and the picker |
| 0.0.92 | **done** — selection overlay leaves the UI-thread lock; huge selections stay interactive |
| 0.0.93 | **done** — V-Sync is a saved setting, on by default |
| 0.0.94 | **done** — grid and cursor buffers cached; 60 FPS on the 21-layer sample |
| 0.0.95 | **done** — repeated click walks the object stack; pick order is layer-side aware |
| 0.0.96 | **done** — selection and measurement frames are 1.5 px at every zoom |
| 0.0.97 | **done** — Preferences window (Edit → Preferences…, Ctrl+,) and a selection-width setting |
| 0.0.98 | **done** — D-code labels are stroke segments in the board pass |
| 0.0.99 | **done** — `.etchio` projects, maximised window, new File menu and project folder |
| 0.0.100 | **done** — every dialog opens centred; Import has a directory browser |
| 0.0.101 | **done** — Import picks the format first, then the file or folder |
| 0.0.102 | **done** — the wheel over a panel scrolls the panel, not the board |
| 0.0.103 | **done** — multi-select and folder import; dialogs split into `browser` and `import` modules |
| 0.0.104 | **done** — windows split one dialog per module; clearer “Up” button |
| 0.0.105 | **done** — Nerd Font fallback; the browser Up button uses its arrow glyph |
| 0.0.106 | **done** — panels split per surface; inspector, table and status split per mode |
| 0.0.107 | **done** — shell state transitions moved out of `lib.rs`; the file is under 1 000 lines |
| 0.0.108 | **done** — frame loop split into stage, stacks, windows and frame start/end |
| 0.0.109 | **done** — chrome split into top bar, menus, toolbar, actions and status |
| 0.0.110 | **done** — Edit menu: drag to move, copy in place, new shortcut map |
| 0.0.111 | **done** — rebuilt boards install in the paint callback; no UI renderer lock |
| 0.0.112 | **done** — drag no longer takes the egui context lock twice |
| 0.0.113 | **done** — move arms without a selection and shares the button with a rubber band |
| 0.0.114 | **done** — commands act on the whole selection; move stays a tool |
| 0.0.115 | **done** — a command chosen with nothing selected waits for the selection |
| 0.0.116 | **reverted in 0.0.117** — status readouts moved to a strip at the window bottom |
| 0.0.117 | **done** — status block back in the left stack; both it and the layer list clip to their panel |
| 0.0.118 | **done** — status block taller, layer list shorter; DFM hint and engine footer removed |
| 0.0.119 | **done** — rotate and mirror pivot on the space origin |
| 0.0.120 | **done** — Shortcuts window (`Shift+F1`) generated from one binding table |
| 0.0.121 | **done** — `LayerType` (44) replaces the stored `LayerKind`, which is derived |
| 0.0.122 | **done** — layer types travel in a side-car member; the v6 manifest stays untouched |
| 0.0.123 | **done** — importers name the layer type; the X2 file function overrides the name |
| 0.0.124 | **done** — the icon font is a compiled-in subset; nothing loads from the system |
| 0.0.125 | **done** — audit: the type is wired into the constructor, the dead classifier is gone |
| 0.0.126 | **done** — layer commands split into `edit/layer.rs`; `set_layer_type` is the missing mutator |
| 0.0.127 | **done** — two colours per layer in the model, the scene and the side-car |
| 0.0.128 | **done** — layer table with the 44 types, two colour buttons, add/delete/rename |
| 0.0.129 | **done** — the layer list is flat, in board order |
| 0.0.130 | **done** — one row per layer: type left of the name, colours right |
| 0.0.131 | **done** — icons come from the bundled subset; the rename glyph is no longer a box |
| 0.0.132 | **done** — Coords panel under the layers; the status block becomes a thin command line |
| 0.0.133 | **done** — grid step beside the coordinates; the origin row and the DFM line are gone |
| 0.0.134 | **done** — the snap hint and the stack position move to the status line |
| 0.0.135 | **done** — status texts at 12 px; the line grew to hold them |
| 0.0.136 | **done** — Info selected and the Selection filter on the right; tables open from Tools |
| 0.0.137 | **done** — the filter becomes the reference data dock; Show boxes gate picking per layer and aperture |
| 0.0.138 | **done** — the dock takes half the column; Ctrl+F searches it |
| 0.0.139 | **done** — one flat D-code list, cross-tab search, ODB++ tarballs, key gate |
| 0.0.140 | **done** — ODB++ reads MISC layers and surfaces; every listed layer is kept |
| 0.0.141 | **done** — the stack follows the default rendering template; D-codes label one layer each |
| 0.0.142 | **done** — a layer colour rebuilds on pointer release, not per picker frame |
| 0.0.143 | **done** — one D-code label per position, copper wins the tie |
| 0.0.144 | **done** — labels keep a glyph box apart, not just distinct centres |
| 0.0.145 | **done** — labels are white on a dark halo at 11 points |
| 0.0.146 | **done** — the D-code is centred on its pad |
| 0.0.147 | **done** — Info selected gets a quiet label column and right-aligned values |
| 0.0.148 | **done** — the inspector loses its card and fills its half of the column |
| 0.0.149 | **done** — layer rows move by dragging their grip |
| 0.0.150 | **done** — the whole row selects, double-clicks and drags |
| 0.0.151 | **done** — drop frame, show/hide all, cheaper drag |
| 0.0.152 | **done** — the active layer is framed; the inspector fills its half |
| 0.0.153 | **done** — painted stripes in the inspector; rows clear the scrollbar |
| 0.0.154 | **done** — the empty inspector uses the same fields; the picker stops forcing frames |
| 0.0.155 | **done** — empty inspector ends at the fields; film compensation moves to Tools |
| 0.0.156 | **done** — D-code owners follow the visible layers |
| 0.0.157 | **done** — a colour repaints the layer without rebuilding the geometry |
| 0.0.158 | **done** — picking follows the same stack order as the painting |
| 0.0.159 | **done** — review: Escape closes every window; a type change repaints an untouched palette |
| 0.0.160 | **done** — the layer table's column menu closes #45 |
| 0.0.161 | **done** — the aperture editor is ported: D-code, shapes, live preview, apply as one step |
| 0.0.162 | **done** — the editor opens from Tools and seeds itself when nothing is selected |
| 0.0.163 | **done** — `A` opens the aperture editor |
| 0.0.164 | **done** — the editor's left column gains the custom outline, scale and fit |
| 0.0.165 | **done** — the aperture editor is closed; macro and library parity goes to #49 |
| 0.0.166 | **done** — rotated rectangles, changed-field marks and library files |
| 0.0.167 | **done** — the preview shows the loaded shape dashed and marks edited vertices |
| 0.0.168 | **done** — per-field marks, a violet ghost and a grid behind the preview |
| 0.0.169 | **done** — the dashed ghost closes; the editor's left column is filled |
| 0.0.170 | **done** — donut, thermal, D-pack and home plate in the model and the editor |
| 0.0.171 | **done** — rectangle corners and mirroring, five home-plate variants |
| 0.0.172 | **done** — opening a project replaces the cached scene; no renderer lock |
| 0.0.173 | **done** — shape fields wired, thermal/donut/home plate redrawn, import dialog dressed |
| 0.0.174 | **done** — thermal and home plate deferred to #50; the import list fills its panel |
| 0.0.175 | **done** — the chosen format keeps a frame; Draw to flash lands |
| 0.0.176 | **done** — Draw to flash builds an aperture from a region's outline |
| 0.0.177 | **done** — Draw to flash also converts a line that already has a D-code |
| 0.0.178 | **done** — the renderer honours a pad's rotation; chamfered rectangles use the outline |
| 0.0.179 | **done** — oversize and undersize with millimetres and a percentage |
| 0.0.180 | **done** — the change applies to the dimension once, not to each side |
| 0.0.181 | **done** — oversize destinations: in place or onto a new layer at the same coordinates |
| 0.0.182 | **done** — a waiting command collects objects anywhere until the right button confirms |
| 0.0.183 | **done** — confirmation reads the right-button press, so a two-finger tap works |
| 0.0.184 | **done** — the layer header's column menu sits at the edge; show and hide read in order |
| 0.0.185 | **done** — Coords is anchored above the hint line instead of under the layer list |
| 0.0.186 | **done** — the window no longer forces a maximized state; the compositor decides |
| 0.0.187 | **done** — Align layers moves one layer onto another by two object picks |
| 0.0.188 | **done** — the last command's message is back in the status panel |
| 0.0.189 | **done** — Tools in spec order; Measure reports distance, ΔX and ΔY |
| 0.0.190 | **done** — Add flash: D-code choice, hatched preview, click places a pad |
| 0.0.191 | **done** — Add text: box, font dialog, filled contours on the layer |
| 0.0.192 | **done** — Add polygon: basic rings and contours with holes |
| 0.0.193 | **done** — the contour polygon is an unfilled frame, not a region |
| 0.0.194 | **done** — the contour is a stroked polygon object; its width is chosen first |
| 0.0.195 | **done** — Quick part builds a component from the picked pads |
| 0.0.196 | **done** — Quick part proposes the next number after the last part |
| 0.0.197 | **done** — parts draw as rectangles with crosshairs; the Parts table has names |
| 0.0.198 | **done** — part focus, filled highlight, pad-sized frames and aligned columns |
| 0.0.199 | **done** — the part layers exist only once their side has a part |
| 0.0.200 | **done** — a part's designator and angle are edited in the table |
| 0.0.201 | **done** — Escape and a click on bare board clear a highlighted part |
| 0.0.202 | **done** — review fixes: working table editors, part toggles, Quick part guards |
| 0.0.203 | **done** — Reports with five computed tabs, layer scope, CSV save |
| 0.0.204 | **done** — the report's Save opens the file dialog with a folder browser |
| 0.0.205 | **done** — a report tab builds its own table when opened |
| 0.0.206 | **done** — Shell window state grouped; the part frame follows its pads |
| 0.0.207 | **done** — Export writes Gerber by selected layers, ODB++ and IPC-2581 |
| 0.0.208 | **done** — Print plots the chosen layers into a vector PDF |
| 0.0.209 | **done** — the PDF writes path operators after their operands |
| 0.0.210 | **done** — the print sheet centres the plot or puts it in a chosen corner |
| 0.0.211 | **done** — the print dialog redesigned: layer table, preview, orientation, scale |
| 0.0.212 | **done** — print scale 100 % is the real size; Fit to sheet computes the percentage |
| 0.0.213 | **done** — audit fixes: NC Drill export, fit clamp, PDF stroke scale, nets tab |
| 0.0.214 | **done** — DXF export writes the selected layers as a 2D drawing |
| 0.0.215 | **done** — print rotates, mirrors and tiles the sheet |
| 0.0.216 | **done** — DXF import: lines, circles, arcs, polylines and solids |
| 0.0.217 | **done** — NC Mill import: routed slots from `.mill` and `.rout` files |
| 0.0.218 | **done** — the file browser: columns, format chips, recents, breadcrumbs |
| 0.0.219 | **done** — browser fixes: one folder button, columns that fit |
| 0.0.220 | **done** — browser: format chips dropped, the path gets its own row |
| 0.0.221 | **done** — paste: macro outlines honour their rotation |
| 0.0.222 | **done** — save and export cards: names, groups, summaries |
| 0.0.223 | **done** — drill display: pad holes, slots, plating and the tool dock |
| 0.0.224 | **done** — review fixes: three triangle streams, dialog guards, docs |
| 0.0.225 | **done** — DFM mode shell: issue list, severity filters, repair tools |
| 0.0.226 | **done** — DFM profiles: create, edit, delete and persist |
| 0.0.227 | **done** — DFM sketch alignment: checklist right, Add menu out |
| 0.0.228 | **done** — Error Explorer: search, waivers, Ctrl+F, full-height checklist |
| 0.0.229 | **done** — DFM repair: net attribute and through via |
| 0.0.230 | **done** — DFM repair: connect nets and layer-span vias |
| 0.0.231 | **done** — DFM repair: cut a trace and join nearest copper points |
| 0.0.232 | **done** — DFM ribbon: grouped SVG icons, tooltips, centred row |
| 0.0.233 | **done** — layout: saved panel widths clamped to the splitter range |
| 0.0.234 | **done** — DFM: finding card breaks its grid rows again |
| 0.0.235 | **done** — DFM repair: cut a trace at the clicked point |
| 0.0.236 | **done** — DFM: the analysis mode renamed to DFM in the code |
| 0.0.237 | **done** — DFM: console panels, rule grouping and a pinned finding card |
| 0.0.238 | **done** — Coords: one aligned card in every mode |
| 0.0.239 | **done** — DFM: waivers saved per board and cleared from the checklist |
| 0.0.240 | **done** — DFM: the left column fills its space and follows the console language |
| 0.0.241 | **done** — DFM: locate a finding with layer isolation, arrows and stepping |
| 0.0.242 | **done** — DFM: edge pointers for off-screen sites and arrow-key walking |
| 0.0.243 | **done** — Info panel: the reference field order, with derived pad type |
| 0.0.244 | **done** — DFM repair: connect between segments, cut opens closed rings |
| 0.0.245 | **done** — DFM repair: Connect arms as a command and warns about shorts |
| 0.0.246 | **done** — DFM repair: cut a filled region along a line |
| 0.0.247 | **done** — DFM: the ribbon folds; waivers keyed by layer content |
| 0.0.248 | **done** — DFM: walk the spots inside a rule and draw the measured gap |
| 0.0.249 | **done** — nets: plated holes only, and only where the copper really is |
| 0.0.250 | **done** — DFM markers: label beside the line, larger arrow and ticks |
| 0.0.251 | **done** — DFM: copper-to-edge points at the edge, with its pair drawn |
| 0.0.252 | **done** — Altium: extensions, NC Drill dialect and report files |
| 0.0.253 | **done** — DFM: draw a trace on the active copper layer |
| 0.0.254 | **done** — jobs queue; a DFM report marks itself stale after an edit |
| 0.0.255 | **done** — netlist: candidate slots, and a worker panic that reports itself |
| 0.0.256 | **done** — traces drawn or connected reuse a circular aperture |
| 0.0.257 | **done** — Draw trace: dashed rubber band, snap ring and live length |
| 0.0.258 | **done** — aperture editor: scrolling rail, shape tiles, dimensions, apply count |
| 0.0.259 | **done** — D-code arrows, Rounded removed again, styled rectangles export as macros |
| 0.0.260 | **done** — preview grid anchored on the pad centre, whole-pixel lines |
| 0.0.261 | **done** — aperture library manager; apertures read out of a Gerber |
| 0.0.262 | **done** — View: pin numbers, net names, pad stack, part centroids |
| 0.0.263 | **done** — pin numbers: larger, on the pad centre |
| 0.0.264 | **done** — four mode chips in work order; libraries moved to Tools |
| 0.0.265 | **done** — the parts window closes, and Escape closes it too |
| 0.0.266 | **done** — compositing: the stack read from the other side |
| 0.0.267 | **done** — print to a CUPS printer; reports: test points and print |
| 0.0.268 | **done** — Info in every mode: summary above the selected object |
| 0.0.269 | **done** — the window no longer waits for the board |
| 0.0.270 | **done** — save, export and print write on a worker thread |
| 0.0.271 | **done** — Panel mode: boxed outlines, every feature reachable |
| 0.0.272 | **done** — Panel settings: three steps, a live map, a pinned build |
| 0.0.273 | **done** — a region range below a chunk no longer underflows |
| 0.0.274 | **done** — a built panel keeps the size it was built with |
| 0.0.275 | **done** — fiducials sit in the rail, not on the field |
| 0.0.276 | **done** — panelization no longer starts DFM |
| 0.0.277 | **done** — frame attachment: V-cut all round, or routed tabs |
| 0.0.278 | **done** — rails on all sides, a pair, or none |
| 0.0.279 | **done** — instances merge into one layer per source layer |
| 0.0.280 | **done** — V-cut follows the board border, not the gap centre |
| 0.0.281 | **done** — bridges between boards are placed once |
| 0.0.282 | **done** — tab perforation: two rows, 3 or 5 holes |
| 0.0.283 | **done** — fiducials at the field edge, with a mask opening |
| 0.0.284 | **done** — V-cut replaces V-score in code, layer and interface |
| 0.0.285 | **done** — V-cut lines cross the gaps between boards |
| 0.0.286 | **done** — V-cut runs through the rails to the panel edge |
| 0.0.287 | **done** — shared boards count their edits for staleness |
| 0.0.288 | **done** — source and panel are separate documents with their own views |
| 0.0.289 | **done** — Stencil targets the board or the panel |
| 0.0.290 | **done** — panel settings live in the layout and survive a restart |
| 0.0.291 | **done** — parked views keep their scene up to a memory limit |
| 0.0.292 | **done** — the backlog is reconciled and the next order is recorded |
| 0.0.293 | **done** — Stencil lists and draws only its four layers |
| 0.0.294 | **done** — paste expansion can be set per aperture |
| 0.0.295 | **done** — Stencil exposes the aperture editor and library |
| 0.0.296 | **done** — Stencil toolbar icons, 1:1 default and the paste editor |
| 0.0.297 | **done** — Ctrl+click adds and removes objects from the selection |
| 0.0.298 | **done** — Stencil's toolbar holds only its own tools |
| 0.0.299 | **done** — every toolbar is content sized and centred |
| 0.0.300 | **done** — Stencil: footprint/library sources, recipes, issues, undo |
| 0.0.301 | **done** — the paste editor seeds after the pad is picked |
| 0.0.302 | **done** — the paste editor seeds the pad shape |
| 0.0.303 | **done** — the paste preview centres pad and opening together |
| 0.0.304 | **done** — the paste editor uses the three-column variant |
| 0.0.305 | **done** — the paste editor is carded like the C mockup |
| 0.0.306 | **done** — the paste editor matches the C mockup layout |
| 0.0.307 | **done** — the paste editor uses the mockup typography and field rhythm |
| 0.0.308 | **done** — the paste editor matches the C mockup one to one |
| 0.0.309 | **done** — pair modes follow the selection and the preview matches the aperture editor |
| 0.0.310 | **done** — selected paste openings preview and edit in place |
| 0.0.311 | **done** — all-with-aperture reaches identical openings with other codes |
| 0.0.312 | **done** — the aperture filter selects checked openings for Edit |
| 0.0.313 | **done** — the aperture list selects or clears every code at once |
| 0.0.314 | **done** — offset and heel/toe are based on the pad and previewed |
| 0.0.315 | **done** — the preview is centred and the pad keeps its real size |
| 0.0.316 | **done** — Preferences: Common settings and Typography |
| 0.0.317 | **done** — the interface scale uses steps instead of a dragged slider |
| 0.0.318 | **done** — Preferences: the shortcut editor with conflict checks and reset |
| 0.0.319 | **done** — a shortcut is recorded from the keyboard, not typed |
| 0.0.320 | **done** — Preferences: layer colours as editable sets |
| 0.0.321 | **done** — the panel is read-only for every command |
| 0.0.322 | **done** — the Stencil target is remembered across a restart |
| 0.0.323 | **done** — fiducial-clearance and 3:2 warnings with an adjustable threshold |
| 0.0.324 | **done** — mixed separation: scored boards in a routed frame |
| 0.0.325 | **done** — a rotated panel turns its pads' apertures |
| 0.0.326 | **done** — paste openings follow the pad's angle |
| 0.0.327 | **done** — aperture recognition and its scan window |
| 0.0.328 | **done** — Help: walkthrough topics, search and diagrams |
| 0.0.329 | **done** — Help covers every window and the pictures animate |
| 0.0.330 | **done** — captions under the help pictures, and recognition shown as a fit |
| 0.0.331 | **done** — the interface language is a chip in the top bar and survives a restart |
| 0.0.332 | **done** — the Russian help text rewritten; the language choice moved to Preferences |
| 0.0.333 | **done** — `EN | RU` inside the Help window |
| 0.0.334 | **done** — thermal and home plate are tiles in the aperture editor again |
| 0.0.335 | **done** — review debt #51 re-audited; fixed items removed, the rest sharpened |
| 0.0.336 | **done** — same-size drill tools keep their plating and hole class |
| 0.0.337 | **done** — drill holes are cut out of copper pours too |
| 0.0.338 | **done** — report, print, folder listing and aperture read run off the render thread |
| 0.0.339 | **done** — the export keeps its path; a new folder name cannot escape |
| 0.0.340 | **done** — the region pass shares the board vertex upload |
| 0.0.341 | **done** — `i18n-check` gates unused locale keys against a shrinking baseline |
| 0.0.342 | **done** — `netlist::extract` split into four named parts |
| 0.0.343 | **done** — the two IPC-2581 parser handlers split into named steps |
| 0.0.344 | **done** — `inspect testpoints` split into parse, CSV, JSON and table |
| 0.0.345 | **done** — `render pick` split into parse, point and hit report |
| 0.0.346 | **done** — `render edit` split into parse, target, operations and history |
| 0.0.347 | **done** — the ODB++ writer split into matrix, layer and component parts |
| 0.0.348 | **done** — the IPC-2581 writer split into its sections |
| 0.0.349 | **done** — `BoardGpu::new` split into pipelines and scene upload |
| 0.0.350 | **done** — `convert boolean` split into parse, sides, rings and report |
| 0.0.351 | **done** — `net dfm` split into parse, run and report |
| 0.0.352 | **done** — pour spacing split into copper, pour-pair and shared helpers |
| 0.0.353 | **done** — recipe steps split into one function per operation |
| 0.0.354 | **done** — every drill tool has its own Show toggle |
| 0.0.355 | **done** — review debt #51 closed; the remainder is named and deferred |
| 0.0.356 | **done** — DFM acceptance pass on the board-A fixture; #42 closed |
| 0.0.357 | **done** — hidden drill tools are cleared when another board is opened |
| 0.0.358 | **done** — Russian wording pass over the chrome and CAM panels |
| 0.0.359 | **done** — count strings take their Russian plural form |
| 0.0.360 | **done** — the stencil source cards stop showing English in the Russian locale |
| 0.0.362 | **done** — export and print dialogs read like dialogs, not menu items |
| 0.0.363 | **done** — two own rules gain executable cases |
| 0.0.364 | **done** — the pour rule gets the same cases, and its number stops drifting |
| 0.0.365 | **done** — object attributes become visible and checked |
| 0.0.366 | **done** — every cited standard requirement has a case |
| 0.0.367 | **done** — panel and stencil exports get their own folders |
| 0.0.368 | **done** — the Rezonit limits cite the published capability table |
| 0.0.369 | **done** — the panel scene-cache limit is a setting |
| 0.0.370 | **done** — a stencil exports as Gerber, and the dialog remembers the format |
| 0.0.371 | **done** — a saved project reopens its panel |
| 0.0.372 | **done** — a reopened panel opens with its own numbers |
| 0.0.373 | **done** — the panel camera survives the session |
| 0.0.374 | **done** — the report table keeps its header, and apertures invert |
| 0.0.375 | **done** — Info copies a field, and reports count their rows |
| 0.0.376 | **done** — the light theme passes WCAG AA |
| 0.0.377 | **done** — long jobs show progress and can be cancelled |
| 0.0.378 | **done** — reports have a keyboard row cursor and arrow-switched tabs |
| 0.0.379 | **done** — the stencil pattern card uses standard combos for Creation and Shape |
| 0.0.380 | **done** — the import browser remembers its folders and reopens in the last one |
| 0.0.381 | **done** — the export dialog refuses an unwritable destination before the job starts |
| 0.0.382 | **done** — seven floating editors keep their place and size across runs |
| 0.0.383 | **done** — panel handling rules run from the CLI and join the parity corpus |
| 0.0.384 | **done** — test points are written as an IPC-D-356 netlist that reads back |
| 0.0.385 | **done** — the release gate runs the panel handling rules and ships their report |
| 0.0.386 | **done** — the revision diff joins the parity corpus, and layers carry their kind |
| 0.0.387 | **done** — the release carries an assembly drawing with parts, designators and notes |
| 0.0.388 | **done** — an arc carries the circle it was sampled from, as an export hint |
| 0.0.389 | **done** — the writer emits real arcs, and the corpus compares their shape |
| 0.0.390 | **done** — the stencil editor counts its openings, and the English locale is checked for Cyrillic |
| 0.0.391 | **done** — the selection filter gains its type chips |
| 0.0.392 | **done** — the right-click context menu is recorded as not doing, with the reason |
| 0.0.393 | **done** — eight backlog rows stop describing work that shipped |
| 0.0.394 | **done** — picking can be gated by net, with the answers cached per revision |
| 0.0.395 | **done** — Reports opens again, and a dragged layer draws where it is put |
| 0.0.396 | **done** — a drill hit is visible at every zoom, not only up close |
| 0.0.397 | **done** — a double click isolates a layer, and a second one steps back |
| 0.0.398 | **done** — draw trace is reachable from the Tools menu in CAM |
| 0.0.399 | **done** — film compensation is derived from the stackup, per axis, and names what it skips |
| 0.0.400 | **done** — the Etch step opens the film window, which carries the whole spec |
| 0.0.401 | **done** — a release can be compensated before the gate, and the manifest records it |
| 0.0.402 | **done** — a project remembers the compensation it was written with |
| 0.0.403 | **done** — filled regions grow with the copper, corners included |
| 0.0.404 | **done** — holes close and clear features shrink, as the etchant widens them |
| 0.0.405 | **done** — a clear pad shrinks like every other cut, in an aperture of its own |
| 0.0.406 | **done** — a region contour keeps the arcs it was drawn with |
| 0.0.407 | **done** — the arc spans its samples, and the corpus locks a region arc |
| 0.0.408 | **done** — a paste opening grows on every shape the pads use |
| 0.0.409 | **done** — a macro of a circle and its hole is recognised as a donut |
| 0.0.410 | **done** — the reports window fits the screen, filters rows and locates one |
| 0.0.411 | **done** — the reports table lines up with its headers again |
| 0.0.412 | **done** — a coordinate can be typed, and the pointer follows where the system allows |
| 0.0.413 | **done** — a virtual pointer helper moves the cursor where Wayland refuses |
| 0.0.414 | **done** — a typed coordinate centres the view; the helper moves by a displacement |
| 0.0.415 | **done** — the frame budget measured offscreen: five times the headroom on these boards |
| 0.0.416 | **done** — the heavy board measured: 26.3 ms on the 940M, and it is geometry, not fill |
| 0.0.417 | **done** — the frame split: 0.376 ms recording, 25.775 ms on the GPU |
| 0.0.418 | **done** — a quad is four vertices: the heavy board drops from 26.2 to 21.9 ms |
| 0.0.419 | **done** — cutting pour holes is indexed: scene build 76.3 s → 41.0 s |
| 0.0.420 | **done** — pours on four threads, largest first: build 41.0 s → 25.4 s |
| 0.0.421 | **done** — files parse side by side: 4.7 s → 4.0 s, capped by the largest files |
| 0.0.422 | **done** — IPC-2581B `LayerPad` and its layer functions are accepted |
| 0.0.423 | **done** — hole rings follow the drill size: scene build 25.4 s → 15.1 s |
| 0.0.424 | **done** — pours stay solid, drills draw over them: build 15.1 s → 3.8 s |
| 0.0.425 | **done** — IPC-2581 pads outside a layer feature are kept: 0 → 3 023 shapes |
| 0.0.426 | **done** — one board in three formats is held to one box by a test |
| 0.0.427 | **abandoned** — P-CAD ASCII is tokenized into a tree (crate `etcharion-pcad`), ADR 0012 |
| 0.0.428 | **abandoned** — P-CAD pad styles become apertures (1 978 in the real board), ADR 0012 |
| 0.0.429 | **abandoned** — P-CAD layers are read: 11 layers, 2 copper, as in the Gerber set, ADR 0012 |
| 0.0.430 | **abandoned** — P-CAD apertures and vias, with 123 net names on the vias, ADR 0012 |
| 0.0.431 | **abandoned** — a P-CAD design assembles into a board: 11 layers, 528 vias flashed, ADR 0012 |
| 0.0.432 | **abandoned** — P-CAD placements: 312 components, 147 on the bottom, ADR 0012 |
| 0.0.433 | **abandoned** — P-CAD traces: 4 832 segments and 528 vias reach the board, ADR 0012 |
| 0.0.434 | **abandoned** — a P-CAD board opens in the app: 4 832 traces, 1.0 ms a frame, ADR 0012 |
| 0.0.435 | **abandoned** — P-CAD footprints and pours: pads, silk and copper areas in place, ADR 0012 |
| 0.0.436 | **abandoned** — P-CAD pad styles by exact name; placements become components, ADR 0012 |
| 0.0.437 | **done** — cut pads draw under flashes; draw colour dimmed to tell it apart |
| 0.0.438 | **done** — ODB++ square and rounded pads: 244 and 324 lost pads recovered |
| 0.0.439 | **done** — IPC-2581 pads rotate and its drill holes draw |
| 0.0.440 | **abandoned** — the import dialog lists P-CAD ASCII as a supported format, ADR 0012 |
| 0.0.441 | **done** — IPC-2581 pads take their own location, not the component origin |
| 0.0.442 | **done** — `shot` renders a board to an image without a window |
| 0.0.443 | **done** — IPC-2581 drill layers cut the copper above them |
| 0.0.444 | **done** — `shot --only` renders one layer at a time |
| 0.0.445 | **done** — IPC-2581 pours keep the cutouts that open them |
| 0.0.446 | **done** — IPC-2581 pads whose primitive is an outline are read |
| 0.0.447 | **done** — `shot --only` picks a layer by name |
| 0.0.448 | **done** — a pad merged from a pad stack keeps its own geometry |
| 0.0.449 | **done** — pads draw over the traces that reach them |
| 0.0.450 | **done** — a layer draws pads and traces in two hues |
| 0.0.451 | **done** — `shot --bounds` fixes the frame for comparison |
| 0.0.452 | **done** — IPC-2581 traces keep the width of their own descriptor |
| 0.0.453 | **done** — a Gerber clear area cuts the copper drawn before it |
| 0.0.454 | **done** — IPC-2581 arcs are sampled and drawn |
| 0.0.455 | **done** — Gerber mirror, turn, scale and step-and-repeat are applied |
| 0.0.456 | **done** — IPC-2581 curved contour steps become arcs |
| 0.0.457 | **done** — a Gerber macro pad takes part in mirror, turn and scale |
| 0.0.458 | **done** — ODB++ arcs and the hole, ring, ellipse and octagon symbols |
| 0.0.459 | **done** — Gerber image commands and block apertures |
| 0.0.460 | **done** — Gerber incremental coordinates and legacy unit words |
| 0.0.461 | **done** — a routed Excellon arc is stroked as a curve |
| 0.0.462 | **done** — ODB++ attribute lines are read as metadata |
| 0.0.463 | **done** — a self-closing IPC-2581 arc is drawn |
| 0.0.464 | **done** — the four-format test compares copper, not the drawing frame |
| 0.0.465 | **done** — ODB++ thermal and triangle symbols, and text features |
| 0.0.466 | **done** — Gerber reads the deprecated image offset and the layer name |
| 0.0.467 | **done** — a macro that draws one ring becomes an outline aperture |
| 0.0.468 | **done** — ODB++ text draws with the job’s own font |
| 0.0.469 | **abandoned** — a P-CAD ASCII measure is read with its unit, ADR 0012 |
| 0.0.470 | **abandoned** — P-CAD builds its drill, mask and paste layers, ADR 0012 |
| 0.0.471 | **abandoned** — P-CAD turns pads with their part and reads the pour outlines, ADR 0012 |
| 0.0.472 | **abandoned** — a P-CAD pour is filled with clearance, ADR 0012 |
| 0.0.473 | **abandoned** — a P-CAD pour outline is no longer copper on its own, ADR 0012 |
| 0.0.474 | **abandoned** — a P-CAD pad turns with its own rotation and reads RndRect, ADR 0012 |
| 0.0.475 | **abandoned** — a flipped P-CAD placement draws on the other side, ADR 0012 |
| 0.0.476 | **abandoned** — P-CAD text and reference designators are drawn, ADR 0012 |
| 0.0.477 | **abandoned** — P-CAD text keeps its angle, mirror and justification, ADR 0012 |
| 0.0.478 | **done** — the import conventions have a shared home and a checklist |
| 0.0.479 | **done** — the working readers are audited against the checklist |
| 0.0.480 | **done** — a Gerber clear area over a trace is counted |
| 0.0.481 | **abandoned** — a calibration tool for P-CAD text, and the angle rule it found, ADR 0012 |
| 0.0.482 | **abandoned** — P-CAD reports what it could not model, ADR 0012 |
| 0.0.483 | **done** — an import can add to the open board |
| 0.0.484 | **done** — a merged layer is tinted, and `shot --add` renders a merge |
| 0.0.485 | **done** — the import box sits at the end of the row |
| 0.0.486 | **done** — the add box leads the import row |
| 0.0.487 | **done** — a footprint text turns with its part, and the listing tells captions apart |
| 0.0.488 | **done** — a designator’s angle is stated against the board |
| 0.0.489 | **done** — photographs of the made board sort the export from the reader |
| 0.0.490 | **done** — the stroke font steps 0.875 heights, so a caption fits its frame |
| 0.0.491 | **abandoned** — the P-CAD original is the file to read, and `pcad.md` says why, ADR 0012 |
| 0.0.492 | **done** — a layer counts flashes, draws, arcs and regions like a report |
| 0.0.493 | **done** — a drill drawing is a picture, not drill data |
| 0.0.494 | **done** — a rounded-rectangle pad is read and tested |
| 0.0.495 | **done** — a glyph steps by its own width, not a cell |
| 0.0.496 | **abandoned** — the step is the one the P-CAD captions measure, ADR 0012 |
| 0.0.497 | **done** — the drawing fits the photograph, and what that can and cannot show |
| 0.0.498 | **done** — a style states a line height; the capitals reach 0.8 of it |
| 0.0.499 | **done** — the glyphs are drawn as a face, and the step is monospaced |
| 0.0.500 | **done** — a designator’s offset is stored already turned |
| 0.0.501 | **done** — the graphics variant the placement names decides |
| 0.0.502 | **done** — a footprint’s arcs are read and drawn |
| 0.0.503 | **done** — a glyph is measured from an export |
| 0.0.504 | **done** — the face is measured, not drawn |
| 0.0.505 | **done** — a character steps less than its ink is tall |
| 0.0.506 | **done** — a footprint’s rounded ends are drawn |
| 0.0.507 | **done** — a line’s cap is its tallest character |
| 0.0.508 | **done** — the glyph file reads back as it was written |
| 0.0.509 | **done** — a style names a face |
| 0.0.510 | **done** — every line is measured on its own |
| 0.0.511 | **done** — a line is cut where its ink stops |
| 0.0.512 | **done** — a string is never printed upside down |
| 0.0.513 | **done** — five characters drawn by hand |
| 0.0.514 | **done** — the walls that would not be cut are traced |
| 0.0.515 | **done** — the polarity mark is drawn |
| 0.0.516 | **done** — the six is drawn whole |
| 0.0.517 | **done** — the D, the N and the U are drawn whole |
| 0.0.518 | **done** — a designator is placed by its pen box |
| 0.0.519 | **done** — a caption hangs from the box it states |
| 0.0.520 | **done** — a footprint string keeps its own box and pen |
| 0.0.521 | **done** — the benchmark measures the view the window shows |
| 0.0.522 | **done** — a caption's lower case is proportional |
| 0.0.523 | **done** — the edge of a trace is half a pixel |
| 0.0.524 | **done** — the wider edge comes back |
| 0.0.525 | **done** — one icon pack and a page that lists it |
| 0.0.526 | **done** — the menu bar carries its icons |
| 0.0.527 | **done** — every menu item carries its icon |
| 0.0.528 | **done** — the icon pack says what it did |
| 0.0.529 | **done** — the menus stop lying about what a row does |
| 0.0.530 | **done** — the text tool names the angle it draws |
| 0.0.531 | **done** — what the review found in the corners |
| 0.0.532 | **done** — an icon with no folder still has a name |
| 0.0.533 | **done** — every row of a menu draws its own picture |
| 0.0.534 | **done** — recognise stops wearing the magnifier |
| 0.0.535 | **done** — a row that opens a list says so |
| 0.0.536 | **done** — the view menu reads as one structure |
| 0.0.537 | **done** — the origins submenu names its six rows |
| 0.0.538 | **done** — recent lists projects, not everything that was opened |
| 0.0.539 | **done** — the status line no longer says it twice |
| 0.0.540 | **done** — tooltips stop blinking while the pointer drifts |
| 0.0.541 | **done** — a chip no longer changes size under the pointer |
| 0.0.542 | **done** — the coords panel reads at a glance |
| 0.0.543 | **done** — the coordinates and the step read as values |
| 0.0.544 | **done** — the coords card reads in one line |
| 0.0.545 | **done** — a mil is a thousandth of an inch |
| 0.0.546 | **done** — the card reads without leaning in |
| 0.0.547 | **done** — panel mode has no ribbon |
| 0.0.548 | **done** — the CAM ribbon is the action row |
| 0.0.549 | **done** — a button border no longer changes its size |
| 0.0.550 | **done** — the menus read their shortcuts from the table |
| 0.0.551 | **done** — the unit a user chose survives a restart |
| 0.0.552 | **done** — the CAM ribbon follows a list the user owns |
| 0.0.553 | **done** — the filter tabs are chips like the rest |
| 0.0.554 | **done** — the russian interface speaks one language |
| 0.0.555 | **done** — the status line names what is selected |
| 0.0.556 | **done** — the export starts where the last one went |
| 0.0.557 | **done** — an inch surface keeps the file units |
| 0.0.558 | **done** — the odb++ header counts what the body writes |
| 0.0.559 | **done** — a routed slot keeps every segment |
| 0.0.560 | **done** — a layer with attributes still names its generator |
| 0.0.561 | **done** — a counter that never counted is gone |
| 0.0.562 | **done** — p-cad leaves the main branch |
| 0.0.563 | **done** — layer bounds read the cached extents |
| 0.0.564 | **done** — a drill file is written in one pass |
| 0.0.565 | **done** — hole spacing asks a tree, not every other hole |
| 0.0.566 | **done** — the tool table counts holes in one pass |
| 0.0.567 | **done** — one number, not a whole nets table |
| 0.0.568 | **done** — a count is one pass, waivers or not |
| 0.0.569 | **done** — frame times are kept in a queue |
| 0.0.570 | **done** — the stencil state leaves the stencil dialog |
| 0.0.571 | **done** — every coordinate goes straight into its buffer |
| 0.0.572 | **done** — a contour looks its arcs up once |
| 0.0.573 | **done** — a block flash borrows its image |
| 0.0.574 | **done** — a hole ring is built once and the query reuses its vectors |
| 0.0.575 | **done** — the mask rule builds an opening once, not twice |
| 0.0.576 | **done** — a layer is rendered when its member is written |
| 0.0.577 | **done** — a manifest entry is read once |
| 0.0.578 | **done** — a recognised aperture changes the layer in place |
| 0.0.579 | **done** — one attribute set per run of primitives |
| 0.0.580 | **done** — attribute keys are compared without allocating |
| 0.0.581 | **done** — a diff key borrows the geometry it compares |
| 0.0.582 | **done** — the checklist search reads text built with its report |
| 0.0.583 | **done** — a layer row carries its own search text |
| 0.0.584 | **done** — a point run folds to a box one way |
| 0.0.585 | **done** — one way to lay an object's rings on the board |
| 0.0.586 | **done** — one allocator for the next free D-code |
| 0.0.587 | **done** — undo and redo replay a commit one way |
| 0.0.588 | **done** — delete and mirror are their plural forms |
| 0.0.589 | **done** — one growth function for stencil and film |
| 0.0.590 | **done** — the drill rules walk one hole iterator |
| 0.0.591 | **done** — the CLI builds a loaded board one way |
| 0.0.592 | **done** — the dead millimetre type is gone |
| 0.0.593 | **done** — the interface asks the units pair for millimetres |
| 0.0.594 | **done** — the parsers read and write lengths through one pair |
| 0.0.595 | **done** — the core crates take their millimetres from one pair |
| 0.0.596 | **done** — doc comments in the loader sit on the item they describe |
| 0.0.597 | **done** — the Gerber writer is split by concern |
| 0.0.598 | **done** — the inspect and render commands are split by output |
| 0.0.599 | **done** — the export cards and the file tests are their own files |
| 0.0.600 | **done** — the functions at the size limit are split into helpers |
| 0.0.601 | **done** — the shell's fields are grouped by the surface that reads them |
| 0.0.602 | **done** — the row tooltips are formatted once instead of once per row |
| 0.0.603 | **done** — an object's geometry is copied and written back in one place |
| 0.0.604 | **done** — the DFM rule tests are a file per rule family |
| 0.0.605 | **done** — the legacy corpus runner is a file per job |
| 0.0.606 | **done** — the ODB++ writer is a sibling of the reader |
| 0.0.607 | **done** — the canvas keeps picking and painting apart |
| 0.0.608 | **done** — the Gerber parser is split by concern |
| 0.0.609 | **done** — the panel settings and the panel result are separate files |
| 0.0.610 | **done** — the board pass keeps its buffers and its uploads apart |
| 0.0.611 | **done** — the history replay is a sibling of the edit commands |
| 0.0.612 | **done** — the edit tests are a file per operation |
| 0.0.613 | **done** — the Excellon header and coordinates are a sibling of the reader |
| 0.0.614 | **done** — the shortcut table is a file of its own |
| 0.0.615 | **done** — the layer type names and guesses are a sibling of the ranks |
| 0.0.616 | **done** — the layer and shape names come from one vocabulary |
| 0.0.617 | **done** — the dialog footers and table headers are drawn in one place |
| 0.0.618 | **done** — the length fields share one millimetre drag value |
| 0.0.619 | **done** — the net cache knows which board it answered for |
| 0.0.620 | **done** — a layer edit refreshes the row the search reads |
| 0.0.621 | **done** — the four dialogs apply with the general key |
| 0.0.622 | **done** — the exit summary counts the board the last rebuild saw |
| 0.0.623 | **done** — undoing a layer move or deletion restores the stack |
| 0.0.624 | **done** — an undone cut restores the region's bounds |
| 0.0.625 | **done** — the shared D-code allocator starts at 10 |
| 0.0.626 | **done** — a rewritten object's holes come from the stack |
| 0.0.627 | **done** — the clear shrink reuses the pass's own buffers |
| 0.0.628 | **done** — element names are borrowed instead of built |
| 0.0.629 | **done** — the pad debug flag is read once per parse |
| 0.0.630 | **done** — the picking guard is asked once |
| 0.0.631 | **done** — the undo snapshot is fetched in one place |
| 0.0.632 | **done** — the segment uploads go through the one buffer helper |
| 0.0.633 | **done** — a new history field defaults in one place |
| 0.0.634 | **done** — the layer search reuses the row's lowercased name |
| 0.0.635 | **done** — the nets table keeps the pin report it prints |
| 0.0.636 | **done** — the checklist folds its findings once per report |
| 0.0.637 | **done** — the aperture list formats its rows once per board |
| 0.0.638 | **done** — the waiver check reads the board's key, not two rebuilt strings |
| 0.0.639 | **done** — three frame and menu fields nothing read are gone, with the smoothing that fed one |
| 0.0.640 | **done** — the panel title's doc comment is back on the panel title, the table-height one deleted |
| 0.0.641 | **done** — the plain dialog footer is one helper, shared by the cut, connect, net and via dialogs |
| 0.0.642 | **done** — every aperture shape is exported: symbols where the format agrees, one contour per outline ring otherwise, and only `Unsupported` is counted |
| 0.0.643 | **done** — the criterion set after the perf queue |
| 0.0.644 | **done** — a board opens fitted, not as a thumbnail; ODB++ writes regions, every polyline segment, arcs with hints, clear flags and zero-width lines; sample round-trips 3407 of 3407 objects |
| 0.0.645 | **done** — a bottom part is a bottom part |
| 0.0.646 | **done** — the parts table names the side |
| 0.0.647 | **done** — a centroid is the middle of the pads |
| 0.0.648 | **done** — a part's frame is the box of its pads; the data dock keeps its width: a long value scrolls in its fixed cell instead of widening the table |
| 0.0.649 | **done** — the datum dialog can take the board's corner; the parts table builds the rows its viewport shows, not all 312 |
| 0.0.650 | **done** — an imported job opens datumed at its outline; a long layer name or net reference scrolls in its column instead of widening the dock |
| 0.0.651 | **done** — a long layer name truncates in its column and the colour swatches keep the row's right edge |
| 0.0.652 | **done** — a pad that misses its pin's flash by a nanometre still frames the part |
| 0.0.653 | **done** — the wheel over a panel scrolls that panel, and a drag ends when its button does |
| 0.0.654 | **done** — one Ctrl+wheel no longer leaves every later notch classified as a zoom: the panels scroll again and the canvas still zooms with Control |
| 0.0.655 | **done** — a pad centred on the pin frames the part, not the 0.45 mm neighbour that happened to contain it |
| 0.0.656 | **done** — a folder import reads numbered CAM350 exports by content, so `drl1`, `GRB_6` and the `.brd` frame become layers |
| 0.0.657 | **done** — the ribbon Origins list stays open while the pointer crosses into it, so a row can be chosen |
| 0.0.658 | **done** — an armed origin names itself in the status line, says a click on the board sets it and that Esc cancels |
| 0.0.659 | **done** — the space-origin cross keeps its size in points at every zoom, with a dark halo so the yellow reads over copper |
| 0.0.661 | **done** — every position on screen is read from the space origin: the Info row, the component position, the Parts table and the readout, while exports and saved projects keep file coordinates |
| 0.0.665 | **done** — a V-cut panel scribes the gap centres and the field boundary on a `V-Cut` layer of kind `Other`; a 2×2 gives 6 lines, and Gerber, ODB++ and `.etchio` keep the name |
| 0.0.666 | **done** — the film growth maths is `film/growth.rs`, and `film.rs` keeps the scale and the job assembly |
| 0.0.667 | **done** — the aperture library file is `library/store.rs`, with the queries and the import report in `library.rs` |
| 0.0.668 | **done** — the layer and its arena are `board/layer.rs`, and `board/mod.rs` keeps the vocabulary and the board stack |
| 0.0.670 | **done** — a tabs panel draws perforated bridges on a `Mouse-bite` layer of kind `Other` above copper; a 2×2 gives 24 tabs and 120 bites, the drill export carries every hit, and `.etchio` keeps both layer names |
| 0.0.671 | **done** — an ODB++ polygon writes as a closed surface and reopens as a region with its ring, while a hinted arc keeps its `A` record and its `Arc` kind; an unhinted arc stays a sampled polyline |
| 0.0.672 | **done** — the `V-Cut` scribe and the `Mouse-bite` drawing take the outline palette colour and open visible, the layer table lists them as `Other`, and DFM clearance stays copper-only |
| 0.0.673 | **done** — a bare `./etcharion-app` prints its banner and opens the interface on an empty scene, with the layer list, the recent files and the open dialog; `view` without a path is the same launch, and an empty board no longer fits placeholder bounds |
| 0.0.675 | **done** — recolouring a layer is one undo step, one in-place scene repaint and one GPU write of that layer's vertices; no geometry, pick index, DFM run or per-board cache is built, because a colour is not geometry |
| 0.0.676 | **done** — a quick part records the one component it appended and its index instead of two copies of the list; 500 parts hold 500 history entries, undo removes only that entry and the pads they were built from keep their record and points |
| 0.0.677 | **done** — `info` and the load summary print `border:` from the outline's centre lines beside the unchanged `bounds:`, `info --json` carries `border_mm`, and `debris --outside-border` groups the objects drawn past that edge with their overshoot; on the 2×2 only the `ScribeRez` traces cross, by 0.090 mm |
| 0.0.678 | **done** — a part drawn at an angle gets a frame turned with its pads: 45° is a diamond, 90° is the 0° frame with width and height swapped, and the crosshair stays on the centroid |
| 0.0.679 | **done** — a diamond pair gets a frame along its pads: the angle comes from the placement, then the pad aperture, then the line through two pads, and the pads' un-rotated size sets the width, so `C247` and `C268` draw a rectangle on the diagonal instead of the upright square around it |
| 0.0.680 | **done** — a part frame is the exact union of its pads, edge to edge at any rotation; the 0.4 mm margin survives only for pins with no aperture behind them (a stored outline still stands in), so two 1 mm pads 2 mm apart give 3 × 1 at 0° and 1 × 3 at 90°, and a 1 mm diamond pair gives the 45° square on its outer vertices |
| 0.0.681 | **done** — the pad aperture answers before a stored outline, and a four-sided polygon is read as its own square (side `diameter / √2`, turned 45°), so `C247`, `C268` and `DA202` draw a rectangle on the diagonal whose corners are the pad vertices instead of the axis-aligned box around the pads; the outline is used exactly only when no pad answered, and the 0.4 mm margin only for pins that are points |
| 0.0.682 | **done** — `parts <path> --frames` (and `--json`) prints every part's reference, centroid and four corners from `ui::part_frame::part_frame`, the function the shell draws with, so a frame is checked as numbers; on `board-A` `C247` and `C268` print 2.70 mm diagonal squares and `DA202` a 5.94 mm upright square because their pads are `Outline` apertures that `PadShape` does not read, not the expected 1.95 × 0.75 rectangles |
| 0.0.683 | **done** — an `Outline` pad answers as the smallest rectangle around its ring, so `C247` and `C268` draw 1.998 × 0.700 bands on the diagonal from their 0.799 × 0.700 pads and `DA202` a 6.30 × 2.30 rectangle along its four pins instead of the stored 5.94 square; polygons are measured at any vertex count and home plates state their box, while a multi-island macro keeps the stored box |
| 0.0.684 | **done** — reports read from the operator's datum and artwork does not: `Origins::read` is the one shift, `positions`, `parts`, `parts --frames` and `centroid_report` use it, and the CSV header names the space origin in absolute mm and the unit; on `project.etchio` `C138` reads 72.050 in all three instead of 82.050 in the CSV, and Gerber and Excellon stay absolute |
| 0.0.685 | **done** — Quick part appends through `SharedBoard::edit_components`, so creating a component leaves the board revision and every per-board cache (nets, aperture rows, checklist, waivers) where they were; on `project.etchio` the 2 376 ms release connectivity extraction is no longer run on Apply, the frame stays at the overlay repaint, and the test pins the unchanged revision while undo still removes only the part |
| 0.0.686 | **done** — `View → Show → Part references` labels every visible part with its designator at its centroid, offset above the crosshair; the toggle is off by default and persisted beside the other Show rows, `Shift+L` flips it, and the labels share `MAX_LABELS`, `LABEL_ZOOM` and the part-side switches with the existing annotations, so an empty reference draws nothing |
| 0.0.687 | **done** — a selected part is deleted with `Delete` / `Backspace` or a right-click on its Parts row, recording one `ComponentEdit::Removed`; undo restores it at the same index with its reference, position, pins and properties, redo removes it again, the flashes, pads and apertures it was built from never enter the step, the board revision does not move, and a stale index is a no-op |
| 0.0.689 | **done** — the Info selected summary ends with the sizes `info` prints: a `Board` row from the outline's centre line and a `Drawing` row from every layer's geometry, the second only when it differs; `Board::drawing_bounds` holds the shared fold and both the CLI and the panel call it, a board without an outline reads as its drawing, an empty board has neither, and the values follow the mm / mil switch; on `project.etchio` the rows read 191.800 × 172.000 and 191.980 × 172.180 mm |
| 0.0.690 | **done** — the Selection Filter's search draws only the active tab instead of stacking Layers, Apertures, Drill, Parts and Nets under five headings; `panels::sections::sections_for` returns one table for every tab with a query and one without, Findings keep their own text, a table emptied by the query says `Nothing matches the search` in its own section, and the footer's parts case counts components instead of layers |
| 0.0.691 | **done** — `Ctrl+F` opens the search and no longer fits the board: the matcher reads the platform command key instead of only the derived `Modifiers::command`, and every modifier a binding does not name blocks it, so bare `F` fits only with no Ctrl, Alt or Super held, `Ctrl+F` fires only `Shortcut::Find`, `Ctrl+Shift+Z` does not fall back to `Undo`, and a held key stops when Ctrl is released |
| 0.0.692 | **done** — a designator, name or angle commit writes one component through `SharedBoard::edit_component` and does not move the board revision, so the frame after leaving a cell extracts no connectivity (28 s debug on a 30 002-object board before, 0.4 µs after); rows are 24 points tall with the editor filling its cell and a 26-point band pitch, and the dock's search row is a full-width click target at the row height |
| 0.0.693 | **done** — a write card hangs at the bottom centre of the stage instead of the window's top-right corner and no longer covers Info selected; `layout::card_rect` keeps it above the hint line, slides it inside a narrow stage and holds a tall card's bottom above the hint, the loading card shares the anchor, and both draw under the panels and windows |
| 0.0.694 | **done** — the Selection Filter's fields centre their line on a 24-point row, and the row of the selected part is a full-height band instead of a one-point line under the header; `text_edit` sets `vertical_align` so the value and the hint share the field's centre line, `row_band` paints the row's own box edge to edge with a one-point accent line, `banded_edit` lets that band show through the designator and name fields, and a click on a row selects its part |
| 0.0.695 | **done** — a part centroid is one number in one document: the Reports table, its CSV Save, `positions` and `parts` read the middle of the pads from the space origin, Save rebuilds a report whose document is not the one in front, an open report follows a project open and a source/panel switch, and the centroid CSV names the datum and `document: source\|panel`; `C142` reads 13.230, 64.580 mm in all four on `board-A` and 45.750, 2.840 mm on `board-B` |
| 0.0.697 | **done** — the pointer is never moved without a gesture: `Shell::goto`, the one warp site behind the Coords fields, arms `Cursor::warp_armed` only on a typed coordinate or a button/wheel since the last load, a project open, a source/panel switch and a new document disarm it, `pointer::should_warp` refuses the first three frames and a target over a panel, `settle_warp` also refuses a pointer outside the window and takes the request away whether it warps or not |
| 0.0.698 | **done** — the first production cycle: a placement program written from this app matched every coordinate |
| 0.0.700 | **done** — `Delete` is the only key that removes a selected object or part; the binding table carries `Delete` alone, the shortcut reference prints it alone, and `Backspace` stays with text fields |
| 0.0.701 | **done** — `Tools → Stages` is gone: the submenu, its row builder, the stage icons and the state string it alone read are removed, and the five stage controls are reached where they already live, in Board, DFM, Panel, Stencil and CAM |
| 0.0.702 | **done** — the `Tables` window is removed with its toolbar tool, palette entry, menu row, open flag and tab state; the data dock's Layers and Apertures tabs are the one place those tables are read |
| 0.0.703 | **done** — `Add 0603 footprint` is removed from the Parts window, the Tools menu, the tool enum and the library handler; the window keeps `New footprint` and its key, and the editor remains the way to author a footprint |
| 0.0.704 | **done** — the empty Info Selected panel drops its `Objects` row and the `Nothing selected` hero card, and opens directly on the layer, findings, netlist, parts, board and drawing summary; the selected-object summary is unchanged |
| 0.0.705 | **done** — top and bottom parts are ordinary layer rows: each carries its kind and visibility dot in the stack, top parts sit immediately above the top copper and bottom parts immediately below the bottom copper, a missing copper edge puts the row at the near end, and the rows still toggle only the overlay and are never written to a file or dragged |
| 0.0.706 | **done** — the part overlay stops rebuilding every frame: frames are cached by board identity, revision and a new `components_epoch` that a component-only edit moves, and culled to the camera's world box by centroid plus frame radius with a 400-frame cap; on `board-A` (212 parts) a frame goes from 212 frames and 20.1 ms per call to 0 frames built and 0.04 ms at fit zoom, 0.01 ms at high zoom |
| 0.0.707 | **done** — the Drill tab stops walking the drill file twice per frame: `DrillRows` keeps the tool rows keyed by board identity and revision, so a redraw is a key comparison and an `Arc` clone; on a synthetic 100 000-hole file a call goes from 33.3 ms to below the 0.001 ms timer resolution, with the table and the footer sharing one build |
| 0.0.708 | **done** — the pad stack stops asking the pick index about every hole on every frame: `PadOutlines` caches the rings per hole, keyed by board identity, revision and the visible-layer flags, so a redraw reads a map; on a synthetic board of 300 holes a cold pass of 18.8 ms becomes 0.11 ms warm, and the cache is capped at 4096 holes |
| 0.0.709 | **done** — the DFM severity counts stop walking the findings on every frame: `FindingCounts` keeps the three numbers keyed by the report epoch and the number of waived findings, so the panel, the run button, the footer and the badge read a cached answer; on a synthetic report of 5000 findings twelve calls go from 1.544 ms to 0.00039 ms |
| 0.0.710 | **done** — Info Selected drops the collapsible `Object` block and its D-code dropdown and `Negative (clear)` checkbox, because aperture codes and polarity are edited in the aperture editor, which can rewrite every object with a code; the summary rows above it are unchanged |
| 0.0.711 | **done** — the empty Info Selected panel stops walking the board on every frame: `BoardSizes` keeps the outline box and the drawing box keyed by board identity and revision, so a pan or a zoom formats two rows from stored boxes; on `board-A` the panel goes from 4.63 ms to 0.16 ms of a release frame and the frame from 33.65 ms to 28.09 ms at the working zoom, 49.91 ms to 34.80 ms at fit |
| 0.0.712 | **done** — the view state survives a restart: the D-code label switch, grid and object snapping and the grid step move from `Shell` into `Layout`, layer visibility is kept by name in `layout.layer_visibility`, every one of them is written with a serde default so an old `layout.json` still opens, and a fresh config still starts with labels off, both snaps on at 1.000 mm and the layer kinds' own defaults |
| 0.0.713 | **done** — the View menu is four titled groups instead of one flat run: `VIEW_MENU` lists every row under Chrome (ribbon width and density, HUD, V-Sync, compositing, stackup, workspaces, reset layout), Annotations (D-codes, net names, pin numbers, part references, centroids, padstack), Parts (top and bottom) and Camera (3D view, zoom anchor, input profile); the Show submenu is flattened into its group, no action, label, shortcut or state changed, and a test holds the action set |
| 0.0.714 | **done** — Select, Pan and Measure name themselves in the status line, with the click, the box or drag, the points collected and the way out; `stage_hint` maps the armed `ToolMode` and its count to one key, and Esc leaves the Pan and Measure tools |
| 0.0.715 | **done** — the draw commands gain circle, ellipse and arc: `add_circle` and `add_ellipse` store a stroked `Polygon` sampled by the shared model ring helpers (64 points for a circle, the same count scaled by the axis ratio for an ellipse), `add_arc` takes three points on the curve and stores an `Arc` with its `ArcSpec`; each is one commit, redo keeps the hint, and a Gerber round trip returns the contour as its sides and the arc as an arc within a micrometre |
| 0.0.716 | **done** — the interface arms Add circle (centre then rim), Add ellipse (centre then a point on each axis) and Add arc (start, end, then a point on the curve) beside the other draw tools: left clicks collect, the right button confirms a complete gesture only, Esc cancels the whole gesture, and the status line carries the layer, width, click, count and both ways out; the live preview uses the same model samplers as the commit, and the menu reuses the existing icons |
| 0.0.717 | **done** — one gesture has one effect: a pinch zooms and drops the drag and the scroll reported beside it, a two-finger scroll or a wheel notch pans once, and a drag pans only when nothing came with it; `Reaction` is `None | Pan | Zoom` instead of a pan/zoom pair, so a frame cannot carry both, the canvas applies the one effect in one place, and the 3D orbit follows the same order |
| 0.0.718 | **done** — no warp is sent while the pointer is over an interface layer or outside the stage: `Shell::goto` only leaves the request, `settle_warp` sends `ViewportCommand::CursorPosition` (or the Wayland helper) after `pointer::should_warp` sees an armed gesture, a target on the canvas, the pointer inside `FrameState::fit_target` and the layer under it on the background rather than on a panel, dock or window; the Coords readout stops following the pointer while a field is being edited |
| 0.0.719 | **done** — no archive can write outside its destination or exhaust the disk: the ODB++ job (zip and gzipped tar), the `.etchio` project and the aperture pack check every name component by component (no `..`, root, drive letter, colon, NUL or empty name), refuse symlink, hard-link and special entries, and cap an archive at 4 096 entries, 256 MiB per entry, 1 GiB in total and 200:1 decompression; duplicate names resolve as last wins, and the read-only project and aperture paths use the same budgets |
| 0.0.720 | **done** — a floating window keeps the pointer from the splitters: `pointer::splitter_may_drag` lets a divider take the pointer only over its own layer, or over a layer under it once a drag holds it, and drops a drag that crosses a window; every floating window sits on the foreground order (`widgets::window_above_chrome`) so the layer stack sees it, while the accent line and the resize cursor follow the same rule |
| 0.0.721 | **done** — every home plate shapes only its right edge: `HomePlateVariant::cut_limit` gives the point variants the full width, the flat the shorter side and the notches one nanometre less, the rounded point and notch use an arc of `cut / 2` capped at half the height, the ring is cleaned of repeated and collinear vertices, and the editor's cut field clamps to the same limit with a visible reason when a variant or a size change moves it |
| 0.0.722 | **done** — a selected part keeps the Info layout of an object: `info_rows` builds a part and a region as the same ten rows (Type, At, Net, Layer, Side, Reference, Value, Footprint, Rotation, Pins) in the same order, the hero card, side chip and grid are removed, and the `Pins` row opens the pin list in the same row style with the selected pin banded and its net editor below |
| 0.0.723 | **done** — the aperture preview fills a concave home plate: the window ear-clips each ring into triangles instead of passing it to `Shape::convex_polygon`, so the notch stays empty while the outline still draws the model's points and order |
| 0.0.724 | **done** — a home plate clamps and rounds every cut: the editor clamps on load, typing, size and variant change to `HomePlateVariant::cut_limit` with a localised reason, the rounded point is a body of `width - cut` with a convex cap of `min(cut, height) / 2` tangent to its slanted edges, the rounded notch cuts the same cap through `-π` so it never crosses, and the sweep over five variants, six cuts, a square and a tall aperture at 0° and 90° keeps every ring simple, counter-clockwise and inside `width × height` |
| 0.0.725 | **done** — a home plate rounds the corners of its outer edge: `ApertureShape::HomePlate` carries `corner_radius` (zero in every old payload and constructor), `HomePlateVariant::corner_limit` keeps `2 * radius <= width - cut` and `2 * radius <= height`, each corner is sampled with `CORNER_STEPS`, the editor's `Corner` field clamps on load, typing, size and variant change with a localised reason, and the Gerber outline macro carries the arcs through a round trip within a micrometre |
| 0.0.726 | **done** — a home plate rounds every convex vertex: the finished ring is passed through one corner-rounding step that replaces each convex vertex whose two edges carry `2 * radius` with a tangent arc of `CORNER_STEPS` samples, keeps a concave notch sharp, and leaves a tight vertex sharp when the tangent offset or a neighbouring arc would not fit; the field limit is `min(width, height) / 2` for every variant, the sweep over five variants, six cuts, four radii, a square, a tall and a wide aperture at 0° and 90° keeps every ring simple, counter-clockwise and inside `width × height`, Radius inverted at 0.70 × 0.80 / 0.22 / 0.17 rounds four corners, zero radius returns the old ring, and the Gerber macro round trip stays within a micrometre |
| 0.0.727 | **done** — a rounded home plate previews without spikes: the aperture preview fills each ring as one `egui::Mesh` instead of a `convex_polygon` per ear, because epaint feathers every corner along a miter normal that grows as `1 / sin²(θ/2)` and a sliver ear at the rounded notch of 0.75 × 0.65 mm / cut 0.26 / corner 0.176 / rotation -90° sheared the fill thousands of pixels outside the plate; two arcs whose tangent offsets exactly fill an edge both stay sharp so the ring never repeats a vertex, the reproduction asserts the ring stays inside its own box with edges shorter than the diagonal, and the preview tests tessellate the fill inside the ring and keep every outline edge within the diagonal |
| 0.0.728 | **done** — a D-pack pad takes a corner radius: `ApertureShape::DPack` carries `corner` (zero in every old payload and constructor), each pad's four corners are replaced by arcs sampled with `CORNER_STEPS`, `ApertureShape::dpack_corner_limit` keeps `2 * corner <= min(width, height)` and a pad with no room stays sharp, the editor's `Corner` row in the D-Pack section clamps on load, typing and size change with a localised reason, the sweep over five pad sizes, three gaps, two grids, three radii and 0°/90°/-45° keeps every pad simple and counter-clockwise, and the Gerber outline macro round trip stays within a micrometre |
| 0.0.729 | **done** — the aperture rail keeps its values out of the scrollbar: the scrolling left column sets its content width to the available width minus the bar (its width plus the inner margin when floating, `allocated_width` when solid), a width below the bar clamps to zero, the fixed `RAIL` allocation keeps the preview column from shifting when the bar appears, the label column keeps every field row aligned, and a kittest asserts that a right-aligned value ends at least one bar width inside the rail |
| 0.0.730 | **done** — a parts row is a full layer-stack row: it draws the same visibility dot, grip, type/side cell, name, object count and two colour swatches as a layer row, its colours come from `LayerColors::PARTS` (the neutral mechanical set, one stored set per side) with the frame in `draw` and the crosshair in `flash`, and it moves by the same drag: `move_row` removes and reinserts any stack row, a layer becomes one `move_layer`, and the overlay's position is kept as a count of board layers in `layout.parts_order` so it survives a restart without becoming file data and the header still counts board layers only |
| 0.0.731 | **done** — one bounded reader for every JSON document: `etcharion_model::json` refuses a file above 1 MiB by its metadata size before reading it and a document nesting deeper than 64 `{`/`[` levels outside string literals before `serde_json` sees it, and every reader (layout, workspaces, recipes, profiles, waivers, aperture library, automation recipe, project manifest and side-car, glyph tables, CLI library import) uses it; each keeps its previous default for a missing file |
| 0.0.732 | **done** — a parsed value must still be usable: a DFM profile rejects a negative length with its key and value while a zero limit stays legal as the documented "check off", a waiver rejects a `NaN` or beyond-`Nm` position, the layout rejects an `origin_mm` that no longer fits the nanometre range, a stencil recipe rejects a non-finite millimetre value, and an aperture payload rejects a negative size; the documented radius clamps are unchanged |
| 0.0.733 | **done** — the shortcut reference reads as a table instead of a paragraph: `shortcuts::reference` builds the groups from `BINDINGS` in table order, the window repeats each group heading above its rows, the action takes a fixed left column and every current key hangs on the right edge in its own monospace plate, and the window stays resizable with the same remembered rectangle and `Esc` close |
| 0.0.734 | **done** — the shortcut reference searches and repairs itself: `shortcuts::reference` filters by the localised action name or by a current/default key, each row carries the current and default key plates, a rebound row names its default muted and offers its own reset, a duplicated chord marks both actions in the warning colour with a one-line partner note, `Reset all` clears the override map, and an override equal to the table no longer counts as a change |
| 0.0.735 | **done** — the icon pack is one archive, replaced as a whole: `icons.zip` holds `manifest.json` and one `icons/<key>.svg` per key, `etcharion_project::Archive` reads it through the 0.0.719 entry guard, `resvg` rasterises each drawing once into a texture cache, an unknown key or a refused drawing keeps the built-in artwork, and Preferences imports or removes the pack with its name and version, in the same frame and without a restart |
| 0.0.736 | **done** — the shortcut reference is a real two-column table: `shortcuts::RowColumns` fixes the action edge and a 140-point key column from the row width, actions start at one x and every plate's right edge ends at one x, `shortcuts::table_lines` makes each group header a row of the list (the first group included) in the tertiary colour over a rule, search and reset stay above the one scroll area, and opening the window resets a remembered scroll offset so the first header is on top |
| 0.0.737 | **done** — every edit command arms before it reads the board: `commands::route` turns Copy, Rotate, Mirror X/Y, Delete, Draw flash, Oversize, Align, Quick part, Connect, Net, Via and Cut into a waiting command with an empty collection, whatever was selected when the command was chosen; `arm_pending` drops the selection and `multi_selection`, the status line names the command and the right button confirms, and a wrong count or object kind is refused with its reason instead of applying to a stale pick |
| 0.0.738 | **done** — the Tools menu holds commands only and the settings moved to a tool-options strip: the bare width row and the Polygon width/basic/contour submenu are gone, `Add polygon` arms the flow the strip remembers, and while a draw or measure tool is armed the strip shows the layer's apertures (code, glyph, size; a trace keeps the chosen D-code), a unit-aware width field with its implied shape and two recent-width presets, the polygon flow with its segment count and the arc's three-point mode; widths per tool, chosen apertures, the polygon flow and the presets round-trip through `layout.json`, and `Layout::strip_band` adds the strip's height to the stage so no tool armed means no band and arming one does not resize the canvas |
| 0.0.739 | **done** — the View menu folds Chrome, Annotations and Camera behind `SubMenuButton` rows that open to the side and keep the pointer path into the list, while Parts stays inline: its two switches fit without a submenu, and folding them would add a click and hide both checked states; each submenu keeps its group's rows, order, marks and shortcuts, and the list test now checks the actions of every group and the top-level row count |
| 0.0.740 | **done** — every draw tool owns its click from arming to the ops call: a shared `draw` module resolves the active or picked layer (copper for a trace), clamps the strip's remembered width to a finite positive value, drops a D-code the layer does not own and commits the trace, polygon, arc or Draw to flash; arming a tool leaves the others and clears a waiting command, a command leaves any armed tool, and the right button confirms the draw gesture before `pending`, so Add polygon no longer hands its confirm to a command left over from `8cf1c64` |
| 0.0.741 | **done** — Delete marks and deletes both ways: the Delete tool refuses no object kind (flash, trace, arc, polygon, region, text) on any visible layer, arming a command leaves Add flash, Add text, Cut and an origin pick so the mark reaches the board, the right button deletes every mark in one `delete_many` commit across layers from the picks as marked (not re-filtered), then clears the marks and rebuilds the bounds, while the Delete key acts at once on the object selection, falls back to a selected part only when no object is highlighted, and does nothing when neither is; a focused text field still keeps Delete and Backspace |
| 0.0.742 | **done** — a rubber band lands again and a waiting command can be fed by it: `drop_orphan_drag` no longer reads the release frame as an orphaned gesture (egui reports a released button as no longer down, so `drag_stopped` never reached `select_drag` or the move tool), a box drawn with a command armed collects every object inside it whose kind the command accepts into the same `selection`/`multi_selection` pair a click fills and the status count follows, a box that catches nothing leaves the set and the message alone, Ctrl+drag still adds and a box under the plain Select tool still replaces the selection, and the right button applies everything collected in one undo step |
| 0.0.743 | **done** — Add flash gets the tool-options strip: `StripTool::Flash` shows the armed layer's apertures as a picker with code, glyph and size and choosing one sets the code the click places, while the same row builds a new aperture in place from circle/rectangle/obround/polygon chips, one or two size fields in the current unit and `Add to layer`, which allocates through `Layer::alloc_aperture` and selects the code; the chosen code and the draft shape and sizes round-trip through `layout.json`, a code the layer no longer owns falls back to "new aperture" with the reason in the status line, and no flash tool means no strip and no band |
| 0.0.744 | **done** — the tool-options strip is a fixed band: `layout::strip_span` returns the strip's x and width from the screen, the cap and the margin, so the area is exactly `cap` wide and starts at `screen.center().x - cap / 2` no matter how wide its row is, while a screen narrower than the cap clamps to the screen less the standard margin on both sides; the row scrolls inside that width with its bar hidden instead of growing the area and dragging the centre right, the frame fills the band, and the height and the stage's reserved band are unchanged |
| 0.0.745 | **done** — the tool-options strip is as wide as its row: `tool_strip::needed_width` sums what a tool draws (name, aperture picker, shape chips, size fields, buttons and the standard gaps) from character counts at the size each is rendered, `draw_tool_strip` takes `needed_width(tool).max(layout.strip_min_w).min(screen.width() - 2 * margin)` and `strip_span` centres that width, so `Add to layer` and the flash text are visible instead of clipped by the ribbon; `strip_min_w` defaults to 360 and round-trips, the row scrolls only when the screen is narrower than its content, and the height and band are untouched |
| 0.0.746 | **done** — the tool-options strip sizes itself from the drawn row: `draw_tool_strip` draws the row in the band, reads the scroll content's own `min_rect` width before the band pads it, and stores it with the tool as `strip_measured_w`; the next frame asks `layout::next_strip_width` for the measurement clamped to `strip_min_w` and to the screen less both margins, `needed_width` stays only as the floor of a tool's first frame, a shrinking row is damped to two points a frame, a tool change resets to the estimate, and a screen narrower than the content keeps the hidden bar |
| 0.0.747 | **done** — the camera HUD anchors to the stage instead of the window: `paint_hud` takes `ShellFrame::fit_target`, the rectangle `Layout::visible_rect_with` leaves under the ribbon and the tool-options strip, and `layout::hud_rect` places the 330 by 76 box at the stage top-left plus `CHROME_GAP`; the box shrinks to the stage and is clamped inside it, so arming a tool no longer draws the strip over the HUD, and three tests pin the normal corner, a narrow stage and a short stage |
| 0.0.748 | **done** — the camera HUD reports its frame time: `paint_hud` draws a fourth line, `frame 12.4 ms (81 fps)`, from `FrameState::frame_median`, the median of the newest 60 samples in `frame_times` with the two middle samples averaged on an even count and fps as `1000 / median`, sorting a fixed buffer so nothing is allocated per frame; fewer than three samples, at startup or after a load clears the deque, print `frame —`, and the line is recomputed once per frame while the HUD paints without asking for a repaint; `layout::HUD_SIZE` grows one 12-point line to 330 by 88, its three tests read the constant, and a fourth pins the growth |
| 0.0.749 | **done** — the tool-options strip follows its measured row at once: `STRIP_SHRINK_STEP` and its per-frame damping are gone, `next_strip_width` applies a measurement that differs from the drawn width by more than `STRIP_HYSTERESIS` (2 points) whole in either direction, a smaller difference keeps the drawn width so a relayout cannot flicker the band, a tool change still starts from `max(strip_min_w, needed_width(tool))` with no transition, and the result stays clamped to one point and to the screen less both margins; neither the strip's area nor its frame animates and the strip asks for no repaint of its own, so a shrink from the flash row to the measure row lands in one frame instead of hundreds |
| 0.0.750 | **done** — Preferences is six topics laid out like Help: `windows/topic_window.rs` holds the shared 170-point topic list, 11.5-point selectable button, muted 8.5-point subheading and self-scrolling pane, so Preferences and Help open with one list geometry, one selected-row treatment and one pane padding; `preferences/mod.rs` keeps `PrefTopic` — Appearance, Interface, Editing, Tools, Files and Performance — with one body file each, the chosen page saved by index in `layout.preferences_topic`, a search that filters the topics and highlights matching rows, and 24-point rows with a fixed 148-point label column; no control, key or effect changed, the icon pack lives in Appearance, and the table test plus a comparison against the old window's key list hold every setting in exactly one topic |
| 0.0.751 | **done** — Preferences stops sizing itself from its content: the window opens with `default_size([620, 520])`, `min_size([520, 360])` and `resizable(true)`, the pure `preferences_window_size` keeps a remembered rectangle above the minimum and inside the screen and returns the default when none is saved, and the topic list and settings pane scroll in a fixed `preferences_pane_height` computed from that size instead of `ui.available_height()`; a topic switch or a search now scrolls the page and cannot grow, shrink or stretch the frame, while Help keeps the size and behaviour it had |
| 0.0.752 | **done** — a saved Preferences rectangle no longer overrides the fixed size: a rect is kept only when both sides are inside `520 × 360` … `900 × 720` and the screen, an oversized or undersized one is clamped and centred (`preferences_window_rect`), nothing remembered centres the default `620 × 520`, the pane height comes from the produced rect so the first frame is right, and the clamped rect is written back so the next run opens at the same size and centre |
| 0.0.753 | **done** — Preferences and Help share one window metric: `windows/topic_window.rs` owns the 860 × 520 default, the 520 × 360 … 900 × 720 bounds, the remembered-rect rule with an 8-point snap to the default, the shared pane height, the 170-point list, the search field, the page heading and divider, the group caption, the sub-heading and the grouped row list; Preferences gains Look / Behaviour / System captions without reordering its saved topics, so both windows open at the same outer size with the same left column, search row and pane top and bottom, while `Reports`, `Shortcuts`, `Datum` and `Quick part` are recorded as content-sized follow-ups |
| 0.0.754 | **done** — egui restored the window rectangle from its own memory by `Id`, so `default_rect` was ignored and the old 1037-point frame came back; Preferences and Help now force `fixed_pos` and `fixed_size` on the one frame the window opens, using `preferences_open_rect` / `topic_window_rect` clamped to `520 × 360` … `900 × 720` and the screen with the 8-point snap to `860 × 520`, then drop the forcing so dragging and the saved rect behave normally |
| 0.0.755 | **done** — the topic windows converge instead of forcing once: `RectForce` compares the rect egui reported after `show` with the target and forces again while width or outer height differs by more than 2 points, learns the title-bar chrome so the saved rect is the outer one, and stops forcing once it matches so a user resize stays; both windows also bound their content with `topic_content_height` min and max so `auto_shrink` cannot ask to grow, and a kittest starts from a 900-point remembered frame and reaches 520 within two points in three frames |
| 0.0.756 | **done** — the topic windows save the rect they are meant to have: `saved_rect` writes the clamped target from `preferences_open_rect` / `topic_window_rect`, the reported rect is only the convergence check, and after convergence a different outer rect is treated as a user resize and canonicalised before saving, so `windows.preferences` stays 860 × 520 instead of egui's 931 × 759 |
| 0.0.757 | **done** — the startup pointer jump came from `any_down` arming the warp while the launch button was still held; `pointer::arms_warp` now accepts only a press event or a wheel notch after the warm-up frames, a coordinate field that really changes arms explicitly, and `goto` leaves a pending request only when the warp is armed, so no startup or load-time coordinate change can move the pointer |
| 0.0.759 | **done** — a fit lands in the stage instead of the window: the camera draws around the canvas centre while the fit took its scale from the stage, so the offset between the two slid part of the board under the ribbon and the side panels; `canvas::camera_after_fit` keeps the stage's scale and moves the centre by the canvas-to-stage offset in world millimetres with the y axis flipped, `fit` passes the stage and `fit_window` the whole window as both canvas and target, and a test maps the four corners of a board into a 60-left, 100-top inset stage, pins the equal margins and shows the old centre lands under the top bar |
| 0.0.760 | **done** — a hostile coordinate saturates and a hostile count is refused: the panic sweep of `gerber`, `excellon`, `odbpp`, `ipc2581`, `project` and `model` found additions and subtractions on file-supplied `i64` coordinates that aborted a debug build (arc centres, incremental steps, image offsets, block replays, repeats, routed arcs and the shared arc sampler, plus `BBox` spans), now saturating, and counts that became allocations (macro vertices, polygon apertures, step-and-repeat copies, Excellon format digits, ODB++ D-codes and symbol sides), now capped and named in an error |
| 0.0.761 | **done** — the readers meet the files designed to break them: an empty Gerber, Excellon and project archive, a truncated Gerber header, an Excellon header and project archive, coordinates before any unit declaration, a flash and a hit at `i64::MIN`, an ODB++ symbol with a negative side, a manifest nested a thousand deep and the already-refused absolute zip entry; each asserts the error its reader owns or, for the two lenient format readers, the surviving geometry and no panic |
| 0.0.762 | **done** — fuzz targets for ODB++, IPC-2581 and the project archive join `gerber` and `excellon`: the IPC-2581 one parses the text directly, the two path-based readers go through a per-process scratch file, all five keep "no panic, no hang" as the property, and the existing `fuzz` CI job runs each for 50 000 inputs |
| 0.0.763 | **done** — every reader's declared maximum is written in `docs/formats/limits.md` with the error above it and the constant or function that enforces it, linked from all five format documents; the audit turned an Excellon `R#` clamp into `ExcellonError::Limit`, so a repeat above 1 024 is refused with its count instead of silently cut |
| 0.0.764 | **done** — the Parts search stops reformatting every component on every frame: `PartSearch` keeps the lowercased `reference value footprint` spells and the matching rows keyed by board identity, revision, component epoch and the lowercased needle, so a redraw is an `Arc` clone and a component edit, an undo or a keystroke rebuilds once; on a synthetic 10 000-part board the walk goes from 4.503 ms per frame to 0.00007 ms warm, with the cold build at 5.196 ms |
| 0.0.765 | **done** — the Parts window virtualizes its list: `panels::list_band` applies the dock's `visible_rows` rule to the window's own row pitch and the body draws that band with two spacers, so a 10 000-part board lays out 29 rows and formats 29 labels instead of 10 000, going from 1.244 ms of labels per frame to 0.00349 ms with labels, order and selection unchanged |
| 0.0.766 | **done** — board labels stop copying their text: `PinLabel` and `PartLabel` carry `&str` borrowed from the board's pins and components, so a frame with both 400-label caps full measures 0.070 ms instead of 0.356 ms and makes no string clone, with positions, cap, pin/net split and draw order unchanged |
| 0.0.767 | **done** — the aperture row build stops scanning a layer's aperture list per code: `LayerRow::apertures` is the `BTreeMap<u32, usize>` `for_layer` already counts, so one layer with 4 000 D-codes builds in 15.481 ms instead of 76.933 ms, with rows, labels, counts and order unchanged |
| 0.0.768 | **done** — the Stencil override list stops rebuilding every frame: `StencilApertures` keys the `(layer, code, name)` rows by board identity and revision and the body asks for them only when the header is open, so two copper layers with 4 000 codes go from 1.752 ms and 8 000 name clones per frame to 0.00005 ms warm, with the 1.492 ms build once per board edit |
| 0.0.769 | **done** — `visible_flags` is measured and left alone: three calls on the working project's 11 layers cost 0.00248 ms per frame, 0.015% of a 60 fps budget, so a vector kept in the frame state would need invalidation on every visibility write, mode switch and load for less than that; the measurement stays as an ignored test |
| 0.0.770 | **done** — the four content-sized windows open at one size: `windows/stable_window.rs` holds the `WindowSize` rule (default, minimum, maximum, remembered rect clamped and snapped, the frame forced until it converges) and saves the clamped target instead of egui's rect, so Reports is 760 × 520 in 600 × 380 … 1100 × 780, Shortcuts 470 × 540 in 380 × 340 … 760 × 820, Datum 400 × 320 in 340 × 260 … 560 × 480 and Quick part 392 × 260 in 360 × 220 … 520 × 420, with each body bounded and the warning drawn in the form's own frame |
| 0.0.771 | **done** — the ribbon is one arrangement for every mode: `ribbon::RibbonAction` is the union of CAM, DFM, Panel and Stencil commands with one stored `ribbon_order` and `ribbon_hidden`, `ribbon::actions_for(layout, mode)` is the one function each row calls and it skips a command the mode lacks without changing the stored lists, Preferences -> Tools edits the union, a ribbon right-click opens that page or resets both lists, Panel mode draws the shared row again, and tests pin the shared order, the skipped command, a hidden entry through a mode switch and a JSON restart, and the Preferences list against the union |
| 0.0.772 | **done** — the Stackup window stops invalidating the board: the row grid took `&mut` on `SharedBoard`, which moved `revision()` and rebuilt the nets, the sizes, the drill and aperture rows and every other per-board cache on every frame it was open (one bump measured 1 230 ms of net extraction + 8.6 ms of sizes on a synthetic 38 060-object board), so rows now draw from a `StackupView` draft and write through `SharedBoard::edit_stackup` without a revision move, the preview slabs, labels, issues and copper list are cached by board, revision, row fingerprint, bounds and language and capped at 256 slabs, an idle frame rebuilds nothing, and the title cross still closes the window on the first frames |
| 0.0.773 | **done** — no draw path takes the board mutably: the Info panel's pin net field read `self.board.components.get_mut(...)`, which moved `revision()` on every drawn frame and rebuilt every per-board cache, so the field now reads a cloned pin and sends a changed net through `SharedBoard::edit_component` (revision unchanged, one `components_epoch`), `DerefMut` records its call site under `#[cfg(debug_assertions)]`, a KitTest draws three frames with no bump, and the other mutable board borrows are click or commit handlers while `artwork(&mut self)` is measured and kept because it never moves the revision |
| 0.0.774 | **done** — the `Grid step` field no longer follows the Snap chips: it was wrapped in `add_enabled_ui(snap_grid)`, so with snapping off the spacing could not be changed although the grid still draws at it, so it now draws through `coords::grid_step_field` with the unit arithmetic in `step_in_mm`, always live in every snap state and still writing `layout.snap_step_mm` for the next frame's grid, and a KitTest draws both Snap chips in all four states and finds the step's `SpinButton` enabled in each |
| 0.0.775 | **done** — a narrow left stack no longer crushes the Coords card: `coords::card_min_width` takes its floor from the five rows (`row_min_widths`), the readout shares what the row leaves through `axis_slot` so a figure clips at its slot instead of over the other axis, `coords::card_min_height` pays for the grid-step line a narrow card adds, the row captions and the title ellipsise rather than wrap into the next row, and the hint band is `status::hint_band_height(2)` — two wrapped lines plus selection, confirm and padding — so the last line stays off the panel's bottom edge at 240 points, with a longer hint clamped and scrolled |
| 0.0.776 | **done** — the Stackup window follows the board's layer list: `Stackup::arranged` derives `top \| Prepreg 1 \| int1 \| Prepreg 2 \| int2 \| Prepreg 3 \| bot` from the copper order, keeping stored rows as the material and thickness source, giving a missing copper layer a default marked added, preserving a cover dielectric at either end, numbering dielectrics by position, and feeding the same derivation to `auto_build`; the window adds a total/copper/consistency header, fixed row columns and a width-scaled preview |
| 0.0.777 | **done** — the Stackup preview is built from the board, not a rectangle: the plate is the outline's own convex ring (sampled to 200 points) or its bounds rectangle, each slab is extruded in a rotated cabinet projection with three precomputed shades (copper edge, matte dielectric, lighter top), the drill layer is sampled with a stride to at most 400 holes and drawn as dark ellipses on the top face, and a caption prints the total thickness and the outline size; the geometry is still cached by board, revision, row fingerprint, bounds and language, so 30 frames built 19 slabs and 400 holes once and nothing idle, the preview draw is 0.43–0.46 ms and the tests pin the cache hit, the bounded deterministic sample, the rectangle fallback and the 10 000-point cap |
| 0.0.778 | **done** — the ribbon is per mode again, with its own two-pane editor: `layout.ribbons` maps CAM, DFM, Panel and Stencil to their own ordered list and hidden set, an older single `ribbon_order`/`ribbon_hidden` pair is migrated into every mode once and never written again, `ribbon::add` refuses a duplicate, `remove`/`move_entry`/`move_to`/`reset_mode`/`changed` edit one mode at a time, and `actions_for` still skips a command the mode cannot run; Preferences → Tools is the catalogue of all 40 commands with a name/key search on the left and the active mode's 24-point list on the right, with mode tabs, an add arrow, grip drag, up/down/remove, a "N of M shown" counter and a gold dot on rows changed from the factory order, and tests pin per-mode isolation, the one-time migration, the refused duplicate, the catalogue as the union and every list as a subset |
| 0.0.779 | **done** — Preferences is the card grid of the chosen design rather than Help's topic list: six cards (Look, Interface, Editing, Tools, Files, Performance) carry an icon, a one-line summary and a setting count on the dark `#101014`/`#1b1b20` palette with the amber accent, clicking one opens its page as a full-width card under that row with the same 24-point rows and page code, the search filters both cards and the open page's rows, `cards::visible`/`opened_topic`/`matching_rows` are pure and tested for the chosen page, the first match, no match and the row filter, and the window keeps `topic_window`'s frame, minimum, maximum and saved-rect rules |
| 0.0.780 | **done** — Preferences draws on the app's own surfaces: the window and card grid use `Theme::panel()`, a card is `field()` at rest, `hover()` under the pointer and `accent_soft()` when open, borders are `panel_stroke()`/`accent_line()`, ink is `text()`/`text_secondary()`/`text_tertiary()`, the ribbon panes use `row_alt()`, no interface colour is a literal, and a test applies every palette and asserts the fills; Appearance lists the icon pack as a wrapped grid of thumbnails with the key in muted 9-point type and a state — `pack`, `built-in`, or `missing` in the warning colour — under it, a key search, a "N icons, M from pack" header and a tooltip with the key and source path, Import and Remove unchanged, and `icon_grid::cells` is a pure function of the built-in keys, the manifest and the loaded drawings, so tests pin the three states, the counts, the filter and a manifest key without a file as `missing` |
| 0.0.781 | **done** — the ribbon editor's rows stay clear of their scrollbar: both Preferences → Tools panes set their content width through `widgets::scroll_content_width` (bar plus inner margin when floating, `allocated_width` when solid), the catalogue and the mode list are equal halves so a narrow window keeps both without overlap, when no four points of content remain the bar overlays and the actions stop four points before it, the remove cross, up/down arrows and key label end inside the reserved content instead of under the handle, and tests pin the floating, solid and narrow arithmetic, the equal panes and a kittest for the last row's remove button |
| 0.0.782 | **done** — the ribbon editor's mode chips switch and the choice persists: the editor reads and writes `layout.preferences_ribbon_mode` (serde default CAM) instead of a transient field re-seeded from the workspace each forced frame, a pure `select_mode` returns false for the chip already in front, the right pane and its changed markers read `Layout.ribbons[that mode]`, and the catalogue, add/duplicate refusal, up/down, remove, grip and counters are unchanged; tests pin the DFM selection reading its own stored list, the active-mode no-op and the JSON round-trip with an older file defaulting to CAM |
| 0.0.783 | **done** — floating windows can be resized again: `RectForce` replaces the reported-rect comparison that never converged with `FORCED_FRAMES = 2` after an open or a target move, saves the clamped and snapped target so a user drag survives, and records the actual outer rect once when egui ignored the forced size so the next open starts from it; Preferences and Help go through the shared `keep_window_rect` instead of their own copy, and tests pin the two forced frames, a kept drag, a re-forced reopen and target change, and the recorded ignored size |
| 0.0.784 | **done** — Preferences is sized by its window, not its content: the frame carries `.max_size(900, 720)` on every frame instead of only during the opening force and the body is laid out in `ui.available_width()` with `set_max_width(inner)`, `cards::grid_columns` gives two columns at an inner width of 620 or more and one below, a card's title ellipsises and its summary wraps in a fixed column with the count right-aligned, the ribbon editor stacks its equal panes below 520 and keeps the catalogue search on its own row, and tests pin both breakpoints plus a kittest where 620 × 500 stays 620 with one column and 900 keeps two |
| 0.0.785 | **done** — the topic windows open taller: `TOPIC_WINDOW_SIZE` is 860 × 700 instead of 860 × 520 and `TOPIC_WINDOW_MAX` is 1000 × 900 instead of 900 × 720, while the 520 × 360 minimum is unchanged; Preferences and Help share the constants, so Help grows the same way, and the card grid's pane comes from the window's inner height, so the extra 180 points go to the cards and the open page instead of a fixed 520-based pane; tests pin the 860 × 700 default rect, both clamps at the new maximum, the pane's growth from the default to the maximum, and the 620 × 500 kittest where an explicitly small remembered width still stays 620 with one column |
| 0.0.786 | **done** — an older save's topic-window default migrates: `topic_window_rect` drops a remembered size that equals the pre-0.0.785 860 × 520 default within the shared 8-point `SIZE_SNAP`, so Preferences and Help both open at the current 860 × 700 default centred and the forced opening writes that target back once; a 620 × 500 or a 1000 × 900 the owner chose is kept exactly as saved because only the old default qualifies; tests pin the exact 860 × 520 migration, a rect 4 points off it, the Preferences entry point, and both chosen sizes left alone |
| 0.0.787 | **done** — a perforated tab can be placed by hand: `PanelSpec::placed_tabs` holds a `Tab { at, angle_deg, depth_mm, width_mm, holes, pitch_mm, hole_mm, copper_free }` in panel millimetres on the cut line, the build draws the `width_mm × depth_mm` bridge as a region on `Mouse-bite`, a row of `holes` at `pitch_mm` on the tab's centre line on `Mouse-bite_Drill` so the Excellon writer carries every hit, and a clear region grown by `TAB_KEEPOUT_MM` 0.25 mm on every copper layer when `copper_free`; a 2.0 × 2.0 tab at (100, 50) with four 0.5 mm holes at 0.75 mm drills x = 98.875, 99.625, 100.375 and 101.125 on y = 50, a 90° tab turns the row vertical, a narrow bridge loses holes rather than pitch, an older spec without the field loads an empty list and builds the same layers, and the UI that places and drags a tab follows separately |
| 0.0.788 | **done** — a placed tab has its interface: Panel mode's `Place tab` tool arms and names its gestures in the status line, a click snaps to the nearest cut line within `SEAM_SNAP_MM` 1 mm (a vertical seam keeps the click's y and takes the line's x, else the click stands) and places `Tab::default_at` (2.0 × 2.0 mm, four 0.5 mm holes at 0.75 mm, copper-free, angle 0), a placed tab is selected by its own panel-space rectangle instead of the board picker, the overlay draws its corners and a cross per hole, dragging moves it through the grid and seam snaps, `R` turns a quarter and `Delete` removes it, the features step's `Placed tab` section edits depth, width, holes, pitch, hole and copper-free as label/control rows, every add/move/rotate/remove/field change is one `Commit::tabs` holding the two `PanelSpec` values, `History::undo_tabs`/`redo_tabs` restore the spec and refuse a board step while the panel is in front so `Ctrl+Z` travels tab steps, the derived board rebuilds in place once per step keeping the camera and steps, and tests pin the 1 mm seam snap with x kept, the 90° row swap and its undo, delete restored by undo, the hit test rejecting a tab 5 mm away, and exactly one rebuild flag per placement |
| 0.0.789 | **done** — a ribbon command added after the modes split reaches its mode: `ribbon::adopt` runs on load after `migrate` and appends every catalogue command absent from all four stored orders (and all hidden sets) to each mode it applies to, in catalogue order, while `Layout::ribbon_seen` records the catalogue so a second load changes nothing and a deliberate removal from every mode stays removed; `Place tab` applies to Panel only, so the other three arrangements are untouched, `TabTool::arm` sets the flag the ribbon reads and `status::tab_hint_key` returns the existing `tab-armed` key in both locales, and tests pin the one-time adoption in catalogue order, a second load returning false, `Place tab` in the Panel default, the Panel row reading its own list, and the armed tool yielding the hint key |
| 0.0.790 | **done** — `url` is patched to 2.5.9 and the advisory gate is green again: RUSTSEC-2026-0592 crashed `Url::origin()` with a stack overflow on deeply nested `blob:` URLs, its advisory names a fixed release, and `cargo update -p url` moved `url` 2.5.8 → 2.5.9 with `form_urlencoded` 1.2.2 → 1.2.3 and nothing else, since `url` arrives only transitively through `webbrowser` → `egui-winit` → `eframe`; the four existing `ignore` entries stay untouched because no suppression was needed |
| 0.0.791 | **done** — one bridge template serves every tab: the body is 3.0 mm wide along the seam (clamped to its usable length) and as deep as the channel, which is the inter-instance gap or the new `rail_gap_mm` 2.0 mm moat between field and rail, so the rail stays whole; a board-to-board bridge carries two rows of four 0.5 mm holes at 0.75 mm, one per board edge, a board-to-rail bridge one row on the board edge, the 0.25 mm ligament is the limit, and the keepout is a 0.3 mm strip grown into the board copper from each row on every copper layer, never cutting the bridge; a manual tab snaps to the nearest channel within `CHANNEL_SNAP_MM` 2.0 mm, takes the channel depth, turns its long axis along the seam and recomputes its rows, and `(instance, edge, index)` keys every generated bridge so `Delete` suppresses one and undo restores it |
| 0.0.792 | **done** — a dragged manual tab shows its target: while the pointer is within the 2.0 mm channel snap the overlay draws the snapped tab dashed (0.55 mm dashes with a 0.30 mm gap) with a cross at every recomputed hole, the tab sits at that target, and leaving the radius restores the position the drag began from and removes the ghost; a release outside the snap records no step |
| 0.0.793 | **done** — a rail bridge is a board bridge with a different scrap side, and a tab is an outline: one `push_bridge` builds every automatic tab from the same template, with `FarSide::Board` and `FarSide::Rail` choosing only the second side's identity, so a rail tab takes its depth from `rail_gap_mm`, gets the same 3.0 mm width clamped to the seam, the same four 0.5 mm holes at 0.75 mm in two rows on both channel edges, and the same 0.3 mm keepout strip on every copper layer as a board tab; `snap_tab` puts a manual tab on a rail seam with the same two rows, the body is a closed counter-clockwise contour on `Mouse-bite` with a 0.5 mm concave fillet at each corner sampled by `CORNER_STEPS`, not a filled region, the viewer strokes it as a line, and the bridge body and holes are unchanged when the rail carries no copper |
| 0.0.794 | **done** — every panel tool arms before it reads a tab: `Place tab`, `Select tabs`, `Rotate tabs` and `Delete tabs` clear the tab and board selections when armed, a point click adds one tab, a box adds every tab inside, a second click drops it, right-click confirms and `Esc` cancels with the spec byte-identical; `Place tab` stages its tabs and commits them in one undo step, rotate turns and delete removes the whole picked set as one `Commit::tabs` with generated bridges suppressed by key, the derived board rebuilds once per confirmation, and `stage_hint` names each tool's click, box, count, confirmation and cancel from keys in both locales |
| 0.0.797 | **done** — a tab spans two outlines and has the router's waist: `push_bridge` anchors the near edge to the board cell outline and the far edge to the rail (or neighbour) outline, takes the depth from the moat between them, and places both hole rows on those edges, so a 4.2 mm `rail_gap_mm` yields a 4.2 mm bridge and a bare rail gets the same geometry as a copper-clad one; a mechanical `Panel_Rails` rectangle makes the far edge explicit. `bridge_ring` subtracts two circles of `depth / 2` centred on the seam ends, leaving a neck of `width - depth` floored at 20 % of the width, with the corner fillets where the floor leaves corners and both arc families sampled by `CORNER_STEPS`. The row uses `tab_holes`, keeps every hole and takes `waist / (holes - 1)` when the requested pitch overflows, and the keepout stays on copper layers only, so 3, 4, 5 and 6 requested holes drill exactly that many |
| 0.0.798 | **done** — a tab's width is computed from its hole count: `d` = `mouse_bite_mm` 0.5 mm, `L` = `TAB_LIGAMENT_MM` 0.25 mm and `E` = `TAB_EDGE_MARGIN_MM` 0.5 mm give `n·d + (n − 1)·L + 2·E`, so 3 holes build 3.0 mm and 5 build 4.5 mm at `pitch = d + L` = 0.75 mm and a 0.25 mm edge-to-edge ligament; each bridge owns a cell-edge slot and clamps to it by dropping the margin first, then shrinking the ligament to no less than `TAB_MIN_LIGAMENT_MM` 0.2 mm, and the layout reports the clamped width; `tab_mm` is a fallback only with zero holes, the computed width is shown read-only beside the holes field, and rail and board bridges compute identically |
| 0.0.799 | **done** — the tab overlay draws the contour that will be cut: `tab_contour` exposes the same `bridge_ring` the build strokes on `Mouse-bite`, with the router's waist and the 0.5 mm fillets, and `push_tab` walks it for the solid selected and staged tabs and the dashed drag ghost; the panel map draws automatic bridges from the same ring, and a box pick hits a bridge when its centre or any contour point is inside, so what the operator drags is exactly what is built |
| 0.0.800 | **done** — a tab's waist and fillets are real arcs: `bridge_ring_arcs` keeps the `CORNER_STEPS` samples and records an `ArcEdge` for every bite and fillet, `draw_bridge` attaches the hints to the `Mouse-bite` polygon, and the Gerber writer walks a closed polygon edge by edge so a hinted edge goes out as `G02`/`G03` while an edited contour falls back to chords; the viewer subdivides each arc with `clamp(ceil(arc_length * scale / 2), 8, 96)` for the current zoom, and project and Gerber round trips keep every contour point within 1 µm |
| 0.0.801 | **done** — a hand-placed tab takes its row from the specification: `tab_template(spec, at)` reads `tab_holes` and `mouse_bite_mm`, `bridge_layout` supplies the width (five holes 4.5 mm, three 3.0 mm), and each placed tab stores its own fields, so a later setting change only affects new placements; the ribbon also stops sharing one drawing between `Move` and `Select tabs` — `Select tabs` gets the new `Icon::Select` cursor, while `Move` keeps the `move` key, `Icon::Move`, its hint and `arm_move`, and a legacy `move` key still reads as Move through `migrate` and `adopt` |
| 0.0.802 | **done** — Panel runs the edits that act on its placements: `Move`, `Rotate`, `Copy`, `Mirror` and `Delete` now apply to the Panel column as well as CAM/DFM, so the skipped note disappears for them, while the DFM checks (Checklist, Extract nets, Net, Connect, Cut, Via, the three Focus tools and Draw trace) stay in DFM because they inspect board copper, the panel build/placement tools stay in Panel, stencil commands stay in Stencil, and Origins, Measure, Align, Oversize, Quick part and Report stay in CAM; `ribbon::adopt` fills each mode with every applicable catalogue command its stored list lacks unless the mode's hidden set records the removal, `ribbon_editor::applicability_hint` is the one source of the key hint and the skipped note, and Preferences → Tools no longer widens the window: the hint wraps inside the page and `pane_row` draws the equal panes with the gap as their only spacing, with tests for the Panel set, the adoption, the hint, the page width at 620 and 860 points and an unchanged window rect |
| 0.0.803 | **done** — a fiducial is on the sides the panel is inspected from: `PanelSpec::fiducials` is `FiducialSides::{Both, Top, Bottom}` with serde default `Both`, and `add_fixtures` flashes the `fiducial_mm` pad on `Fiducials` and `Fiducials_Bottom` and the `fiducial_mask_mm` opening on `Fiducials_Mask` and `Fiducials_Mask_Bottom` at every position, leaving the inner copper bare and the pads without a net; `PanelSummary`/`PanelMetrics` keep `fiducials` as positions and add `fiducial_pads`, the features step carries the side choice, and the Info and CLI reports print both counts. Panel rail vents were already through-holes (flashes on a `Drill` layer), and no separate tooling-hole feature exists to change |
| 0.0.804 | **done** — a trim line cuts everything it crosses: `ops::trim_line_on` divides every trace, arc and region on the chosen visible layers at each crossing with the Cut gap, writes every split into one `Commit` so one undo restores all originals and their points, reports a crossed polygon as skipped rather than passing over it, records no step for a zero-length line, and the armed tool can be launched in CAM, DFM, Panel and Stencil because the ribbon applicability table keeps it in every mode |
| 0.0.805 | **done** — the rail outline is the only line past the board edge: the owner's built panel drew a gold `Panel_Inner_Border` side on the board edge because a mixed array boxed all four sides of every cell, while only the internal seams are scored and the array border is routed, so `add_inner_borders` now boxes all four sides for a V-cut frame and only the instance-facing sides for a mixed array (a 1 × 1 mixed array gets no box, and `measure_panel` agrees); `Panel_Rails` keeps its closed rectangle with the outer side on the panel border and the inner side one `rail_gap_mm` past the field edge, so a 2 × 2 array of 20 × 10 boards with a 2 mm gap, 5 mm rail and 2 mm moat has a 42 × 36 panel whose bottom rectangle is (0,0)–(42,5) and top one (0,31)–(42,36), the tab far rows at y = 5 and 31 on those inner edges |
| 0.0.807 | **done** — only a V-cut frame scores a cell border: `0e2a304` stopped Mixed from boxing all four sides but still drew the two instance-facing sides, and the array's field boundary is the near side of the moat, so `Panel_Inner_Border` stayed on the board edge across the tab bridges; `add_inner_borders` now runs only for `FrameAttachment::VCut`, boxes every instance on all four sides (one closed five-point rectangle each), and emits no object at all for Mixed or Tabs, whose seams and array border are routed, while a 1 × 1 panel of any attachment gets none; `measure_panel` tests the same attachment, cell count and rectangular-outline conditions, so a 2 × 2 round 20 × 10 fixture with a 2 mm gap, `rail_mm` 5 and `rail_gap_mm` 2 writes 4 border objects for V-cut, 0 for Tabs and 0 for Mixed, and every border point stays at or inside rail + moat (5 mm scored, 7 mm routed) so nothing lies in the 2 mm channel |
| 0.0.808 | **done** — the array step opens and every panel length takes a fraction: `PanelSteps::default` is `[false, false, false]` so the first step (Array) starts expanded while the three flags still remember the owner's toggles, and the panel's numeric fields follow one table instead of per-field `max_decimals`: lengths (`Tab`, `Gap`, `Rail`, `Fiducial`, `Mask`, `Side offset`, `Vent`, `Mouse bite`) are `f64` millimetres drawn through `widgets::mm_drag` with three decimals and a 0.05 mm step, while the counts (`× n`, `Holes`, `Columns`, `Rows`) stay `u32` with `max_decimals(0)`; a typed 2.5 into the tab length stays 2.5 and a typed 2.5 into the count becomes 2, and a spec or archive carrying `tab_mm: 2.5` round-trips and is written back as 2.5 |
| 0.0.809 | **done** — Cut merges into Trim, one tool with two modes: `TrimMode::{Object, Line}` lives in `TrimUi` (session state, not serde) and the parameter strip draws it as an `Object | Line` segmented pair in every locale; `Object` is today's cut exactly — one clicked trace, arc or region, a flash refused at the click with `cut-needs-trace`, the typed position from the trace's start, the 0.2 mm gap, the two-click region division, the dashed preview and the same `ops::cut_trace`/`cut_region` history step — while `Line` is today's trim line, two clicks, crossing marks, right-click applies, `Esc` cancels and one `trim_line_on` commit; switching modes clears the clicks and the picked object and rewrites the status hint, DFM starts in `Object` and CAM/Panel/Stencil in `Line`, `Tool::Cut`, `Command::Cut`, `Pending::Cut`, the `action-cut`/`tool-hint-cut` keys and the DFM refusal are gone, `windows/cut.rs` keeps the typed form as `TrimObjectUi`, and no shortcut moved because the Cut tool never had one |
| 0.0.810 | **done** — the interface starts in the system language: `cli/locale.rs` reads `ETCHARION_LANG` first and otherwise `LC_ALL`, `LC_MESSAGES`, `LANG`, keeps only the language part of the locale (`ru_RU.UTF-8`, `ru-RU` and `ru_RU@euro` are `ru`) and falls back to `en` for `C`, `POSIX` or an untranslated language instead of failing, so a Russian desktop no longer meets an English window; the value still only seeds `layout.language`, the settings choice survives a restart and `--lang` still overrides the launch, and the decision is a pure function over the environment with tests for precedence, a Russian desktop, English and unknown locales, an empty value and the language part alone |
| 0.0.812 | **done** — a saved project carries the board's name and not the window title: the archive's `title` was written as `Etcharion — name`, read back as the name and prefixed again, so the owner's panel job had accumulated eight copies; `project::display_name` is now the one rule — it strips every leading `Etcharion — ` on read and falls back to `project` — the UI saves `document_name()` through it, and `info`, the JSON reports and the conversions take the cleaned name from the same field, so a legacy archive opens with the name it meant and a reopen no longer stacks a prefix |
| 0.0.813 | **done** — the first-run guide describes the program as it is: an audit of 170 claims against the code found 47 wrong, 18 unverifiable and 8 partly wrong, so the wheel now pans and `Ctrl`+wheel zooms, layers are toggled by a dot and paint bottom-first with drills on top, `Esc` erases a measurement, the cut is `Правка → Обрезать` with `Объект | Линия`, the datum is `Правка → Начало координат → Опорная точка…`, and every quoted label, status line and count was re-checked against the locale or the `format!` that prints it; all twelve clips were redrawn to match (`Ctrl`+wheel, three tab holes, `4 фрагментов`, `8 находок`), four passages were added for 3D/OBJ, the stackup and film compensation, pour and the join/via/net repairs with oversize and align, and manual tabs with Print, the ribbon editor, icon pack, test points and workspaces, while claims the program never supported were removed instead of softened |
| 0.0.814 | **done** — the Help window draws its own twelve animated clips with the board painter instead of pointing at the browser mockup: `HelpClip` has a caption key, a 4.5–5.5 s loop and a pure `state(progress)` returning a small `ClipFrame` of labels, counts, cursor and status key, `draw` paints that frame into 360 × 220 points, and the pages map each clip to exactly one topic (window: zoom, layers; camera: measure, trace; edit: select, move, trim, quick part; apertures, panel, DFM and files take the rest) with a single `HelpUi::clips_paused` flag that freezes motion and stops the repaint request; tests compare frames rather than pixels, so trim ends at four pieces, panel at three holes and one fiducial, export at twelve files, and no clip can drift with the clock |
| 0.0.815 | **done** — the Help window carries the whole guide: sixteen topics hold fifty-nine named sections, each with a heading, one or two paragraphs, numbered steps, an optional `Как понять, что получилось` line, the terms it introduces and at most one clip; `docs/help-guide.md` maps chapter by chapter, selection and measuring share a topic and troubleshooting gained one, every clip sits at the end of the section it demonstrates while one pause still stops them all, the search indexes every section body, step and term in the interface language, and a kittest renders every page at 620 points and at the 520-point minimum without widening the pane |
| 0.0.816 | **done** — the About window is the owner-approved compact v3 mockup: `brand.rs` compiles `design/logo/etcharion-wordmark.svg` and `etcharion-mark.svg` into the binary, parses each tree once with `resvg` and rasterises the wordmark at 60 % of the content width, with the shell's `WordmarkCache` keeping the texture beside the pixel width and `pixels_per_point`, while the same mark becomes the 256 px viewport icon and a failed icon only logs and starts without one; the window opens at 400 × 340 (360 × 320 minimum, 480 × 420 maximum), forces its rect for two frames, remembers it in `layout.json` as `about`, and at the minimum drops the link notes and elides the adapter with `…` instead of widening; the main line is `Etcharion <version>`, the build sub-line is `<short hash> · <commit date> · debug|release` from `crates/app/build.rs` (`unknown` without git), the author row, the two real hyperlinks with copy buttons whose tooltip says the URL was copied for a second, and the footer are the v3 content, the repository and sponsor URLs are one constant each, and tests pin the opening size, the narrow clipping, the texture widths, the re-forced reopen, the displayed URLs and both locales |
| 0.0.817 | **done** — every glyph the interface quotes has a face to draw it: About drew an empty box for its copy button and the guide printed `Файл □ Открыть`, because the copy glyph `⧉` and the arrow `→` exist in neither Ubuntu Light nor Hack; `SymbolsPlane-Regular.ttf` is a 30 KB Noto Sans Mono subset for arrows, operators, shapes and symbols installed after the icon face at the lowest priority, the copy button uses the icon face's glyph, a test asks all six fallback faces whether every character in both locales has a glyph, and the guide's backticked menu paths render in monospace instead of printing ticks |
| 0.0.818 | **done** — the twelve Help clips share one grammar: every clip draws on the board background with the faint grid, the real status strip, one haloed pointer, a ring pulse per click and a two-finger right-click mark; `Layers` has three equal rows, a dashed insertion slot and a board pane whose stack reorders with the dragged drill row, the hidden dot is hollow and struck through; `Panel` puts the tab bridge on the seam with three 0.5 mm holes on 0.75 mm pitch, the fiducial on the far rail and a value on every row; `Zoom` labels its percentage, anchors the traces to the board and fits to 90 %; `Trim` leaves four visibly separated pieces and the crossing marks; no text is below 9.5 pt, no field is empty and nothing leaves the 360 × 220 or 320 × 200 frame, and twelve tests compare the pictures at 0.3 and 0.6 with the cursor removed |
| 0.0.819 | **done** — Help has one animation system, not two: the guide page drew its sections and clips and then, below them, the old still picture and its caption, so every page ended with a static drawing made before the clips existed; `windows/help_diagram.rs`, the `Diagram` enum, `HelpTopic::diagram`/`demo`, the sixteen `help-*-demo` captions and fourteen unreferenced help keys are gone, the body no longer allocates the 170-point still or its 2.4-second phase, and a test fails if a `-demo` key returns |
| 0.0.820 | **done** — a dragged tab field is one undo step: the placed-tab fields in Panel mode wrote a `Commit::tabs` on every frame a `DragValue` moved, so a 2.0 → 2.5 mm drag left dozens of steps and one `Ctrl+Z` barely moved the value; `widgets::DragField` reads `drag_started`/`dragged`/`drag_stopped`, the value still writes through every frame, and `TabTool::field_edit_commit` keeps the specification from the press and returns it once on release, while a typed value, an arrow key, a chip and a checkbox settle at once; the lengths through `widgets::mm_drag` and the plain hole-count `DragValue` share the reading, and a test drags one field across eight frames and expects one step whose undo restores 2.0, then types 2.5 and presses ArrowUp and expects one step each |
| 0.0.821 | **done** — a tab drag starts on the press that selects it: picking a tab in Panel mode selected it on the release, so the first press on an unselected tab only selected and the pointer had to be lifted and pressed again before it would move; `TabTool::begin_drag_at` picks the tab under the press and arms the drag for a hand-placed hit, and `drag_tab` runs it before its selected-tab guard, so one motion moves an unselected tab while the ghost, seam snapping and the one release commit stay as they were; a click without motion still selects and writes nothing, a generated bridge is selected without a drag, and tests cover both gestures |
| 0.0.822 | **done** — the About rows are centred by the layout instead of by an offset: the author group was left at the block's edge with 165 pt of empty space on the right and the copy buttons followed the URL text, ending 79.9 and 85.0 pt short of the right edge; the body draws its rows in `top_down(Align::Center)` with `set_max_width(block)`, the author row is allocated at its measured width so the monogram tile and the last text keep equal margins, and a link row reserves a fixed copy slot and takes its body width with `set_min_width`, so both buttons end on the block's edge; `block_offset` and its test are gone, and a kittest at 400 × 340 and at 360 × 320 asserts the author group's two margins agree within 1 pt, the buttons' margin, and that nothing leaves the content |
| 0.0.823 | **done** — a layer name taken from `%LN` or a manifest cannot choose a directory: one sanitiser in `crates/project/src/naming.rs` keeps letters, digits, dot, dash and underscore, drops leading dots and names a dots-only value `layer`; the export, `etch release` and a recipe `export` step use it, `unique` numbers a collision instead of overwriting, and ODB++ matrix names are refused at the boundary by `matrix_component` and checked against the canonical job root by `under_root`; tests cover traversal, backslashes, absolute and drive names, a dots-only name, Unicode, a sanitised collision and a `..` matrix step and layer |
| 0.0.824 | **done** — the About block is one centred column: the author and the two links were as wide as the window while the wordmark was centred, so the composition leaned left; they are now `min(content, 300)` wide, centred by `block_offset` (half the leftover, never negative), and the link badges use the icon face's external-link and heart glyphs instead of characters an emoji fallback happened to carry |
| 0.0.825 | **done** — undo restores the whole object: `Snapshot::restore` passed kind, aperture, width and polarity to `replace_object`, which clears `arc`, so a move, rotate, cut, trim or width change exported an arc as `G01` chords and the undo could not bring the hint back, and replay re-added `removed` objects with zero attributes, so a pour and `Ctrl+Z` dropped every `.N` net; the snapshot now sets the hint (transformed with its samples, direction flipped by a mirror) and the attribute id, and tests move, re-width and trim a hinted arc and pour two nets, comparing both after the undo |
| 0.0.826 | **done** — a number from a file cannot size work or overflow: `panel_spec` is capped at `MAX_PANEL_CELLS` = 100 000 by `measure` before a cell is built, Gerber `SR`/`AB` share `MAX_OBJECTS` = 2 000 000 and refuse a 2e9-object amplification with the count and the cap while a 1 000 × 1 000 array of one flash still builds, and every `Nm` `+`/`-`/`+=`/`-=`/unary `-` plus `polarity::inside` saturates, so a clear flash at `i64::MIN` returns geometry instead of panicking; tests pin the 4.3e9-cell manifest, the over-budget repeat, the million-object array, the block budget and the audit's `%LPC*%` input |
| 0.0.830 | **done** — a refused edit leaves the board as it was: `set_net` assigned attributes inside the target loop and the aperture scan inserted inside the finding loop, so a later missing target returned `Err` with earlier objects already changed and no history step, and placing a via overwrote the `DrillTool` behind a reused D-code, relabelling every PTH of that size as a via with no undo; both loops now validate and build first and write only once, a via either matches the existing tool exactly or is refused by name with `EditError::DrillCodeConflict`, its tool change is part of the commit and undoes with it, and tests compare the board after a refused net and scan and check a component hole's class and plating after a refused via |
| 0.0.831 | **done** — a finished DFM run cannot call itself current over a board it never saw: `poll_jobs` cleared `ui.dfm.stale` on every `JobResult::Dfm`, so an edit made while the worker ran was marked fresh by a report of the earlier geometry, and component edits bypassed staleness because they leave the revision alone; the report now keeps the `SharedBoard::key` its job started from (identity, revision, component epoch and a new stackup epoch), `dfm_is_stale` compares that key with the board in front so no arrival can clear it, `edit_stackup` moves its epoch like `edit_components` does, and tests start a check and edit before it lands, then move a part and edit the stackup and see the findings stale each time |
| 0.0.832 | **done** — an edit leaves the frame thread: `refresh_nets` (`net_cache.rs`) and `rebuild` (`shell.rs`) ran the connectivity extraction, the pin report, `Scene::build`, `BoardGpu::new` and `PickIndex::build` inside the click frame, so every edit, undo, layer move and drill-tool toggle froze for 1 230 ms and 30–200 ms; `crates/ui/src/refresh.rs` now runs both on `crossbeam-channel` workers over an `Arc<Board>` snapshot, `Worker` keeps only the newest board (a newer request drops the older receiver and raises its stop flag) so a stale scene or stale nets can never be installed, a failed build clears the old answers and prints `nets: …` in the status bar, and `refresh_status` names the pass and its elapsed time while one is in flight; on 11 layers and 38 060 objects the edit path measured 904.2 → 0.062 ms on the frame in debug and 66.9 → 0.043 ms in release, with a stubbed 120 ms worker still returning inside 16.7 ms |
| 0.0.833 | **done** — the Trim preview costs crossings, not objects: `trim_crossings` (`crates/ui/src/trim.rs`) walked every object of every visible layer and every segment of each on every frame while the second trim point followed the pointer, which the audit put at 11–38 ms on 32 000 objects; the scan is now `crossings(board, index, visible, from, to)`, which asks the pick index for the line's own box, rejects a segment by its own box before `segment_crossing`, and sorts the hits by layer and object so the points and their order are the ones the walk produced, with a test comparing both scans on a generated fixture; one line across a dense 8-layer, 32 000-object board measures 5.781 → 0.331 ms in debug and 1.364 → 0.065 ms in release |
| 0.0.834 | **done** — the long tables build only the rows in view: the aperture table, the nets table (both the picked-net boxes and the pin report), the findings tab and the DFM window built every row they held inside a `ScrollArea` on every frame, and the findings tab built every member of the open rule; each now asks `band()` (`panels/table_rows.rs`) for the visible range and draws one leading and one trailing spacer, the findings tab flattens its groups and the open group's members into one row list first, `striped_row` keeps the stripe a grid used to paint, and the nets report draws its declared columns as cells instead of a grid so a row has one pitch; a 5 000-row table measured 79.781 → 0.408 ms per frame in debug and 53.534 → 0.296 ms in release, and a test pins the band's range at the top, halfway down and past the end of a 5 000-row list |
| 0.0.835 | **done** — the D-code labels stop following the camera: the anchors were queried from the exact viewport every frame and the label buffer keyed on the whole anchor list, so every pan frame rebuilt the segments and uploaded 0.6–2 MB (16.2 ms of query and sort in debug on 2 000 anchors); `crates/ui/src/label_cache.rs` queries the viewport grown by a quarter and snapped outward to that cell, the buffer keys on `anchor_set_key` with the zoom and the pixels-per-point and never on the camera centre, and a test pins that a board edit, a zoom, a layer toggle and a hidden drill tool each re-query while a pan inside a cell does not; twenty frames of a slow pan measured 20.774 → 0.0004 ms per frame in debug and 2.993 → 0.0001 ms in release, with 30 000 KiB of uploads becoming 1 500 KiB and twenty index queries becoming one |
| 0.0.836 | **done** — the pad stack draws a round pad as one circle: the audit estimated 0.4–1 ms per frame for `paint_padstack` on 4 000 drill objects and 300 ring `Vec`s, but the drill walk measures 0.0793 ms in debug on 8 192 objects and the pick index costs 1.3909 ms (0.0557 against 0.0056 ms in release), so the index is refused with a test that pins the number; the frame's real cost was the per-point conversion of every cached ring, so `crates/ui/src/pad_stack.rs` now keeps the holes in one reused buffer, `PadOutlines` stores a round pad as its radius drawn with the circle primitive, and other shapes are cached in millimetres relative to the hole; one frame of 300 holes went from 1.0252 to 0.1777 ms in debug and 0.2905 to 0.0162 ms in release, with tests for a circle cached as a radius, a rectangle keeping its rings, and the same holes as the old walk in three boxes |
| 0.0.837 | **done** — a file cannot name a temporary path or a customer: the ODB++ unzip root and the print PDF were `etcharion-odb-<pid>-<name>` and `etcharion-print-<pid>.pdf`, both predictable enough for a local symlink, and are now clock-and-serial names with `create_new` for the PDF; the owner's board stems, private job-folder paths and product names became `board-A`…`board-D`/neutral paths in the tracked docs and test names, `%SF`/`%LS` scales must be positive and finite, and an unrepresentable decimal offset is dropped rather than saturated; the matrix escape and the tracked `report.csv` were already fixed by `16f3833`/`f278dd2`, and a test covers each new bound |
| 0.0.838 | **done** — a point index and an archive member cannot alias: `GraphicObject` and `HoleRange` held their point and hole ranges in `u32`, so a layer over 4.29e9 points wrapped an index and an object read a neighbour's geometry; both ranges are `usize` now and index the buffers directly, and the project archive reader refuses a member whose `written` count is below its declared size instead of reading a truncated zip as a short file |
| 0.0.839 | **done** — a refused edit speaks the interface language and a format card has a name: seven status-line sites printed `EditError`'s English `Display`, so `EditError::key`/`args` now name a Fluent message and `Shell::edit_error_text` formats it with a test over every variant in `en` and `ru`; the Russian help text and guide use the point the live fields print instead of a decimal comma; the five export cards are named `RadioButton`s that a kittest finds in the accessibility tree; and the aperture arrows are named by their action, not by the glyph |
| 0.0.840 | **done** — Delete means the same thing in the menu and on the key: the key deleted the selection while `Правка → Удалить` armed a tool and waited for clicks, both carrying the `Delete` hint; `Shell::delete_current` is now the one path, so a selection is deleted now, an empty selection is a no-op, and Panel mode arms its tab tool from either, while C2 was already fixed because the Panel branch of `Ctrl+R` arms `PanelTool::Rotate` instead of turning a stale tab |
| 0.0.841 | **done** — the drill and net rows stop formatting themselves every frame: the drill tab built `T{code}`, the diameter, three localised names and a lowercased haystack per tool per frame, and `DrillRow` now carries `label`, `size`, those names and `search` from `DrillRows`, keyed by the board and the interface language; the nets table lowercased three cells per row per frame, and `ops::Report` now carries a `search` vector built once with the report; the pad-stack index and the overlay walk stay refused/deferred as the 0.0.836 and 0.0.832 measurements decided |
| 0.0.842 | **done** — the shell, panel and automation pages describe the program again: `docs/shell.md` called export CLI-only although File → Export opens the five-card dialog, named a Component mode that does not exist, listed unbound `Shift+R`/`X`/`Y` and omitted undo/redo, and claimed a native file dialog; it now describes the dialog, the Parts window, the real bindings and the absence of a native picker, and adds the DFM staleness rule, Help → About and the export facts; `docs/automation.md` now says the dry run resolves the profile, pour layer and panel cell cap (and `job::dry_step` does), `docs/formats/gerber.md` says a hinted arc is `G02`/`G03` and only an unhinted one falls back to chords, and `docs/panelization.md` states `MAX_PANEL_CELLS`; `check-links` stays green |
| 0.0.843 | **done** — the Windows release no longer flashes a console before the interface: `crates/app/src/main.rs` had no subsystem attribute, so the linker marked every build as a console program; the crate now carries `cfg_attr(not(debug_assertions), windows_subsystem = "windows")`, leaving a debug build with a console so `cargo run` and the headless commands still print, and the doc comment says why the attribute is conditional |
| 0.0.844 | **done** — the Windows exe starts on a clean system: it imported `VCRUNTIME140.dll` and the UCRT forwarders, so the loader stopped it before `main`; `.cargo/config.toml` and `build.sh` now pass `-C target-feature=+crt-static` (the script repeats it because `RUSTFLAGS` hides target rustflags) and the script refuses an exe that still imports the dynamic runtime, which grew the exe from 20 805 120 to 20 993 536 bytes; wgpu is asked for Vulkan first and DX12 second with the backend ranked before device type, and the no-adapter message names the graphics driver or Vulkan runtime instead of saying "no adapter" |
| 0.0.845 | **done** — a Windows launch that dies without a console leaves a startup log: `crates/ui/src/startup.rs` opens and truncates `%LOCALAPPDATA%\etcharion\startup.log` (Unix `~/.local/state/etcharion/startup.log`) at launch and records the version, exe, cwd, locale, config, every adapter with its backend and driver, font install, window creation and each early-return error with its source chain; a panic hook writes and flushes before the default hook so the line survives `panic = "abort"`, the `view` path and its deferred load log what they print, and `docs/windows.md` says the log is the first artefact to read |
| 0.0.846 | **done** — a Windows file dialog can leave the drive it opened on: `Path::parent()` returns `None` at a drive root, so `C:\` had no up step; the browser now probes `A:`–`Z:` with `is_dir` and the up button at a root opens that list, `Home` still goes to `%USERPROFILE%`, a click shows the drive and the breadcrumb names `C:\`, while `drive_roots`/`up_target` are pure and tested without real drives and Unix keeps its old parent walk behind `cfg(not(windows))` |
| 0.0.847 | **done** — a file name is a path, not a string: the audit found no conversion that drops valid UTF-8 (the browser keeps `PathBuf` and `probe` was already lossy), but `load.rs` turned a name with an unpaired surrogate into `"layer"` through `to_str()` and `files.rs::save_name` filtered every Cyrillic title down to `board`; the loaders now take `to_string_lossy` for the name while the read keeps the `Path`, `save_name` keeps Unicode alphanumerics, and a test opens `плата.gbr`, `Плата 1.gbr`, `top – копия.gbr` and `схема (2).drl` from one folder |
| 0.0.848 | **done** — the portable zip is the same program with nothing beside it: the installer-only `install.cmd`/`uninstall.cmd` were the whole payload difference and the exe reads no sibling, while the silent death was the loader refusing `VCRUNTIME140.dll` (wine status `c0000135`) before `main`; the static-CRT build now runs from a fresh `%APPDATA%` and a directory with a space under wine with every CRT override off, `build.sh` cleans both payloads and refuses a portable zip without the exe or README, and the README says to unblock a downloaded zip; new sizes are exe 21 013 504, zip 9 177 453, setup 7 070 598 bytes, subsystem `Windows GUI` |
| 0.0.849 | **done** — mounted filesystems are places in the file dialog: on Linux the browser could only walk from `$HOME` to `/`, so `crates/ui/src/places.rs` now turns `/proc/mounts` (or `/etc/mtab`) and the Windows drive probe into one `Volume` list, keeps ext/btrfs/xfs/f2fs/vfat/exfat/ntfs/iso9660/udf mounts, unescapes octal mount-point escapes, drops pseudo filesystems, snap paths, duplicate mount points and bind mounts, labels removable media by its last component, and orders root → removable → the rest by label; `Home`, `/` and every volume show the drive glyph with device/filesystem on hover, up from a volume root returns to the list, an unreadable table leaves `Home` and `/`, and pure parser tests cover the synthetic table and the empty case |
| 0.0.861 | **done** — the side panels open at the width the owner works at: a fresh layout gave the left panel 300 points and the right 336 while the working layout had settled at 430 and 400, so `LEFT_WIDTH` and `RIGHT_WIDTH` are the opening widths, the splitter test reads the constants instead of the literals 324 and 360, and a saved layout keeps its own widths because only a first run or a reset takes the defaults |
| 0.0.862 | **done** — the startup log test runs from any checkout: it searched the whole file for `one`, and the log records the working directory, so a clone under `/tmp/clean-clone` failed; the test now compares each line's message without its `[+N ms]` prefix, asserting the first message, the truncation of the previous launch and the `one` note, and the full `window: outer: device lost` chain, so no checkout path can satisfy a marker by accident |
| 0.0.863 | **done** — the i18n crate lists only what it uses and the gate runs machete: `fluent` sat beside `fluent-bundle` without a use, so `cargo machete crates/i18n` failed; the entry, its lock entry and the README line are gone, and `run_cargo` removes the inherited `CARGO_PKG_NAME` that made `cargo machete --version` read `machete` and `--version` as directories, so an installed machete is checked instead of being silently skipped |
| 0.0.864 | **done** — the tools find a build made with `CARGO_TARGET_DIR`: `xtask legacy`, `conformance --local` and `conformance --external` hard-coded `target/debug/etcharion-app`, and `packaging/windows/build.sh` hard-coded the MSVC target path, so an external target directory produced "build the app first" beside an existing binary; `xtask::target_dir` resolves the variable (relative against the workspace root) or `<root>/target`, all three call sites use it, and the script resolves the same directory before checking the exe |
| 0.0.865 | **done** — `--version` and `-V` are commands: they fell through to the command table, printed the usage and exited 2, while only the bare `version` worked; `command_of` maps all three spellings to `Command::Version`, the usage line names them, and the CLI test covers each; the README, `docs/shell.md`, `docs/windows.md` and the installer README promise only `version`, `--help` and `gpu-probe --list`, so they needed no correction |
| 0.0.866 | **done** — the pages describe the shipping program: the front page names Linux and Windows 10/11 x64, the DX12 fallback, the Linux build packages and the startup log, and lists the Trim modes, Help, About, the volume list and the Windows build; `docs/shell.md` takes the 430/400 panel widths and drops the removed still diagram; `TRADEMARK.md` separates the GPL grant on the logo files from the trademark right, the assets README describes the single `icons.zip`, the package README says Vulkan then DX12, the docs index gains the DFM guide, first-run guide and robustness queue, and the roadmap drops its stale 0.0.124 list; `ETCHARION_LANG` runs through `language_of`, so an unknown language opens in English instead of exiting |
| 0.0.867 | **done** — CI and its description agree, and the tree has a privacy gate: `AGENTS.md` and `docs/benchmarks.md` say what actually runs (lint/test, conformance, KiCad on PR and weekly, legacy, snapshots, Windows check on PR, hygiene, weekly bench that uploads criterion, manual `fuzz-campaign` before a release), the duplicate `deny` job is gone and `deny.toml` reads the Windows graph too; `cargo xtask check-public` refuses `docs/ops.md`, `fixtures-private/`, planning and mockup paths, `*.internal.md`, absolute home paths on Linux and macOS and the private scratch directory outside synthetic test values, stray archives and files above 1 MiB, and the hygiene job rejects a change that touches a private path family; the scratch paths in the metrics log and roadmap and the private NSIS path in `build.sh` are gone |
| 0.0.868 | **done** — the Windows package has one version source: `build.sh` renders `etcharion.rc` with `@VERSION@`/`@VERSION_COMMA@` from `Cargo.toml`, the NSIS `VIProductVersion` is `${VERSION}.0`, the package README uses `@VERSION@`, both version blocks carry a real copyright line beside `GPL-3.0-or-later`, and `packaging/README.md` prints `<version>`; `cliff.toml` maps `build` commits and names no stage bound, and `CHANGELOG.md` Unreleased covers the last twenty commits |
| 0.0.869 | **done** — the remaining counts match the tree: `AGENTS.md` names the four snapshot baselines (mode chips, finding group, 3D above and below) and its documentation tree includes `help-guide.md`, `icons.md`, `security-queue.md` and `windows.md`; `docs/shell.md` names the real chapter-to-topic mapping, including the shared edit/draw/parts page, the split DFM and reports pages and the shell pages of their own |
| 0.0.870 | **done** — a black window after a Wayland suspend has a log and a way out: the surface policy records every non-`Success` acquisition with frame, adapter and size, the device-lost callback records wgpu's reason, focus/occlusion and frame-gap transitions are written, and a watchdog records a stopped frame loop; `Recovery` maps `FocusLost`/`FocusGained`/`Suspend`/`Resume`/`PresentFailed`/`DeviceLost`/`Rebuild` to `Nothing`/`Repaint`/`RecreateSurface`/`RecreateResources`/`ShowOverlay`; resume and focus regain rebuild `BoardGpu`, label buffers and the glyph atlas from a board snapshot once per event, `View → Rebuild GPU resources` and `Ctrl+Shift+G` do the same on demand, and a device-lost panel keeps the rest of the interface live. A lost Vulkan device still needs a restart: eframe 0.36.2 has no device replacement, and the log says so |
| 0.0.871 | **done** — DFM profiles are the user's, not the build's: `Profile::built_in`, `Profile::available`, both embedded JSON constants and the CLI identifier lookup are gone; the CLI takes `--profile <file>` (or the app store) and names both sources when it cannot find one, the UI starts with no selection, and delete leaves none. One template ships (Rezonit, retrieved 2026-11-26) with three service levels and four foil thicknesses; creating a profile resolves only the limits the engine reads, leaves the rest unset with a visible note, and records each value's template/level/foil or manual origin. A profile also carries IPC class 1–3, defaulted from the level (Базовый/Продвинутый → 2, Предельный → 3), shown in the wizard and the report header |
| 0.0.873 | **done** — the engine checks the rows the template publishes: `via.diameter` (only holes marked as vias), `copper.pth_clearance` (inner copper against plated holes), `copper.npth_clearance` (any copper against non-plated holes) and `copper.scored_edge` (0.400 mm when a `V-Cut` layer marks a scored job, otherwise the routed 0.250 mm); each finding names the value, the limit and the source. IPC-7525B fills a 0.66 area ratio for every class and `paste.area_ratio` measures it at the stencil thickness (or reports that it is unknown), IPC-2226A supplies a 0.75:1 microvia aspect whose depth the model reports as unknown, IPC-6012 class 3 adds an annular floor only where the template is silent, `paste_wall_nm` and the microvia land/range stay empty, the four text parameters are reported as unchecked because the model has no text metrics, and the report header adds the template and level |
| 0.0.874 | **done** — the DFM profile page groups limits by provenance (template with level and foil, IPC editions and class marked secondary, manual, not checked with a reason), editing a value records `Manual` and moves it, changing the class re-fills only `IPC-…` rows and clears a floor the new class no longer cites, the DFM header prints template, level and class, and the DFM job takes the stencil thickness from the stencil settings |
| 0.0.875 | **done** — a typed coordinate moves the pointer once, not on every readout frame: the X/Y card writes the pointer's position before drawing the field and no longer treats that write as an edit, the camera follows a drag or a typed figure while the edit is held, and the pointer moves on commit (Enter, drag release, focus loss), never while a button is down. `WarpGate` allows one warp per edit, drops a request instead of queueing it, ignores the two frames a helper's move is arriving, and switches the helper off for the session after two non-arrivals; the wlrctl/ydotool helper is now opt-in in Preferences → Input (default off), and every warp decision, helper answer and landing is written to the startup log |
| 0.0.876 | **done** — the panel jitter has a trace instead of a guess: `ETCHARION_POINTER_LOG=1` writes position, delta, canvas/layer/panel, buttons, gate state and every `CursorPosition` command per frame to the startup log, and `ETCHARION_NO_POINTER_WARP=1` refuses the gate, the built-in command and the helper in one switch. The audit behind it finds no grab or pointer constraint in egui/eframe, and no panel that reflows its content on hover; the switches are documented in `docs/shell.md` and tested |
| 0.0.877 | **done** — an idle window draws nothing: the unconditional `request_repaint` at the end of every frame is gone, and each animation or wait asks for its own frames (help clips 16 ms, load/write and browser cards 100 ms, scene and net workers 50 ms, About confirmation after a second, a pointer warp through its quiet frames, the panel-tab drag after a state change); `--frames N` still renders exactly N, and the GPU watchdog wakes only a loop that owed a frame, so the 30-second idle wake no longer reads as a suspend and rebuilds the board. Measured on the owner's machine: 600 frames and 17.9 % CPU per ten idle seconds before, 0 frames and 0.3 % after |
| 0.0.878 | **done** — `copper.pour_spacing` tells a connection from a short: a zero gap is reported only when both objects carry known, different nets, an unattributed touch is copper the pour owns, and a stroked trace points the finding at its edge where the pair meets. On the owner's 2 × 2 panel the rule falls from 12 findings to the 4 genuine 0.1 µm overlaps between different nets |
| 0.0.879 | **done** — the Rezonit mask allowance is a minimum: creation fills only `mask_expansion_min_nm`, the maximum stays unset, and `mask.expansion` compares both sides with a 2 µm rounding allowance while still reporting a negative expansion; a stage-1 profile keeps its mirrored value on disk and the rule treats the template-sourced maximum as unset. On the owner's panel the rule falls from 1462 findings to 216 |
| 0.0.880 | **done** — clearance and a short are separate: copper is grouped per layer, same-group and same-net pairs are connections, a group carrying two nets is one `copper.short` naming both, and unattributed copper is one info line. Mask rules use the same groups, so an opening exposing its own pad is silent. On the owner's 368-net panel `copper.spacing` falls from 298 sites at 0.0002 mm to 176 at 19.956 µm, and the mask rule from 242 sites at 0.0000 mm to 64 at 35 µm |
| 0.0.881 | **done** — a short needs an imported net: `Netlist` and the DFM report carry `NetSource`, the header prints `Nets: 368 extracted` or `imported`, extracted nets emit no `copper.short` and collapse their disagreeing groups into one `copper.junctions` info row with the count, while imported nets report two touching names as one named short and same-name copper stays silent. Clearance keeps firing between distinct connectivity groups, so on the owner's panel the 28 extracted «shorts» become one 28-junction info row and the 176 spacing and 64 mask sites stay unchanged |
| 0.0.882 | **done** — a DFM finding marks the copper it compared: locating a row queries the pick index around the site and both ends of the measured pair within the finding's limit (capped at 1 mm), paints each object with a light tint and an accent rim at least 1.5 pt wide, and lists the first five in the card by kind, D-code or width, absolute centre and `.N` net, with «…и ещё N» for the rest; a hidden finding layer keeps its camera target and says the layer is hidden, a stale report finds nothing, and Escape drops the mark |
| 0.0.883 | **done** — the copper selection is visible on a pour: the select tool now tints and outlines the selected objects with the same marks a finding uses, at a rim of at least 1.5 pt at every zoom, while the bounding-box overlay follows the preference upwards but never below 1.5 pt; the old hairline box sat on the copper edge with no fill and disappeared over a pour or at a fit zoom |

## Stages

| Version | Scope | Accepted when |
|---|---|---|
| **0.0.1** | Workspace, `model`, `gerber`, `excellon`, window, wgpu viewer | a real board opens; 1M objects at 1080p full fit holds 60 FPS; the discrete GPU is selected explicitly and reported in About |
| 0.0.2 | `columnar`, tiles, LOD, selection, measurement, D-code labels | a pick lands on the clicked object in a 1M-object board; a fit frame builds under 30 ms |
| 0.0.3 | Layer, drill and aperture tables; layer properties; themes; `.etcharion` v6 read and write | at the time, a project written by Rust opened in the Python oracle and the reverse; the oracle has since been removed (ADR 0013), and the archive is checked by round-trip and the frozen corpus |
| 0.0.4 | Editing: transforms, apertures, undo/redo, tool-first picking, vertex tools | a typical CAM repair runs end to end in the new UI |
| 0.0.5 | Booleans, offsets, pours, Gerber and Excellon writers | output was byte-identical to the oracle across the corpus at the time; the corpus is now frozen as a change detector, and correctness comes from `standards/` and the KiCad DRC (ADR 0013) |
| 0.0.6 | ODB++ and IPC-2581 read and write | round-trip loses no layer, drill, net or stackup entry |
| 0.0.7 | DFM engine, JLCPCB and Rezonit profiles, streams, Error Explorer | the report matched the oracle on the corpus at the time; the oracle is gone (ADR 0013), and DFM outcomes are checked by cited `standards/` requirements and cases |
| 0.0.8 | Panelization, fiducials, venting, V-cut, mouse bites | a panel exports and passes panel DFM |
| 0.0.9 | Stackup and materials, 3D preview on wgpu | stackup edits persist and feed DFM and 3D |
| 0.0.10 | Netlist extraction, IPC-D-356 comparison, test points | extracted nets matched the then-Python netlist; the oracle has since been removed (ADR 0013), and nets are checked by round-trip and the frozen corpus |
| 0.0.11 | Libraries: apertures, stencils, parts, symbols | the editors work without editing files by hand |
| 0.0.12 | CLI, automation recipes, API, JSON schemas | every Python CLI command was reproduced at the time; the Python oracle is no longer part of the tree (ADR 0013) |
| 0.0.13 | Ribbon, workspaces, command palette, in-app help | a user can customise the ribbon and finish core flows by keyboard |

The acceptance rows above record how each stage was judged when it closed. The
Python oracle they name no longer exists (ADR 0013): the corpus under
`tests/legacy/` is frozen as a byte-change detector, and independence comes from
the cited requirements in `standards/` and the KiCad DRC in `cargo xtask
conformance --external`.

## Decisions

- **Columnar and cli retired (0.0.53).** Both crates were headers with no code;
  ADR 0005 records the removal and ADR 0003 remains as the design.
- **Tiles deferred (0.0.2).** Tiling was in the stage scope as a way to skip
  draws. Measurement showed the frame is not draw-bound at the boards we have,
  and the vertex-shader level of detail removes the sub-pixel cost that tiling
  was meant to address. Tiles return when a board appears whose off-screen
  geometry dominates the frame.

## Open work

The consolidated list is kept privately by the maintainer, not here. The
enumeration that used to follow stopped at 0.0.124 and named windows and
commands finished hundreds of stages ago; it is removed instead of being kept
as a false plan. This file records what each stage accepted, not what is left.

## Rules

- A stage is not "mostly done". Its acceptance block is met or the version does
  not move.
- The roadmap is updated in the same commit as the behaviour it describes, and
  so is [metrics-log.md](metrics-log.md): one stage row here, one entry and one
  table row there. A version that exists in only one of the two files is a docs
  bug, and 0.0.116–0.0.119 were exactly that until it was fixed.
- Work discovered inside a stage but outside its scope becomes a follow-up line
  under the next stage, not a silent expansion.
- Performance acceptance is a measured number on a named machine, recorded in
  [benchmarks.md](benchmarks.md).

## Python roadmap mapping

The previous roadmap (phases `0` … `8L` plus `8U`) was fully burned down in the
Python implementation. This table covers only the old phase names and the stages
they map onto; the stages themselves are in Status above.

| Old phase | New stage |
|---|---|
| 1 viewer, 8K native parser | 0.0.1 |
| 8L array model | 0.0.2 |
| 5A editing core, 8A layer semantics | 0.0.3, 0.0.4 |
| 5B booleans, 8B.1 export | 0.0.5 |
| 5C import, 6 connectivity, 8B.2–8B.3 | 0.0.6 |
| 3 DFM, 8E streams | 0.0.7 |
| 4 panelization, 8F | 0.0.8 |
| 8G stackup, 7 preview | 0.0.9 |
| 8C netlist, 8J test data | 0.0.10 |
| 8H editors | 0.0.11 |
| 8I automation | 0.0.12 |
| 8U interface | 0.0.13 |
| 0.0.872 | **done** — a capability form a fabricator can fill in: `docs/fabricator-template.md` asks for copper, hole, mask, silkscreen, paste, board and panel limits with a unit per value and a column per service level and copper foil, the three answers that matter most (assumed IPC class, most common rejections, where the published table lives), and the minimum JSON profile with the rule that an omitted key means "not checked" rather than "unlimited"; README links it beside the DFM guide, and the bundled template stays one shop's example rather than a shipped profile |
| 0.0.886 | **done** — the DFM guide says what is not a defect: off-centre pad entry, two shapes of one conductor touching, mask allowances the fabricator compensates in CAM, and absent assembly data are not errors, while different nets closer than the profile, touching different nets, narrow traces, small rings, drills and vias out of range and aspect above the limit are; one table, one rule of thumb, and the note that a finding between the two is a question for the fabricator |
| 0.0.887 | **done** — waive by rule and layer in one action: the `×216` count on a rule row opens a menu that accepts the rule on one layer or on every layer with the same reason a single finding asks for, stores one entry (`rule`, optional `layer`, `profile`, `reason`, `created`, `count_at_time`) instead of one per finding, and keeps the header honest with `49 errors · 429 warnings · 216 waived`; waived rules stay listed dimmed with their count and their own un-waive, a different profile does not match, two layers coexist, old single waivers still load, and clearing removes both kinds after one confirmation |
| 0.0.888 | **done** — a pad's ring is closed when it is measured: flash and region outlines gain the edge from their last point back to their first, which `windows(2)` dropped. That edge is a diagonal on a rotated rectangle, so a trace crossing it measured to the far side of the pad and a 0.25 mm stroke left a phantom 19.956 µm gap. On the owner's panel `copper.spacing` falls from 176 sites (19.956–98.901 µm) to none and `mask.copper` from 64 sites (35–67.329 µm) to none; a genuine 20 µm gap beside the same edge still fires, and the pads now join their traces in connectivity (`copper.junctions` 28 → 36, unattributed objects 8 → 24) |
| 0.0.889 | **done** — a DFM finding carries its board layer index: rules that have the index attach it beside the name, `assembly.missing`, `assembly.component_outside` and board or panel rules carry no layer at all, and the card resolves visibility and marked objects by the index instead of an exact name. A layer that is genuinely hidden still offers Show all layers, a missing layer says the report is older than the board, and a component or board finding says it looks at components or the whole board and marks only the site; a stale name-only report falls back to a case-insensitive match |
| 0.0.890 | **done** — a mask opening matches the pad it exposes, not a trace crossing the box: `best_match` required container or contained outline, prefers a flash over a trace or region, then takes the smallest per-side difference; a clear-polarity object is skipped as a hole in the film, not an opening, and a negative expansion says a mask-defined pad is intentional. On the owner's 2 × 2 panel `mask.expansion` falls from 228 findings (−0.583 to +0.0229 mm) to 24 (−0.370/−0.360 mm), all mask-defined RF filter ground windows, and the report from 449 to 245 |
| 0.0.891 | **done** — customer folders stay out of the interface: `--no-recent` on a bare launch or `view` records no path for the session, `ETCHARION_PRIVATE_ROOTS` drops any path equal to or under a listed folder from the recent lists, the browser history, the startup log and every layout write, a stale entry disappears as the layout is read, a sibling that only shares a prefix is unaffected because comparison is by component, and the status line and log say "a private job" rather than the path. It is a courtesy, not a security boundary |
| 0.0.892 | **done** — a via keeps its flashed pad: an ODB++ symbol dimension is a whole micrometre, so a 0.5 mm pad written as `r499.999` becomes 500 µm instead of 499.999 µm, and a 0.2 mm drill leaves the 0.150 mm ring the file means. On a customer 10-copper-layer job with 2 546 drill hits `drill.annular_ring` falls from 1 171 (1 162 at 0.149999 mm, 9 at 0) to 9, all genuine zero rings that the IPC-2581 export also reports. A hole with no copper at its centre now reports `drill.no_pad` instead of being skipped or read as a zero-width ring |
| 0.0.893 | **done** — an ODB++ job names its nets: `eda/data` lists each net's features by layer and file ordinal, the reader keeps that ordinal while building the layer and writes the name to the object's `.N`, and a feature named twice is left unattributed and counted once. The DFM header moves from `Nets: 233 extracted` to `Nets: 634 imported` on the customer job; the names expose 5 041 clearance sites the extractor had merged through a pour, and no `copper.short` appears |
| 0.0.894 | **done** — an IPC-2581 document names its copper: a `Set net` around layer features and a `PadStack net` around a component's pads give every pad, line, polyline, arc and region the innermost name as `.N`, `No Net` is not a name, a contradictory nested scope is counted once and the innermost kept, and loose pads are named after the layer merge so their attribute pool survives. The DFM header moves from `Nets: 223 extracted` to `Nets: 634 imported` on the customer document; the names expose 5 452 clearance sites and no `copper.short` appears |
| 0.0.895 | **done** — DFM uses the names the file states: `imported_nets` maps each copper object's `.N` name to one id and marks the source `Imported`, the CLI and the UI DFM job try it before the extractor, and the header says `Nets: 634 imported`, `Nets: N extracted` or `Nets: not checked` according to what the run had. On the customer ODB++ job and IPC-2581 document the header moves from 233/223 extracted to 634 imported; `copper.spacing` sites go from 236/244 to 5 041/5 452 because a pad in a pour's clearance hole no longer shares the pour's extracted id, the junction info rows fall silent, and no new `copper.short` appears |
| 0.0.896 | **done** — a measurement at the minimum is the minimum: `CLEARANCE_TOLERANCE_NM` is 1 µm and every rule that compares a measured value with a minimum passes a value within it of the limit, while maximum checks stay exact. The allowance is ten times the 100 nm Gerber grid and below a fabrication step; on the customer IPC-2581 document `copper.spacing` falls from 2 449 sites to 250, the remaining ones all at least 2.258 µm short, so the 20 µm and 9.1 µm clusters still fire |
| 0.0.897 | **done** — a Gerber object net is imported: `%TO.N` is attached as `.N` to every flash, draw, arc and region created while the attribute is in force, `%TD*%` clears the set and `%TD.<name>*%` deletes one entry, the first comma-separated field is the name with `\u002c` and quotes kept verbatim, and a malformed `TO` command is skipped into `ParseStats::attribute_errors`. The DFM marks a file with any named copper `Imported`, reports a short with both names, and lists each unnamed conductor as `copper.unattributed`; a file without `%TO.N` still prints `extracted` |
| 0.0.898 | **done** — a resume that cannot be seen restarts the process: a frame gap of 60 s or more, measured on the wall clock as well as the monotonic one, logs `resume: gap N s` and rebuilds `BoardGpu`, the scene buffers, the labels, the glyph atlas and the paint callback once. `relaunch.rs` then decides: an unmodified board reopens from its saved path, a dirty board or one without a path is written to `~/.local/state/etcharion/recovery-<unix-seconds>.etchio` first and the child opens that, an empty window stays, and a process started with `ETCHARION_RECOVERED=1` only rebuilds. A relaunch is attempted once per process and once across the recovery; an empty window and a modal entry over a dirty unsaved board are excluded, the latter with `renderer restarted` in the status bar. The present result is not observable through eframe 0.36.2, which is why a new process is the honest answer |
| 0.0.899 | **done** — a relaunch waits for the compositor: the resume is rebuilt immediately but the child starts only after 4 s of frame clock and a focused, visible window, because the first attempt spawned during wake and produced a second black window. The child carries `ETCHARION_RECOVERED=<unix-ts>`; a small `relaunch.count` beside the layout permits two relaunches per suspend (parent + child), the child uses its extra attempt when it sees no focus for 10 s or a second ≥60 s resume, and a third process is blocked and logged. `View → Restart the renderer` (`Ctrl+Alt+R`; `Ctrl+Shift+R` is rotate-anticlockwise) always spawns on the same board, writes a recovery copy for dirty work, and logs `relaunch: manual`; every automatic decision logs `relaunch: waiting`, the reason and delay, or `relaunch: blocked` |
| 0.0.900 | **done** — a resume is clock skew, not silence: the detector compares the wall-clock and monotonic gaps over the same interval and declares a suspend only when the wall clock runs at least 60 s ahead, because a background window that owes no frame grows both clocks by the same amount and must neither log `resume:` nor relaunch. A real resume logs `resume: gap N s (monotonic M s)`; the 4 s focus wait, the two-relaunch cap and `Ctrl+Alt+R` are unchanged. `CLOCK_BOOTTIME` is unavailable without a direct `libc`, so wall-minus-monotonic is used and the NTP-step caveat is documented |
| 0.0.901 | **done** — an IPC-D-356A test netlist names a Gerber set: `--netlist` reads `317` and `327` records with the access layer, µinch or micrometre units, `N/C` as no net, UTF-8 or Latin-1 names, a 5 µm pad tolerance, a counted ambiguity and a 1 000 000-record cap, and writes each name into the matched pad's `.N`; a folder with exactly one file whose head names the format is used without a flag. The header says `Nets: N imported (netlist)`, unmatched records are `netlist: N pads did not match the artwork`, a disagreement with the artwork is one `netlist.conflict` warning, and `N/C` pads stay `copper.unattributed`. On a customer Gerber set the header moves from 1 669 extracted to 634 imported with no short, matching the ODB++ job's net count; the finding totals still differ because the folder carries six copper layers and no drill while the ODB++ job carries ten and names every feature |
| 0.0.902 | **done** — a netlist name reaches the copper that touches its pad: after the IPC-D-356A pads are named, the DFM's connectivity groups give a single name to every pad, trace, arc and region in the conductor, a through hole names its pad on every copper layer, a negative plane is skipped because its flash is a clearance, and a group with an artwork name and a netlist name becomes one conflict that keeps the artwork's name and says which met. The header says `Nets: N imported (netlist, propagated)` and the report names the isolated conductors and their kinds. On the customer Gerber folder unattributed objects fall from 23 695 to 7 788 and spacing sites from 6 084 to 5 996; comparing with the ODB++ job, unattributed and pour spacing match exactly, while the four inner signal layers keep 1 209 extra spacing sites because the folder has no NC drill and propagation cannot cross layers |
| 0.0.903 | **done** — the DFM panel attaches an IPC-D-356A netlist: its row names the file or `нет` and offers `Выбрать…`/`Убрать`, the picker filters `.ipc`, `.d356`, `.net` and `.txt`, and a file without the header is refused with the reader's message. Attaching re-runs an open report or arms `Run DFM`; opening a folder with exactly one netlist attaches it and says so, while two are listed in the picker without a guess. The file is parsed beside the board and applied to a copy for each run, so `Убрать` returns to `Nets: N extracted`; the header and row share `Report::net_summary` and the row adds matched, unmatched, unnamed and skipped counts. No archive field is added: a saved project keeps only the board and the file is re-attached after reopening |
| 0.0.904 | **done** — conductor spacing follows IPC-2221B Table 6-1 through two profile rows: `voltage_v` (0 = ignore) and `conductor_condition` (B1 inner, B2 external bare, B4 external coated; default B4). A pair takes `max(profile spacing, IPC limit)`; inner copper is B1, masked outer copper B4, an outer pair touching a mask opening B2, and an outer side with no mask or an unprovable gap also B2 because the model cannot show the web covers it. The finding names the column, voltage and value, and the header prints `Spacing: profile 0.150 · IPC-2221B 2.50 (B2, 325 V)` when the IPC limit governs. Twelve tests pin 0 V, 48 V in each column, 325 V, 1000 V, the old-profile defaults, the inner-layer override and an exposed outer gap; a 1000 V B4 pair is 2.325 mm, since 0.80 mm is the base row, not 2.50 mm. A per-net voltage still needs a model change and an ADR |
| 0.0.905 | **done** — a net carries its own peak voltage: `Board::net_voltages` maps the `.N` name to volts, `board.net_voltages` writes it beside `object_nets`, and `VERSION` stays 6 because the object is optional (ADR 0015, `docs/formats/project.md`). A spacing pair uses `max(profile.spacing, IPC(|V_A − V_B|))` when both nets state a value, the known magnitude against zero when one does, and the profile-wide `voltage_v` only when neither does; a pour takes the same pair limit and the finding names the pair and difference. The Info card edits the value with three decimals as one history step, and a change marks the DFM report stale. Five DFM tests pin 240 V against ground, 240 against 235, one known and one unknown, both unknown, and a pour pair; the model, project round trip and ops undo each have their own test. A value of 0 is not stored, so ground is an absent entry |
| 0.0.906 | **done** — a drill hit's layer span is derived instead of stored: every copper flash whose centre is within 5 µm of the hit is a pad on that layer, the first and last such layer in stackup order are the span, and the depth is the sum of the stackup rows strictly between them. Solid copper is found by an exact coordinate map and the 5 µm search is the fallback, so 2 000 vias cost about 63 ms in the debug test profile. One pad or none reports `no span`; a span with no linked stackup row or a zero thickness reports `unknown depth (no stackup)`; a measured ratio above `microvia_aspect_max` is an error naming the span, depth, diameter and ratio. Five tests pin L1–L3 (0.235 mm), one pad, all layers (0.370 mm), a missing stackup and a blind L1–L2 over 0.1 mm (0.67:1); the annular-ring rule already matched pads by point and is left alone |
| 0.0.907 | **done** — `drill.annular_ring` judges each copper layer against its own limit: top and bottom use `annular_nm`, an inner layer uses `annular_multilayer_nm` when set and `annular_nm` otherwise, and the finding reports the worst `ring − limit` with that layer's name, index and limit. An outer 0.030 mm ring now fails a 0.050 mm external limit on a multilayer board even though the 0.025 mm internal limit would pass it; an inner 0.020 mm ring fails at 0.025; a hole with a good outer ring and a thin inner one reports only the inner layer. `Profile::resolve` no longer substitutes `annular_multilayer_nm` into `annular_nm`; trace width, spacing and the smallest drill still resolve per board. The two-layer test keeps both sides at the external limit, and the IPC-6012 class-3 fallback, already 0.050 external and 0.025 internal, needed no change |
| 0.0.908 | **done** — `stackup.dielectric` reads the press-out dielectric rows between adjacent copper layers against the IPC-6012F floor: class 2 and 3 default `dielectric_min_nm` to 0.065 mm (2.56 mil) when the field is absent, class 1 stays 0, and an explicit 0 disables the check. A drawing first released before 2024 keeps 0.090 mm only by raising the field by hand; the profile page says so beside the row. The rule reports the thinnest offending row with its copper pair and the limit, and a missing stackup or a zero-thickness dielectric row becomes one info row, `stackup has no dielectric thicknesses`, rather than silence. Seven tests pin 0.060/0.065/0.066 mm, the class-1 silence, the class-3 default, a raised 0.090 mm field catching a 0.080 mm row, and the two info cases. The value is a secondary source and the provenance string says `(secondary)` |
| 0.0.909 | **done** — `via.microvia_land` checks a derived microvia against NCAB's HDI guideline: the capture land is the pad on the outermost layer of the span and the target land the pad on the innermost, compared with `microvia_capture_min_nm` and `microvia_target_min_nm`, while the drill is compared with `microvia_diameter_min_nm`–`microvia_diameter_max_nm`. Every field is optional and only a set field fires; a non-circular land is skipped. A span that is `no span` or `unknown` becomes one counted info row, not one per hole. The values are one fabricator's class-dependent guideline, not IPC, and the provenance string says `NCAB, class N` when a template carries the rows and `manual` after a hand edit. Six rule tests pin capture 0.300/0.350, target 0.300/0.350, a 0.120 mm drill against 0.080–0.100, an unset range, and the counted no-span row; a template test pins the provenance strings |
| 0.0.910 | **done** — no template is compiled into the DFM library: `Template::rezonit`, `Template::all`, the `include_str!` and `crates/dfm/templates/rezonit.json` are gone. A template is read from a file with `Template::read` and validated by `Template::from_json`; unknown keys are ignored, a missing `rows` array is an empty table, `id`, `name` and a non-blank `source` are required, and a zero or duplicate `foil_um`, a negative or non-finite level, an unknown unit or an empty `values` array is refused with the row and field named. The example is now data at `docs/templates/rezonit.json`, unchanged with its source and 2026-11-26 date; the crate tests and the benchmark read it from disk. Four tests pin no template without a file, the example's rows and provenance, a blank source and a malformed value |
| 0.0.911 | **done** — the profile window owns the template store: `TemplateLibrary` lists `~/.config/etcharion/dfm-templates/*.json` beside the profile book, imports a typed path by validating with `Template::from_json` and copying it to `<id>.json`, and deletes one by identifier without touching profiles. The creation wizard offers `Empty profile` plus installed templates, a delete button per template and an import row; with none installed it says how to add one and names `docs/templates/rezonit.json` and the fabricator form as text, not a fetching button. A profile whose template file is gone keeps its recorded id and shows `template no longer installed`. Four library tests pin the empty store, the example import with rows, a blank `source` refused before writing, and deletion leaving the profile intact; a window test pins the origin note and the filled 0.200 mm trace width |
| 0.0.912 | **done** — the DFM profile window is two columns: it opens at 780 × 620 (minimum 560 × 620, maximum 1040 × 900), remembers its target in `layout.json`, and stacks the columns below 720 points instead of widening. The left column is the identity (name, installed templates plus an empty profile, Import…, one delete per template, level, foil and IPC class as one-line rows); the right column is the summary of the limits that will apply, grouped by source with a count — template naming the template, level and foil, IPC naming the edition and class, manual, and not checked — and recomputed from the chosen template, level, foil and class without writing the draft. An unset limit reads «not checked» rather than being omitted; editing keeps the drag fields and moves a changed row to manual. `Esc` cancels and `Enter` saves when no text field has focus. Seventeen tests pin the two sizes, the narrow stack, the source counts for a template and an empty profile, a level and foil preview that leaves the draft alone, the unset rows, the missing-template note, the dirty note, Save/Cancel and the two keys |
| 0.0.913 | **done** — the DFM profile window chooses a template instead of asking for a path: **Choose…** opens the shared browser filtered to `.json`, the row shows the chosen file name (or «a private file» under a private root) and only then does **Import** validate and copy it, while a small «or paste a path» toggle keeps the typed path for a session without a pointer and a `.json` dropped on the window fills the row. An untouched row says «No file chosen», prints no read error and does not import; the empty state says «No templates installed — import one, or start from an empty profile» and keeps `docs/templates/rezonit.json` as plain text. Every scroll area draws at `scroll_content_width`, so right-aligned values and counts clear the floating bar at 780 and in the 560 stack. The three service-level chips sit on one row with the chosen level's note under it and wrap rather than widen. Eight new tests pin the picker import, the file name, the private name, the quiet untouched row, the empty state, the width kept clear, a right-aligned value against the bar, the shared baseline and all three chips at 560 |
| 0.0.914 | **done** — the DFM dock reads as a report: `DFM · profile · 0 errors · 236 warnings · 9 info` with severity-coloured numbers, `not run` and one **Run DFM** before a report, and **Checklist** beside the run after it. Limits are a table of the editor's 29 rows with a `template`/`IPC`/`manual`/`not checked` source column, a `17 template · 1 IPC · 0 manual · 11 not checked` line and rows that open the profile window; the netlist is one count-and-source line (`634 imported (netlist, propagated)` or `368 extracted`) with Attach/Replace and Remove in a menu; findings filter by severity, name the waived scope and rank the top three rules. The footer stays outside the scroll at `38063 objects · 11 layers` with the stale note, the header takes two lines below 340 points, the source column moves into the tooltip there, and 14 tests pin the header states, counts, sources, netlist line, ranking, both clicks, the footer and both widths |
| 0.0.915 | **done** — the DFM dock keeps its setup before a run and follows the mockup's narrow layout: `Report · checked 2 min ago` / `Report · not run` sits above the title, and Profile (origin chips, the source summary, or **New profile**), Netlist, Limits and Findings (`Run DFM to see findings`) are drawn whether or not a report exists. At 300 points the limits rows take two lines with `● template` / `● IPC-6012F` under the value instead of hiding it in a tooltip, while 430 keeps the three columns; headings are sentence case and section spacing follows the mockup. Five new tests pin the no-report sections, the source summary, sentence-case headings, the kicker age and the origin chips; the narrow-source and width tests were rewritten for the visible label |
| 0.0.916 | **done** — the DFM dock is two states: `DFM · profile · not run` with one **Run DFM** and a closed **Setup** before a report, then the severity-coloured counts, the `12 waived · 3 rules · 2 layers` scope, the top three rules by count and **Open checklist** / **Run DFM** / **Waive…** after one. Setup remembers whether it is open, summarises the limit sources and netlist, and expands to the profile chips and actions, the sourced limits table and the netlist file and actions; with no profile it offers **New profile** while closed. At 300 the summary wraps and the result actions stack, no row leaves the dock, and the footer keeps the board line and stale note. 18 panel tests pin both states, the closed and open Setup, its persistence, the last-run age, no profile, the rule order, both filters and both widths |
| 0.0.917 | **done** — the DFM dock follows the mockup in both states: the header is `DFM`, a `not run`/last-run-age/`current`/`stale` pill and `?`; before a run the hero is `DESIGN FOR MANUFACTURING`, `Ready to check` or `No profile yet` with **New profile**, one meta line that names only what is known, one full-width amber **Run DFM** with `18 checked limits · 38063 objects · 11 layers` under it and one note for attached, extracted or missing netlist; Setup starts closed and summarises `17 template · 1 IPC · 11 not checked · 634 imported`. After a run the kicker is `LAST RUN · 2 MIN AGO`, the counts are three bordered cards, the waived line names its rules and layers, the top three rules carry their layers and severity, **Open checklist** and **Waive…** share a row at 430 and stack at 300, and the re-run lives in the open Setup; the footer repeats the header's `no report`/`current`/`stale` state |
| 0.0.918 | **done** — the DFM dock matches the mockup's v3 details: the before-run meta reads `Custom 1 · Rezonit Advanced · 35 µm · IPC class 2 · 17 template · 11 not checked · 634 nets imported`, with the template and its level as one phrase instead of two dot-separated parts; the result's **Open checklist** is the mockup's solid amber step, 29 points high, and its label stays centred when the two actions stack at 300; the waived scope uppercases its layers (`3 rules · F.CU, IN1.CU`); the count cards paint the 52-point field they reserve; the top rules start under their head and each layer line sits directly under its id; and Setup is the mockup's bordered field — field fill, 1 px border, 4-point radius, 33 points high, the summary indented under the label at 300 — whose whole row toggles, not only its title. One new test clicks the Setup summary; the filter and severity clicks, the closed default, both widths and both locales are unchanged |
| 0.0.919 | **done** — the DFM dock centres its before-run block the way the mockup's `justify-content: center` does: one top spacer of `((body_height − 210) · 0.45).clamp(0, 260)` carries the kicker, title, meta, the wide **Run DFM** with its hint and the Setup field as one block into the middle, and a short body gets a smaller share so Setup never leaves the body; a result stays pinned under the header. The waived line no longer wraps merely because the dock is 300 wide: the scope keeps the right-hand line while the measured count and scope fit, and drops under the count only when they do not; the Setup summary keeps the mockup's second, 19-point-indented line at 300. Two tests pin the centred before block and the top-aligned result, one pins a scope too wide for its row, and the 300 waived test now expects `12 waived` and `1 rules · F.CU` on one line |
| 0.0.920 | **done** — the DFM checklist has one visible filter state: the rule filter is a chip beside **Issues** (`assembly.missing ✕`) whose ✕ drops it, a severity button clears the rule and shows that severity across every rule with the report's totals (`Info 10` stays 10 beside a rule without info rows), a rule puts the severity back to **All**, **All** clears both, and the search narrows whichever filter is active. The finding card follows the list: any filter change empties it, a row removed by the filter cannot leave the previous rule in it, clicking a row or unfolding a rule fills it, and **Show all layers** and **Waive** act on that row only. The dock's top-rule click still sets the rule and opens the checklist |
| 0.0.921 | **done** — the test suite leaves nothing in `/tmp`: a scratch folder is a `tempfile::TempDir` (new dev-dependency of `dfm`, `ops`, `odbpp`, `project`, `ui` and `app`) rather than a fixed, process-named `etcharion-*` path that was cleaned up only on the success path. 68 test sites in 28 files were converted, and the model's one absent-path test needs no directory; two full runs leave 0 `etcharion-*` entries against 1 946 after a few runs before, and a `TempDir` is gone after a deliberate panic. The three production temporary paths (ODB++ extraction, print PDF, report text) are unchanged |
| 0.0.922 | **done** — the ribbon band is made by its content: the current mode's row is measured in a sizing pass from an empty child (not `ui.horizontal`, whose initial size is the offered width and which made DFM's band span the window), the band is that row plus the frame's 16-point padding, capped by the placement preference and clamped to the window less its 24-point margin, and it is centred by `screen centre − width / 2`. A short ribbon is compact and centred, a crowded one fills the width and no more, a row that still does not fit scrolls (DFM still folds into **More**), and an empty mode draws no band. Tests pin 1424 and 860 points, the crowded clamp and the empty case |
| 0.0.923 | **done** — a ribbon separator is a stored entry like a command: the factory lists place one at each group change, the editor's catalogue offers `— separator —` and inserts it before the last command, and the right pane draws it as its own row with grip, arrows and ✕. A leading or trailing divider is dropped, two in a row collapse, a command removed beside a divider takes it along, and the per-mode list keeps its separators through serde and a restart. Tests pin insertion, the refused ends, collapse, move, removal, the dangling case, persistence and the row width each divider contributes |
| 0.0.924 | **done** — Preferences gains an explicit Apply, and the actions that discard settings ask first: Apply writes `layout.json` now, shows `Saved · 14:32` in the window and status line, and is enabled only while the layout differs from the startup or last-Apply copy, so the automatic save does not hide the button; **Apply & close** writes and closes, and a failed write reports the error while keeping the old file and the change. `Reset all settings…` asks with a list of what returns to default, the ribbon's per-mode reset asks and offers `Undo`, and its all-modes menu asks. A settings file that fails to parse is renamed to `layout.json.broken-<timestamp>` before defaults are written and the window says where; an older-version file is kept the same way. `ribbon::adopt` only appends missing commands. Tests pin dirty/clean Apply, the confirmation and failure sentences, the failing write, reset confirmation and undo, append-only adoption and a full save/load field comparison |
| 0.0.925 | **done** — the ribbon runs the edits in every mode that has a board: `Move`, `Copy`, `Rotate`, `Mirror`, `Delete`, `Measure`, `Align layers…` and the datum `Origins` apply to CAM, DFM, Panel and Stencil, so the editor's `skipped` note tells the truth and a Stencil job can edit the paste it was cut from. Panel already ran the placement edits and DFM already ran `Move`/`Delete`; the commands that inspect copper geometry (Checklist, Extract nets, Net, Connect, Via, the three Focus tools and Draw trace), `Pour`, `Stackup`, `Oversize`, `Quick part` and `Report` keep their skip note with its reason. The applicability test pins the eight commands in all four modes and that each mode's factory list contains them |
| 0.0.926 | **done** — Stencil lists its paste and draws no parts: `LayerRow::on_stencil` decides by the coarse kind and the side, so copper and paste on the two outer sides are the mode's board, and `layer_row::stencil_indices` is the one list the panel, `visible_flags`, the CAM panel and the DFM table read — a board with top and bottom paste shows four rows in board order, one without paste shows its two copper rows, and a paste row carries the same visibility dot, type cell, name, colour swatches and object count as copper. Clicking a paste row makes it the drawing layer, and hiding it takes its objects off the canvas and out of picking until the dot brings them back. Parts have no place in Stencil: the frame, courtyard and references are not drawn, no parts row or parts switch is offered, the Parts window cannot open and a part cannot enter the selection, while CAM, DFM and Panel keep their own saved overlay state. Tests pin four rows against two, the hidden paste row and its flags, the absent parts overlay and switches, and a bottom paste trace moved, rotated, mirrored, copied and deleted with undo |
| 0.0.927 | **done** — a template import reports what it did and a broken file is never hidden: `TemplateLibrary` keeps a `TemplateEntry` per JSON file with its path, id, name and `error`, so a file that does not validate is listed as `rezonit-flex.json — cannot read: <reason>` with its own Delete action and cannot be chosen, while a valid file appears as before. A directory that cannot be read is reported once instead of showing an empty store. Import returns `Imported rezonit-rigid (18 rows)` or the reader's exact field/row refusal, keeps it in the window and mirrors it on the status line, clears the chosen path and reads the store back immediately; Delete takes the path, so a broken file can be removed and profiles keep their origin. Tests pin the import read-back, the blank-`source` refusal writing nothing, the broken file and its reason, its Delete, the unreadable folder, and deletion leaving a profile intact |
| 0.0.928 | **done** — an existing profile can be refilled from a template without losing a hand edit: `Template::fill_profile` writes only limits that are unset or whose source is a template or NCAB's guideline, keeps `Manual` and IPC values, leaves the profile's id, name and IPC class alone and records the new template, level and foil on every written limit. The editor's template, level and foil chips choose the fill source and **Fill from template…** reports `Filled 12 of 29 limits; 5 manual kept` in the window and on the status line; the fill is one profile-book write. Tests pin an empty profile filling, two manual values surviving with the reported count, and a second fill at another level rewriting only the templated values |
| 0.0.929 | **done** — Stencil's `New aperture` arms before it acts: `Pending::StencilAperture` collects flashes on top or bottom copper, refuses a silkscreen mark, a pour, an inner layer or a paste opening at the click with `stencil-aperture-needs-pad`, takes a collected pad back out on a second click, and a box adds every eligible pad inside it. The status line reads `Open stencil aperture: N pads · right-click to confirm · Esc to cancel`, the toolbar is active and the menu entry never waits for a selection; an empty right-click is refused with `stencil-aperture-empty`, a collected set opens the window and drops the arm, and `Esc` clears the set. Arming drops whatever was selected before it. Tests pin the route, both acceptance dimensions, the toggle, the box, the empty confirmation and the stale selection |
| 0.0.930 | **done** — the stencil aperture window owns its source: `StencilPasteUi::pads` carries the collected copper flashes the confirming command hands over, and `paste_source` reads the first entry, re-checks the layer and object against the board, and never touches `selection` or `multi_selection`; the pair/quad source, the source card and the size read the same list, and the seed path that copied a selected paste opening is gone. A fresh window holds no pads and no edit target, and the seed order is primary first. Tests pin the empty window and the order |
| 0.0.931 | **done** — Preferences → Tools never greys a ribbon row while it is dragged: `ribbon_editor::drag::RowDrag` keeps the gesture (the lifted entry, the index it started from and the index it would land on) as a pure value, `row_ink` is the one colour decision — a skipped command stays tertiary and italic, a changed one keeps its gold dot and icon, and only the row the drag lifted fades to `LIFTED_INK` 0.45 of its own colour — the hover fill and the drop line are painted from the row rectangle after the row's widgets, so neither depends on a widget's enabled state, and `RowDrag::settle` empties every field on the drop, on a release outside the list, on `Esc`, on a lost focus and on a mode chip switch, while the stored order only changes on a release; the row's own widgets are `ribbon_grip`, `ribbon_row_actions`, `ribbon_remove` and `ribbon_nudge`, shared by commands and separators. Tests pin the lifted row alone dimming, every other row's ink unchanged during and after the drop, a move keeping each row's own label, number and italic, `Esc` restoring the order and emptying the state, a skipped row still reading as skipped rather than disabled, and the absence of any `add_enabled`, `set_enabled` or `disable` call in the editor |
| 0.0.932 | **done** — a stencil datum is its own origin: `OriginKind::Stencil` sits beside Space, grid, film box and panel array but never follows Space, so setting either moves nothing else and an unset one reads `None`; `board.origins.stencil` is written and an old archive reads it as absent, so VERSION stays 6 (ADR 0016). In Stencil the datum command sets the stencil origin, the window names the origin it moves and offers a return to Space that does not erase Space, the Coords readout and Info card read from it when present, and the stencil export copies the paste layers by `-stencil_or_space()` and names the datum in the status line, the CLI text and `datum` in the schema. CAM, DFM and Panel keep reading Space. Tests pin the independent origins, the old archive, the round trip, Stencil versus CAM readouts, clearing back to Space, and the exported points with and without a stencil datum |
| 0.0.933 | **done** — the Preferences footer is one row: `Reset all settings…` at the left, **Apply & close** and **Apply** right-aligned, and the `Saved · HH:MM` confirmation next to a separator in the space between, elided to it and gone after six seconds without moving either side; a row too narrow for a 64-point slot leaves the sentence to the status line. **Apply & close** closes a clean window without writing, writes a dirty one before closing and stays open with the error when that write fails, while plain **Apply** keeps its dirty-gate. Tests pin the footer rects at 940, 860 and 520, a long failure's elision, the timeout, clean/dirty/failed close, and the existing fresh-`Layout` Apply read-back |
| 0.0.934 | **done** — Help has one type scale: `windows/help_type.rs` fixes title 17/24, section heading 12.5/18, body and numbered step 11.5/17, check caption 9.5/14, check line 10.5/16, term and meaning 10.5/15 and clip caption 9.5/14, with one 6-point gap after every block, 14 points before a section, a 22-point step column, the inline label at body size less half a point and a 600-point measure on every page. Every block is a `LayoutJob`, so a line height is the role's and not the font's accident; the page is drawn with `TextWrapMode::Wrap`, so a long word breaks inside the pane. A kittest renders Start and Limits and finds the first three blocks at the same `y` with the same sizes and line heights, another walks all sixteen pages and rejects any run outside the scale, and a 120-character word wraps inside 300 points. Command: `cargo test -p etcharion-ui --lib windows::help`, debug test profile; no fixture and no board; no timing, the numbers are the pinned geometry |
| 0.0.935 | **done** — Help reads in its own language: the `EN`/`RU` chips set `HelpUi.language` instead of `Shell::set_language`, one cached `Localizer` follows the chips, and the chips, search hint, topic list, page, check line and clip captions read it while the title, ribbon and panels keep the shell's; the search indexes the reading language, a topic change keeps the choice and the interface language clears it. Tests click both chips and find a Russian topic only through the reading localiser |
| 0.0.936 | **done** — a quoted Help label stays in the interface language: the guide's backticked spans are resolved through a value-to-key index in each locale and printed by the interface localiser, so a menu path, a command, a field or a status line keeps the operator's language while the prose follows the chips; a suffix and a key name without a key are handled. Tests pin the label, the path, the suffix and `Ctrl+I` in both locales |
| 0.0.937 | **done** — a layer row drags by its grip, its name or its body: `layer_row::row_area` and `RowGestures` fold the body, the grip and the name into one gesture, the grip and the name are registered after the row content so a selectable label cannot keep the drag, and a press on any of them lifts the row while a press-and-release on the same row is still a click that selects without moving. The drop reads `stack_order::drop_target` against the full row rectangle and `drag_move` refuses the same row, so a release anywhere on another row lands there and the move is one `move_layer` undo step. Tests pin a grip drag, a name drag, a click on the name, the same-row release, the row-rect drop and one undo restoring the order. Command: `cargo test -p etcharion-ui --lib layer_row::tests stack_order::tests`, debug test profile; no fixture and no board; no timing, the assertions are the pinned gestures |
| 0.0.938 | **done** — the board outline keeps its own layer row: `LayerRow::is_outline` finds the border and `stack_order::outline_rows` reports it in a plan, and the CAM/DFM/Panel panel keeps that row while a name filter narrows the stack, with its own visibility dot, type, colours and object count; Stencil still lists copper and paste only, so the border is absent there. Tests pin one outline row with a count on a board that has a border, none on a board without one, and the border missing from the Stencil indices. Command: `cargo test -p etcharion-ui --lib stack_order::tests layer_row::tests`, debug test profile; no fixture and no board; no timing |
| 0.0.939 | **done** — a save keeps one generation of the settings beside the file: `Layout::save_to` renames the current `layout.json` to `layout.json.prev` before the written copy takes its place, and restores it when the rename fails, so a save that writes defaults by mistake is recoverable and a failed write never loses the file; `layout_io::previous_path` names the kept copy and a test reads the previous widths back |
| 0.0.940 | **done** — the public-tree gate refuses board artwork that is not a fixture: artwork extensions are allowed only under `conformance/cases/`, `fuzz/seeds/` and `tests/legacy/`, and only up to 64 KiB, so a customer board cannot slip in beside a case; tests cover the allowed roots, a test-adjacent file, a documentation file, text of the same size and the boundary |
| 0.0.941 | **done** — a refused settings write is reported instead of dropped: `Layout::save` returns a `Result`, `layout_io::save_automatically` moves `persisted` only when the file was written, and the end of a frame names a failure once on the status line and retries on the next edit rather than every frame; `on_exit` prints the same sentence. The layer row drop no longer saves a second time, a stale layer index is refused instead of indexed, a disconnected writer clears its progress, label and start (no spinner or 100 ms repaint survives it), and a save that cannot start says so |
| 0.0.942 | **done** — the four books are written through a temporary file: waivers, DFM profiles, workspaces and stencil recipes serialise beside their file and rename it into place, so a refused or short write leaves the old entries intact instead of truncating them; every save, put, remove, resolve, forget and clear returns a `Result` and its caller names a failure on the status line. A waiver book that cannot be read is moved aside as `dfm-waivers.json.broken-<timestamp>` and the status line says where, and a file that could not be moved blocks writing rather than being overwritten |
| 0.0.943 | **done** — a paste distance is exact beyond 2.1 m: `perimeter` reads the `i64` nanometre difference as `f64` instead of casting it through `i32`, so a 3 m opening measures 12 000 000 000 nm rather than the 5 179 869 184 the wrapped cast produced; ordinary apertures and every existing rule outcome are unchanged, and a 3 m test pins the exact perimeter |
| 0.0.944 | **done** — the layer stack has one row scaffold: `layer_row::row_scaffold` draws the dot, the grip, the columns and the three gesture areas for a layer row and a part overlay row alike and returns the row rect and the folded gestures, each builder passing only its own cells; a part row's name, side, stack row and visibility switch are one table (`PART_SIDES`), so a third side is a row and not five branches |
| 0.0.945 | **done** — a closed ring has one walk: `ring_edges` yields `(ring[i], ring[(i + 1) % len])` in `crates/dfm/src/lib.rs`, `ring_segments` collects it for the copper, connectivity and D-356 callers, and paste's `shoelace` and `perimeter` iterate it, so the closure and the winding rule are defined once and the rule outcomes are unchanged |
| 0.0.946 | **done** — a Help topic's five facts are one row: `help_topics::TOPICS` carries the group, title key, intro key, keyword key and window keys per topic, `facts(topic)` indexes it by the enum's `usize` discriminant, and the five parallel `match`es are gone, so a key in the wrong arm no longer compiles; every key, keyword and window is unchanged. A test walks the table and pins present title, intro and window keys in both locales plus non-empty lowercase keywords |
| 0.0.947 | **done** — a stack row takes its control list from a table: `row_controls` returns one of four constants (neither, objects, colours, both) instead of building a `Vec<RowControl>` per row per frame, the scaffold reads its trailing columns from the `RowSpec` it was handed rather than searching the list twice, and `trailing_width` measures the same list, so a row allocates nothing and scans nothing |
| 0.0.948 | **done** — the Info grid draws borrowed rows: `field_grid` takes an iterator of `(&str, &str)` pairs, so a part or a region is drawn from the row list it already built instead of being copied into a second vector with a cloned value per row |
| 0.0.949 | **done** — the layout module is split before it outgrows its file: `crates/ui/src/layout/mod.rs` keeps `Layout`, its field docs, load/save and the file/folder helpers, while `layout/modes.rs`, `layout/side.rs`, `layout/defaults.rs` and `layout/geometry.rs` own the six enums, the side stack, every fresh-install default and the rect/strip helpers; each is re-exported at its old visibility, so `crate::layout::X`, the crate-root `pub use layout::{…}` and the `layout::tests`/`layout::load_tests` path wiring are unchanged, and the misplaced recent-list doc moved to `remember` |
| 0.0.950 | **done** — the Stencil layer list keeps the board outline beside the copper and paste rows, with its own dot, colours, count and the same filter behaviour as the other modes' border; tests cover the five-row and three-row boards and the visibility flags |
| 0.0.951 | **done** — the camera HUD exists only in a developer build: a debug build or `ETCHARION_DEV` shows it, a release build hides the menu row, the Preferences row and the paint, so a saved switch cannot bring it back; the help guide explains where it lives |
| 0.0.952 | **done** — a stencil frame is tooling with a library of its own: `etcharion_project::read_frame` reads a Gerber file in place, drops its name and X2 attributes, translates the drawing so the centre of its visible extents is the origin, and reports the extents, segments and arcs; a rectangle frame is four numbers and no file. `frame_book` keeps `FrameEntry { id, name, kind }` in `~/.config/etcharion/stencil-frames.json` through `layout_io::write_json`, stores an imported frame as an absolute path plus the measured numbers, lists a missing reference as `cannot read: the file is missing` with `Remove`, and returns a `Result` so a refused write is reported. The Stencil panel carries the variant-B card (thumbnail, name, size, `origin centre · in the export on`, `Library…`/`Import…`), a `Frame` row with the list's own dot, grip, name and two swatches that removes the frame from the canvas and the export when off, and the `Stencil frames` window with `Use`, `Reveal`, `Remove` and the import status. The frame is drawn only in Stencil, centred on the stencil datum or Space, with no command that moves or turns it, and the stencil export writes `Frame.gbr` from the same datum as the paste. Tests use a synthetic Gerber in a `TempDir` for the reader, the book round trip, the import, the missing reference, the rectangle and the refused write, plus the writer's `Frame.gbr` |
| 0.0.953 | **done** — the Help text is checked against the code again: the language chips read only the guide; the ribbon is per mode and editable with no Select or Pan entry; DFM's dock is the hero or the result cards, its findings are the right-hand checklist and it has no selection filter; the HUD is a developer build's instrument; the type column lists all 44 `LayerType` names; the outline row survives a name filter; the first `Esc` keeps the set; the parts table, the aperture tiles and the bottom fiducial layers are named as the code names them; the Stencil page covers the `Stencil aperture` window, its rows, the plain opening, the layer list without parts, the edits, `New aperture` and the stencil datum; DFM covers the template store and the two dock states; the Reports check is the CSV save, and Preferences covers the six cards, the footer, the kept files and `workspaces.json` |
| 0.0.954 | **done** — every Help clip is drawn from the code again, with six new clips for Stencil paste and its absent parts, the ribbon row drag, the armed stencil aperture, the Preferences footer, the Stencil datum and the DFM filter chip; the shared timeline carries an offset so a resume continues from the paused frame |
| 0.0.955 | **done** — the Help text and the Russian guide name the Stencil frame card and library, the 44 `LayerType` names against the eight filter buckets, the exact `New aperture` status and the stencil export datum, and the split between the automatic per-change save and the explicit `Apply` |

| 0.0.956 | **done** — the datum marker follows the mode: Stencil draws its own origin once it is set instead of leaving the cross at `Space`, so the command is visible; the empty Stencil frame card offers `Library…` beside `Import…` |
| 0.0.957 | **done** — the Stencil frame card is drawn before a frame exists: a placeholder contour with a centre cross and the invitation sit in the same card, so the section has one shape from the first launch |
| 0.0.958 | **done** — the Stencil panel follows the mockup: units on expansion and thickness, the recipe field labelled in the grid, and the empty frame card keeps `Library…` and `Import…` whole inside its border |
| 0.0.959 | **done** — rotate, mirror and the `Origin` zoom anchor follow the visible datum: in Stencil they turn around the stencil origin, and fall back to `Space` when it is absent; other modes are unchanged |
| 0.0.960 | **done** — the `Stencil frames` library shows each frame: a 40 × 40 thumbnail of its own contour drawn from the same `FrameArtwork` as the card, with the centre cross on the card's field colour and a 1-point border, an accent dot and accent border on the chosen entry, and a dashed placeholder with the reason for a broken reference; the rectangle form is a card with labelled `Width`, `Height`, `Corner` and `Line` fields in millimetres starting at 737 × 737 × 1 × 1 and `Add` / `Cancel`, opened by `New rectangle…` |
| 0.0.961 | **done** — a chosen frame can be put aside without deleting it: the library footer's `Don't use a frame` and the `×` on the panel card clear `stencil_frame`, so the canvas, `Frame.gbr` and the `Frame` row stop using it while the entry stays in the library; the status line says the entry stays, the card explains that the row's eye hides the frame without forgetting the choice, and `Use` is idempotent |
| 0.0.962 | **done** — the chosen-frame card keeps its text and actions inside the border: a measured text column with elided lines, fixed-width buttons and the `×` on its own row |
| 0.0.963 | **done** — the frame card's actions are bordered buttons on the right edge, with the `×` aligned to them |
| 0.0.964 | **done** — the frame card's `×` became a named `Don't use` button in the same column as `Library…` and `Import…`, with the hint on hover |
| 0.0.965 | **done** — the keyboard is not captured by a field: a press on the board releases focus and `Esc` leaves a focused field first, so Stencil's shortcuts work after typing a recipe name |
| 0.0.966 | **done** — Delete deletes the marks that still name an object, counts the stale ones in the status line and reports a refusal instead of failing silently |
| 0.0.967 | **done** — Delete is armed before its objects, like every command: the key and the menu item arm the tool, marks are collected by clicks or a box and confirmed with the right button; Panel mode keeps tab deletion |
| 0.0.968 | **done** — the Panel keys use the panel's own document: `Delete`, `R` and `Ctrl+R` asked `mode == Panelize`, so before the first Build they tried to arm a tab tool and refused with `tab-needs-panel`; they now use the same `tab_tools_own_document(active, has_panel)` test as `arm_panel_tool`, so on the source board the keys arm the board tool and only the built panel arms the tab tools |
| 0.0.969 | **done** — the Layers minus button asks first: one click on a 1-point glyph used to delete the active layer and every object on it, possibly a layer the name filter had hidden; it now draws the ribbon's confirmation row, `Delete layer "top" and its 11763 objects?` with `Delete` / `Cancel`, and the status line says what was removed. The delete stays one `delete_layer` undo step |
| 0.0.970 | **done** — deleting parts follows the same order as board objects: `Pending::DeletePart` arms from the Parts row menu or the `Delete` key over a selected part, collects parts by clicking them in the table or on a pad that names them, takes one back out on a second click, and removes the set on the right button as one `delete_components` undo step; the status line counts the parts and reports `Deleted N parts` |
| 0.0.971 | **done** — a selected flash is outlined by its aperture contour, not its bounding box: the overlay and the selection/finding marks share `object_marks::outline`, a trace stays its polyline and every other aperture (circle, obround, rectangle, rounded rectangle, polygon, donut, home plate, D-pack) keeps its own ring |
| 0.0.972 | **done** — the aperture library's Delete asks first: the button now names the selected row (`Delete "D14 0.25 mm" from the library?`) in a `Delete` / `Cancel` row, and only the answer runs the same one-step library delete |
| 0.0.973 | **done** — a confirmed edit says how many objects it changed: a tab Rotate or Delete reports `Rotated N tabs` / `Deleted N tabs`, with generated bridges counted in the delete, and a confirmed board Delete reports `Deleted N objects` instead of leaving the status line silent |
| 0.0.974 | **done** — the Edit menu's `Move` and `Delete` carry the arm hints the other commands have, `tool-hint-move` and `tool-hint-delete` now say to pick objects before the gesture instead of naming a selection that would have to exist first, and the selected-tab line says `R` and `Delete` arm the tab tools rather than acting |
| 0.0.975 | **done** — `delete_current` no longer carries a board branch: the only caller is the built panel, so the method deletes the selected tab and the old objects-first/part/no-op path is gone, leaving no entry point that can delete a board selection on one click |
| 0.0.976 | **done** — `+`/`−` widens the whole collected set as one step: `widen_many` takes each object's own width and applies the same change across layers in one `Commit`, Nudge and Widen say `Nothing collected to nudge or widen` on an empty set instead of doing nothing, and a tab click or drag no longer clears the board's own picks |
| 0.0.977 | **done** — every origin draws above the board: the active datum as a solid haloed cross, the others dim with their own shapes (`space` ring, `grid` square, `film_box` diamond, `panel_array` triangle, `stencil` hexagon in Stencil), painted in the interface overlay and sized in points |
| 0.0.978 | **done** — placing from the library is an armed tool with the item named in the status line, one undo step per placement, and a button that says which row is missing instead of going grey |
| 0.0.979 | **done** — `Panel → Reset` asks first and reports what it reset |
| 0.0.980 | **done** — every mode opens on the owner's ribbon: four factory tables with separators and hidden sets; a stored arrangement wins and survives byte for byte |
| 0.0.981 | **done** — About names Viktor Kunavin and links to the GitHub profile |
| 0.0.982 | **done** — the stackup preview is the real board: copper faces come from each layer's objects, dielectric rows stay plates, the outline keeps its cutouts and a trace in the middle of the board is a trace, not a plate |
| 0.0.983 | **done** — drill hits cut through every plate, with walls in the side faces; vias under 0.25 mm stay marks on the top |
| 0.0.984 | **done** — the aperture library shows the real shape of each aperture in a 34-point preview and gives the selected one a large card with its size, layers and first use |
| 0.0.985 | **done** — the library filters by shape family, with live counts, together with the search |
| 0.0.986 | **done** — the stackup preview is a board cut into layers: dielectric plates with side walls between the foils, one-point edges, a fixed explosion per row with proportional elevations, and a height bar |
| 0.0.988 | **done** — the stackup preview has a cutaway by default: the near-right quadrant is removed, the section faces come from the plates clipped at the cut lines, and the depth axis is steep enough to read |
| 0.0.989 | **done** — Help pages are blocks of two to four steps with a glossary at the foot, and the search reads both |
| 0.0.990 | **done** — every gesture has its own clip, captioned with the step and its duration; twenty-six clips across the sixteen topics |
| 0.0.991 | **done** — the Russian guide follows the same structure |
| 0.0.992 | **done** — the logo ships the owner's mark: a ring behind the E at (143, 200), outer 195, inner 153, cut by the letter, with the wordmark at 1800 × 520 and every icon rebuilt |
| 0.0.993 | **done** — About shows the wordmark at 68 % of the card and a slightly larger credit block |
| 0.0.994 | **done** — the Stackup opens on a real 2D section: bands by thickness with a readable floor, a mid-Y cut with the holes it crosses, a ruler and the material on each row |
| 0.0.995 | **done** — the 2.5D cutaway is built from the board's plates, inlays and holes; `2D / 2.5D`, `Cutaway / Exploded`, `Real heights`, `Gaps` and `Names` switch the view |
| 0.0.996 | **done** — the stackup reads the board in front, so a panel previews as the whole panel; the section counts vias and starts on the busiest line of hits |
| 0.0.997 | **done** — the stackup section is one strip and the cutaway follows the mockup's projection, foil lines on both cut faces and a collision-skipping `Names` |
| 0.0.998 | **done** — copper rows paint a solid amber face with the artwork as a darker texture, on the 2.5D plates and in the 2D bands |
| 0.0.999 | **done** — the section merges hits within 3 points into one plated gap, counts them in the header, and drops the gutters between bands |
| 0.0.1000 | **done** — the 2.5D stackup pane zooms and pans: a wheel or a pinch zooms about the pointer between 1× and 8×, a primary or middle drag moves it, `Fit` and a double click return to the fitted view, the zoom reads beside the chips and the pan keeps a quarter of the body in view; the 2D section is untouched |
| 0.0.1001 | **done** — a copper row, its plate, holes, cut face and foils share one transform at every zoom, so the stack no longer drifts apart |
| 0.0.1002 | **done** — the copper face is a plane with traced outlines instead of filled artwork, and holes are clean ellipses with a rim; the wall only above 2× |
| 0.0.1003 | **done** — the stackup keeps only the 2D section; the 2.5D view and its code move to the private prototype folder until it can match the mockup |
| 0.0.1004 | **done** — the project archive is written to a temporary and renamed, so a failed save leaves the previous file intact |
| 0.0.1005 | **done** — closing an edited board asks: save and quit, quit without saving, or cancel |
| 0.0.1006 | **done** — opening over an edited board asks, and the recovery copy is written before the board is replaced |
| 0.0.1007 | **done** — the aperture library caches its rows on the board's revision |
| 0.0.1008 | **done** — the paste editor refuses a stale target and does not record a refused nudge |
| 0.0.1009 | **done** — a Help clip stops asking for frames when it is hidden |
| 0.0.1010 | **done** — release panics unwind and a worker panic is reported instead of ending the program; the gate checks the profile against the rules |
| 0.0.1011 | **done** — a collected part deletion can be confirmed and removes every pick in one step |
| 0.0.1012 | **done** — the ribbon, the menu and the keys arm the same command in both documents |
| 0.0.1013 | **done** — copy applies to the whole collected set |
| 0.0.1014 | **done** — the tab tools stop sharing the Delete key and select-tabs is reachable |
| 0.0.1015 | **done** — the confirmation and the applied set are the same collection |
| 0.0.1016 | **done** — a folded ribbon row opens its submenu instead of doing nothing |
| 0.0.1017 | **done** — every stored tool has a catalogue entry, one label and an armed state |
| 0.0.1018 | **done** — the stackup is written into the project archive and read back |
| 0.0.1019 | **done** — stencil expansion, thickness and the DFM profile are saved in the layout |
| 0.0.1020 | **done** — a built panel inherits the source datum and stackup |
| 0.0.1021 | **done** — a datum edit on a built panel is refused instead of dropped |
| 0.0.1022 | **done** — the stencil export counts the frame, offers stencil layers and reports drill progress |
| 0.0.1023 | **done** — leaving the panel cancels its armed tool |
| 0.0.1024 | **done** — a damaged book keeps its readable entries and sets the bad file aside |
| 0.0.1025 | **done** — a workspace applies only the panel geometry and is scrubbed |
| 0.0.1026 | **done** — DFM no longer arms a measure it cannot offer, and the stencil summary clears |
| 0.0.1027 | **done** — dead layout fields and their controls are gone, and a trimmed layout still opens |
| 0.0.1028 | **done** — a broken board member recovers the layers from the sources |
| 0.0.1029 | **done** — the stencil aperture is a separate catalogued command |
| 0.0.1030 | **done** — the palette lists every command and runs it the way the ribbon does |
| 0.0.1031 | **done** — submenus expand into palette rows, and anticlockwise rotation has one |
| 0.0.1032 | **done** — every edit command, part delete and draw flash included, has a palette row |
| 0.0.1033 | **done** — the layer table text matches the row and names the modes that really list the outline |
| 0.0.1034 | **done** — measure and the stored origins are described where they are |
| 0.0.1035 | **done** — the stencil frame is documented in Help and the guide |
| 0.0.1036 | **done** — deleting a part and the footprint editor are documented |
| 0.0.1037 | **done** — every window title must be named in a Help topic, or the gate fails |
| 0.0.1038 | **done** — the ribbon lights for every armed command and no longer draws a tooltip |
| 0.0.1039 | **done** — layout writes are debounced and the DFM list and translations stop allocating per call |
| 0.0.1040 | **done** — ribbon hover hints are back and Measure and Trim no longer open an empty options strip |
| 0.0.1041 | **done** — the tool strip lost the dead measure and trim parameters |
| 0.0.1042 | **done** — the DFM copper filter lives in one helper |
| 0.0.1043 | **done** — the UI tests share one English locale |
| 0.0.1044 | **done** — a save marks only the edits it actually wrote |
| 0.0.1045 | **done** — File → New and a replacing import ask before dropping the board |
| 0.0.1046 | **done** — the waiver book keeps its readable entries |
| 0.0.1047 | **done** — the stencil frame is counted once by footer, progress and writer |
| 0.0.1048 | **done** — one predicate answers whether the panel is in front |
| 0.0.1049 | **done** — two tests that could not fail now can |
| 0.0.1050 | **done** — the panic gate counts boundaries by their call |
| 0.0.1051 | **done** — every panic boundary uses the shared guard |
| 0.0.1052 | **done** — records that contradicted the code are corrected |
| 0.0.1053 | **done** — the 3D view is cut from the product and kept in the private repository for rework |
| 0.0.1054 | **done** — About shows the development stage of the build |
| 0.0.1055 | **done** — About shows the stage instead of 0.0.1 as the version |
| 0.0.1056 | **done** — About prints the release version once the workspace version moves, and the stage before that |
| 0.0.1057 | **done** — the palette is a narrower bar under the ribbon, centred on the stage |
| 0.0.1058 | **done** — the measurement draws a dashed accent line that follows the pointer until the second point |
| 0.0.1059 | **done** — Esc drops the measurement together with the measure tool |
| 0.0.1060 | **done** — Windows development packages are named after the stage and point at the commit |
| 0.0.1061 | **done** — the Windows installer removes the previous installation and keeps the operator's settings |
| 0.0.1062 | **done** — the stencil datum is offered in every mode |
| 0.0.1063 | **done** — the camera HUD and its guide entry exist only in development builds |
| 0.0.1064 | **done** — Shift+wheel pans horizontally on Windows |
| 0.0.1065 | **done** — a dense view keeps every D-code label |
| 0.0.1066 | **done** — the panel Reset question is drawn where it can be clicked |
| 0.0.1067 | **done** — the View menu stays open while its toggles change |
| 0.0.1068 | **done** — the program can compose a privacy-safe problem report and open an issue with it |
| 0.0.1069 | **done** — the rubber band selects by geometry, not by bounding boxes |
| 0.0.1070 | **done** — a mechanical `.gm` becomes the border when the set has no outline |
| 0.0.1071 | **done** — the template hint names the repository, not a path an install lacks |
| 0.0.1072 | **done** — an installed copy can add the six example DFM templates |
| 0.0.1073 | **done** — the projects folder is created at launch |
| 0.0.1074 | **done** — Altium level exports are classified by their name token, so copper, mask, silk, paste and inner layers are recognised |
| 0.0.1075 | **done** — D-code labels are spaced by their own width, so a row of one code no longer prints a solid band |
| 0.0.1076 | **done** — clear polarity is resolved through a spatial grid and cached outlines |
| 0.0.1077 | **done** — the layer-name corpus and a rotated pad's round trip are pinned by tests |
| 0.0.1078 | **done** — the import summary names layers it could not type |
| 0.0.1079 | **done** — a repeated clearance stroke is offset once, so mask layers open in about a second |
| 0.0.1080 | **done** — a property test proves the polarity grid offers exactly the rings a linear scan found |
| 0.0.1081 | **done** — Shift and Ctrl pick several layers, and the eye and the minus act on the picked set |
| 0.0.1082 | **done** — a picked layer row is tinted behind its content, so the visibility dot is never covered |
| 0.0.1083 | **done** — the selection band lives only while the button is held and leaves with Esc |
| 0.0.1084 | **done** — crossing drill rings no longer cut a wedge out of the pad above them |
| 0.0.1085 | **done** — every drill reports the copper layers it joins, its class and its span |
| 0.0.1086 | **done** — the stackup window follows the approved mockup and shows the transitions |
| 0.0.1087 | **done** — the stackup summary card stacks its rows vertically |
| 0.0.1088 | **done** — the stackup section column is wider, as in the mockup |
| 0.0.1089 | **done** — the stackup thickness labels are laid out in a column and no longer overlap |
| 0.0.1090 | **done** — the stackup section line is fine-tuned with the wheel and Shift |
| 0.0.1091 | **done** — measure and an armed command no longer stay armed together |
| 0.0.1092 | **done** — one armed state owns the next click and every surface names it |
| 0.0.1093 | **done** — Gerber polarity survives save and read, negative planes included |
| 0.0.1094 | **done** — an object rewrite keeps its attributes and arc |
| 0.0.1095 | **done** — IPC-2581 writes the pads, strokes and holes its reader parses |
| 0.0.1096 | **done** — Excellon keeps routed arcs, polygons and milled regions |
| 0.0.1097 | **done** — dropped macro primitives are counted and rounded pads keep their orientation |
| 0.0.1098 | **done** — board exports subtract the Space origin in the dialog and the CLI |
| 0.0.1099 | **done** — `release` writes the built panel when a spec is present |
| 0.0.1100 | **done** — `--format` is dispatched and an unknown value is refused before writing |
| 0.0.1101 | **done** — a CLI save keeps the panel and the film |
| 0.0.1102 | **done** — `--profile` resolves the app profile store by name |
| 0.0.1103 | **done** — the export datum rule names DXF as well |
| 0.0.1104 | **done** — the selection filter, the stackup section line, the layout defaults and the books survive a restart |
| 0.0.1105 | **done** — the shell, stackup and DFM docs and the Help describe the program as it is |
| 0.0.1106 | **done** — connectivity and hole spans have one tolerance and one calculation |
| 0.0.1107 | **done** — IPC-D-356 test points find nets through the board index |
| 0.0.1108 | **done** — ODB++ islands, holes and a missing features file keep their meaning |
| 0.0.1109 | **done** — a Gerber block keeps its polarity, attributes and transform |
| 0.0.1110 | **done** — a mechanical `.gm1` name keeps its kind through `Layer::new` |
| 0.0.1111 | **done** — the project fallback applies the X2 file function |
| 0.0.1112 | **done** — the netlist index is built once per object, 44× faster extraction |
| 0.0.1113 | **done** — object net names survive IPC-2581 and ODB++ |
| 0.0.1114 | **done** — one arc sampler, and offsets read each axis format |
| 0.0.1115 | **done** — IPC-2581 component placement follows the schema |
| 0.0.1116 | **done** — moiré, thermal and lower-left-line macros are drawn |
| 0.0.1117 | **done** — Export, Print, Film, Workspaces and Stencil frames remember their rectangles |
| 0.0.1118 | **done** — the cursor names the armed tool |
| 0.0.1119 | **done** — the legacy `origin_mm` is read once and never written again |
| 0.0.1120 | **done** — CLI `edit --rotate` pivots on the Space origin |
| 0.0.1121 | **done** — the Panel ribbon offers only what the panel can do |
| 0.0.1122 | **done** — cancel is the first row of the palette |
| 0.0.1123 | **done** — the export completion note follows the file plan |
| 0.0.1124 | **done** — the writer, block-budget and Excellon rounding tests can fail |
| 0.0.1125 | **done** — stale reader, writer and Windows-state prose corrected |
| 0.0.1126 | **done** — the stencil has a fiducial layer type |
| 0.0.1127 | **done** — the fiducial layer is created and filled from picked pads, including panel mapping |
| 0.0.1128 | **done** — Stencil offers the fiducial layer and collection tools, with the source question |
| 0.0.1129 | **done** — the stencil package writes `Fiducials.gbr` and counts it |
| 0.0.1130 | **done** — the fiducial tools are documented in Help and the stencil guide |
| 0.0.1131 | **done** — the fiducial collection arms on a panel, creates its layer on confirm and has its own icon |
| 0.0.1132 | **done** — the Stencil layer list can be reordered by dragging |
| 0.0.1133 | **done** — the hint band grows to its rows and takes the room from the panels above |
| 0.0.1134 | **done** — choosing the fiducial tool takes the click, so a stale command cannot confirm it |
| 0.0.1135 | **done** — Stencil and Panel stop paying for the connectivity pass unless a net feature is on |
| 0.0.1136 | **done** — a refused fiducial set leaves no empty layer behind |
| 0.0.1137 | **done** — the Fiducial layer tool arms the pick, so one button creates the layer and confirms it with the pads |
| 0.0.1138 | **done** — `H` puts the middle of the outline under the pointer; the hand tool moved to `P` |
| 0.0.1139 | **done** — the Stencil ribbon keeps one fiducial tool, which creates the layer and adds to it |
| 0.0.1140 | **done** — `H` moves the cursor to the board centre instead of panning the board under it |
| 0.0.1141 | **done** — `H` keeps a fitted view still and moves only the cursor to the centre |
| 0.0.1142 | **done** — Enter in a coordinate field moves the cursor to the figure, with the canvas as the target |
| 0.0.1143 | **done** — typing a coordinate leaves the view still; the figure applies on Enter or release |
| 0.0.1144 | **done** — a typed coordinate lands exactly: residual camera nudge after the warp, exact first click |
| 0.0.1145 | **done** — a stored Stencil ribbon is merged to one fiducial tool, once |
| 0.0.1146 | **done** — a set stencil origin no longer leaves the project origin ring on the board |
| 0.0.1147 | **done** — Help names Pan `P`, explains `H`, and documents the coordinate entry |
| 0.0.1148 | **done** — the lock is refreshed after the system update; every module's suite is green |
| 0.0.1149 | **done** — the per-format export options are modelled and saved, defaults unchanged |
| 0.0.1150 | **done** — Gerber export honours the Protel names and the X2 attribute switch |
| 0.0.1151 | **done** — a library row no longer replaces the DFM, Stencil or Panel panel and clears like a selection |
| 0.0.1152 | **done** — Move and Copy snap to the grid and to objects like every other gesture |
| 0.0.1153 | **done** — Move and Copy drop the grabbed point on a grid node |
| 0.0.1154 | **done** — the grid origin carries the film box, array and stencil origins until each is set |
| 0.0.1155 | **done** — the export options are stored in the layout and survive a restart |
| 0.0.1156 | **done** — the stencil frame exports on its own, with no paste ticked |
| 0.0.1157 | **done** — an export steps aside for existing files instead of overwriting them |
| 0.0.1158 | **done** — the export status names the datum point so an import can be shifted |
| 0.0.1159 | **done** — Excellon writes mm or mil, decimal or fixed LZ/TZ zeros |
| 0.0.1160 | **done** — the export dialog is as tall as its content, not 680 |
| 0.0.1161 | **done** — Gerber writes 4:4, 4:5 or 4:6 coordinate precision |
| 0.0.1162 | **done** — Gerber writes millimetres or an inch file for mil |
| 0.0.1163 | **done** — imported layer names drop the `.gbr`/`.drl`/`.txt` format suffix |
| 0.0.1164 | **done** — function extensions name the layer with a hyphen, not a dot |
| 0.0.1165 | **done** — NC Drill writes one plated/non-plated file and G85 slots |
| 0.0.1166 | **done** — DXF writes millimetres or mils |
| 0.0.1167 | **done** — the export CLI exposes every writer option as a flag |
| 0.0.1168 | **done** — the export dialog shows the per-format options line |
| 0.0.1169 | **done** — the export options are described in the format docs and the Help |
| 0.0.1170 | **done** — KiCad-style file names are a third choice |
| 0.0.1171 | **done** — the drill number format can be set to 2:4 or 3:3 |
| 0.0.1172 | **done** — the KiCad naming is described in the format docs and the Help |
| 0.0.1173 | **done** — the project instructions are in English with the export, datum and build rules |
| 0.0.1174 | **done** — Stencil edits its own document, saved in the project and invisible to CAM and DFM |
| 0.0.1175 | **done** — a damaged stencil document is dropped without losing the board |
| 0.0.1176 | **done** — the panel reopens as the stored array, not a rebuild from the spec |
| 0.0.1177 | **done** — the net pass call sites and the condition on each are written down |
| 0.0.1178 | **done** — nets are extracted only on the DFM command, never on an edit |
| 0.0.1179 | **done** — the pinned toolchain is Rust 1.100.1 |
| 0.0.1180 | **done** — the stored panel is editable and every document keeps its own undo |
| 0.0.1181 | **done** — Trim removes the clicked span between two crossings, the CAM way |
| 0.0.1182 | **done** — one Trim gesture: click a segment, or click empty space to cut a line |
| 0.0.1183 | **done** — Panel Info shows only the built summary, without the old object rows |
| 0.0.1184 | **done** — Trim picks the line under the cursor before a region that covers it |
| 0.0.1185 | **done** — Trim picks the object under the raw pointer, not a snapped edge nearby |
| 0.0.1186 | **done** — Trim is bounded by region cutouts, not only the outer ring |
| 0.0.1187 | **done** — V-cut seams stop at cutouts instead of scoring air |
| 0.0.1188 | **done** — a panel edge without a rail is left to the board outlines, not framed |
| 0.0.1189 | **done** — the rectangular inner border is removed; the clipped scribe is the edge rule |
| 0.0.1190 | **done** — Panel Info uses the same field table as CAM and Stencil |
| 0.0.1191 | **done** — the inner border is back on the rail sides only |
| 0.0.1192 | **done** — Delete keeps the tab selection instead of starting over |
| 0.0.1193 | **done** — Delete arms first, and every picked tab is outlined |
| 0.0.1194 | **done** — rails and route use the outline colour, like the panel edge |
| 0.0.1195 | **done** — `serde_json` 1.0.157 for the two new advisories |
| 0.0.1196 | **done** — ODB++ `OB ... H` contours cut holes instead of painting them |
| 0.0.1197 | **done** — ODB++ holes join their island by containment, not position |
| 0.0.1198 | **done** — a panel cell is the board outline, and artwork past it is not copied |
| 0.0.1199 | **done** — disclosure markers use the icon font |
| 0.0.1200 | **done** — the Reports footer no longer overlaps the table |
| 0.0.1201 | **done** — Parts sort by column, three states on a double click |
| 0.0.1202 | **done** — the colour set is called Border, not Outline |
| 0.0.1203 | **done** — resting controls stay visible in every theme |
| 0.0.1204 | **done** — Full/Left/Centered actually place the ribbon |
| 0.0.1205 | **done** — Report a problem carries 200 log lines and fills its window |
| 0.0.1206 | **done** — Reports Print shows a preview before printing |
| 0.0.1207 | **done** — Midnight is navy, Light gains contrast |
| 0.0.1208 | **done** — the Reports footer covers the table rules |
| 0.0.1209 | **done** — the problem report lists recent actions |
| 0.0.1210 | **done** — Full spreads ribbon groups across the window |
| 0.0.1211 | **done** — Editing/Files/Performance use the chosen page layouts |
| 0.0.1212 | **done** — the shortcut heading stays above its list |
| 0.0.1213 | **done** — pages fit the window; autosave and GPU choice |
| 0.0.1214 | **done** — editable export defaults and visible slider rails |
| 0.0.1215 | **done** — a relaunch keeps the saved settings |
| 0.0.1216 | **done** — the soft accent fill is opaque #302d20 |
| 0.0.1217 | **done** — amber Apply and one selected edge |
| 0.0.1218 | **done** — theme colours unified across the chrome |
| 0.0.1219 | **done** — the Files page is a 2 × 2 card grid |
| 0.0.1220 | **done** — equal card heights on the Files page |
| 0.0.1221 | **done** — the zoom slider fills with the accent |
| 0.0.1222 | **done** — the canvas renders through a multisampled offscreen target: `CanvasTarget` draws into a 4x/2x/1x colour attachment with a resolve pass and blits the result over the callback rectangle; the pipeline sets exist for 1, 2 and 4 samples; Preferences → Performance offers **Render scale** (1.0/1.5/2.0) and **Multisampling** (Off/2x/4x, default 4x), persisted in the layout; the target falls back down the sample ladder and clamps to the adapter texture limit, reporting the achieved factor so picking and the screen-space overlays keep the screen camera |
| 0.0.1223 | **done** — the canvas sample ladder uses the adapter's real format capabilities: the device enables `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` when the adapter offers it, so a Vulkan format with two samples accepts a two-sample target instead of wgpu rejecting it against the WebGPU minimum set; the startup log records the chosen `canvas: N sample(s), scale, target`, so a fallback is visible. Verified on X11/niri: 4x at scale 1.5 made a 2400 × 1350 target, 2x at scale 2.0 made 3200 × 1800, both without validation errors |
| 0.0.1224 | **done** — the density setting changes the ribbon. `Labels` (the default) draws a 64 × 46 cell with the icon over a two-line label in a 66-point band, `Icons` keeps the 30 × 28 cell, the 17-point icon and the 50-point band with the name in the tooltip, and `Compact` draws 24 × 22 cells and a 40-point band with the same tooltip. The band, the stage top, the options-strip offset and `Layout::visible_rect` all read `Density`, so the canvas starts under the row that is drawn; a fitting test measures the densest mode in all three densities at 1920 points, and no density can reserve a band shorter than its cell. The ribbon editor still edits the stored list, which no density changes |
