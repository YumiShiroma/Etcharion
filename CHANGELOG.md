# Changelog

Generated with `git-cliff` from Conventional Commits:

```bash
git cliff -o CHANGELOG.md
```

No release tags exist yet, so the entries below are unreleased. The stages, up to
the current one, are described in `docs/roadmap.md`; the measurements behind them
are in `docs/metrics-log.md`.

## Unreleased

### Refactoring

- **ui:** the stencil aperture window is seeded by its own collected pads, not by the shell selection: `StencilPasteUi` carries a `pads` list that the confirming command hands over, `paste_source` reads its first entry and re-checks it against the board instead of chaining `selection` and `multi_selection`, and the pair/quad source and the source card read the same list. The seed path that copied a selected paste opening into the fields is gone with it, so a selection made before the command cannot reach the window by any route; the tests pin a fresh window with no pads and the primary-first seed order

- **tests:** a scratch folder in a test is a `tempfile::TempDir`, not `std::env::temp_dir().join("etcharion-…")`: the fixed, process-named path was removed only on the success path, so a failing or panicking test and a full run left 1 946 `etcharion-*` directories in `/tmp`. 68 test sites in 28 files now take a `TempDir` (dev-dependency of `dfm`, `ops`, `odbpp`, `project`, `ui` and `app`); the model's one absent-path test needs no directory because that crate may depend only on serde, serde_json and thiserror, which removes the folder on drop, including a panic; fixed names are unique now, and every relative join and assertion is unchanged. Two consecutive `cargo test --workspace` runs leave 0 `etcharion-*` entries. The three production temporary paths — ODB++ archive extraction, the print PDF and the report text — are unchanged
- **dfm:** a template is user data, not a compiled-in constant: `Template::rezonit`, `Template::all`, the `include_str!` and `crates/dfm/templates/rezonit.json` are gone. `Template::read`/`Template::from_json` parse and validate a JSON file, ignoring unknown keys, accepting a missing `rows` array, requiring `id`, `name` and a non-blank `source`, and naming the row and field for a zero or duplicate foil, a negative or non-finite level, an unknown unit or an empty `values` array. The example moves to `docs/templates/rezonit.json` with its source and 2026-11-26 date unchanged; the crate tests and benchmark read it from disk, and four new tests pin no template without a file, the example's rows and provenance, a blank source and a bad value

### Fixes

- **ui:** the board outline keeps its own layer row: `LayerRow::is_outline` finds the border and `stack_order::outline_rows` reports it in a plan, and the layer panel keeps that row while a name filter narrows the stack, with its own visibility dot, type, colours and object count; Stencil still lists copper and paste only, so the border is absent there. Tests pin one outline row with a count on a board that has a border, none on a board without one, and the border missing from the Stencil indices

- **ui:** a layer row can be dragged by its grip, its name or its body: `layer_row::row_area` registers the grip and the name after the row content, so a selectable label no longer keeps the drag for its text selection, and `RowGestures` folds the three areas into one click, double click and drag. A press-and-release on the same row is still a click that selects it and moves nothing; a release over another row reads `stack_order::drop_target` against the full row rectangle, `drag_move` refuses the same row, and the move is one `move_layer` undo step. Tests pin a grip drag, a name drag, a click on the name, the same-row release, the row-rect drop and one undo restoring the order

- **ui:** the Help guide is set in one type scale: `windows/help_type.rs` owns seven roles — title 17/24, section heading 12.5/18, body and step 11.5/17, check caption 9.5/14 and check line 10.5/16, term and meaning 10.5/15, clip caption 9.5/14 — with one 6-point gap after a block, 14 points before a section, a 22-point step column, the inline label at body size less half a point, and a 600-point measure on every page, so two pages open with the same first three blocks and long words wrap. A kittest renders Start and Limits and compares the first three `y` positions and the sizes and line heights the painter was given; another walks every page and rejects a run outside the scale

- **ui:** keep the Preferences footer to one row and let **Apply & close** close a clean window: `Reset all settings…` is anchored at the left, **Apply & close** and **Apply** at the right, and the `Saved · HH:MM` sentence sits between them next to a separator in a slot elided to the space that remains, so the two no longer collide and nothing is clipped at 940, the 860 default or the 520 minimum. The sentence expires after six seconds without moving either side, and a row too narrow for a 64-point slot leaves it to the status line, which already carries the same text; the reset warning that used to take a second row is now the question's hover text. **Apply & close** is always enabled: a clean layout closes without writing, a dirty one goes through the same write as **Apply** and closes only when that write worked, and a failure leaves the window open with the error and the dirty marker, while plain **Apply** keeps its dirty-gate. The card grid reserves the footer's 44 points so the row cannot be clipped by the window's bottom edge. Tests pin the footer rects at the three widths, elision of a long failure, the timeout leaving the buttons in place, clean/dirty/failed **Apply & close** and **Apply** disabled on a clean layout

- **ui:** a dragged ribbon row no longer greys the list: Preferences → Tools keeps every row enabled, and the one row a drag lifted fades to 45 % of its own ink through `ribbon_editor::drag::row_ink` — a skipped command stays tertiary and italic and a changed one keeps its dot, in the same mode, before and after the move; the hover fill and the drop line are painted after the row from its rectangle, so neither depends on an enabled state; `RowDrag` holds the gesture as a pure value and `settle` clears it on the drop, on a release outside the list, on `Esc`, on a lost focus and on a mode chip switch, and the stored order only changes on the release. Tests pin the lifted row alone dimming, every other row's ink unchanged during and after the drop, a skipped row still skipped, `Esc` restoring the order and emptying the state, and the editor holding no `add_enabled`/`set_enabled`/`disable` call

- **ui:** list copper and paste in Stencil and keep parts out of it: `LayerRow::on_stencil` decides by the coarse kind and the side, so the two outer copper layers and every paste mask beside them are the mode's board and `layer_row::stencil_indices` is the one list the panel, `visible_flags`, the CAM panel and the DFM table read — a board with top and bottom paste now shows four rows where it showed two, one without paste shows its copper rows, and a paste row has the same dot, type, name, colours and count as a copper row. Clicking it makes it the drawing layer, and hiding it takes its objects off the canvas and out of picking. Stencil draws no part frame, courtyard or reference, offers no parts row and no parts switch, cannot open the Parts window and cannot put a part into the selection, while CAM, DFM and Panel keep their own saved overlay state. Tests pin the four rows against two, the hidden paste row and its flags, the absent parts overlay and switches, and a bottom paste trace moved, rotated, mirrored, copied and deleted with every undo restoring it

- **ui:** let the edit tools run on a stencil's paste: `Move`, `Copy`, `Rotate`, `Mirror`, `Delete`, `Measure`, `Align layers…` and the datum `Origins` apply to CAM, DFM, Panel and Stencil, so Preferences → Tools no longer prints `skipped` beside them and the Stencil ribbon gains the eight it lacked; Panel already ran the placement edits and DFM already ran `Move`/`Delete`. The commands that genuinely inspect copper geometry (Checklist, Extract nets, Net, Connect, Via, the three Focus tools and Draw trace), `Pour`, `Stackup`, `Oversize`, `Quick part` and `Report` keep their note with its reason. Tests pin the eight in all four modes and each mode's factory list

- **ui:** keep a settings file that failed to parse: an unreadable or invalid `layout.json` is renamed to `layout.json.broken-<unix-seconds>` before the defaults are written, the footer and status line say where the old file went, and a failed rename leaves the file untouched and the defaults unwritten; a file from an older layout version is set aside the same way. `ribbon::adopt` is append-only and never reorders or drops an entry the owner placed, and a test loads a hand-arranged ribbon byte for byte after a restart

- **ui:** confirm a ribbon reset: the per-mode `Reset <mode>` button arms a `Reset`/`Cancel` row instead of firing on one click, and after a reset the editor offers `Undo` that restores the exact stored arrangement, including a mode that had none; the ribbon menu's all-modes reset asks the same way. Tests pin the unchanged list before the answer, the reset, the undo and cancellation

- **ui:** size the ribbon band by its content instead of the window: the current mode's row is measured in an invisible sizing pass by adding its buttons to an empty left-to-right child, because `ui.horizontal` starts at the width it is offered and reported that back — the band spanned the window and the buttons sat at its left, as the DFM screenshot showed. The band is the row plus the frame's 16-point padding, capped by the placement preference and clamped to the window less its 24-point margin, and centred by `screen centre − width / 2`; a short ribbon is compact and centred, a crowded one fills the width and stops, a row that still does not fit scrolls (DFM keeps folding into **More**), and a mode with no entries draws no band. Tests pin 1424 and 860 points, the crowded clamp and the empty case

- **ui:** give the DFM checklist one visible filter state: the rule filter is a chip beside **Issues** (`assembly.missing ✕`) instead of text in the search field, a severity button clears the rule and describes the whole board, a rule puts the severity back to **All**, and **All** clears both. The severity counts stay the report's totals, so a rule with no info rows no longer makes `Info` read zero or `No findings in this filter`; the search narrows whichever filter is active. The finding card follows the list: any filter change clears it, a row the filter removes cannot leave its old rule under the list, clicking a row or unfolding a rule fills it, and **Show all layers** / **Waive** act on that row only. New tests pin rule-then-severity, the chip and its ✕, severity-then-rule, search plus rule, a row click, a filter change clearing the card, and **All** clearing both

- **ui:** centre the DFM dock's before-run block as the mockup's `justify-content: center` does: one top spacer, `((body_height − 210) · 0.45)` capped at 260, carries the hero, the wide **Run DFM** with its hint and the Setup field into the middle of the body, shrinks on a short body so Setup stays above the footer, and is not drawn after a run, where the result stays under the header. The waived line keeps its right-hand scope at 300 while the measured count and scope fit, dropping under the count only for a genuinely over-wide scope, and the Setup summary keeps the mockup's indented second line. Two tests pin the centred before block and top-aligned result, one pins the over-wide scope, and the 300 waived test now expects one line

- **ui:** align the DFM dock's remaining v3 details with the mockup: the before-run meta writes the template and its level as one phrase (`Rezonit Advanced`) instead of two dot-separated chips, the result's **Open checklist** is the solid amber 29-point primary step and keeps its label centred when the two actions stack at 300, the waived scope uppercases its layers (`3 rules · F.CU, IN1.CU`), the three count cards paint the 52-point field they reserve, the top rules sit on their rule with each layer line under its id, and Setup is the mockup's bordered 33-point field (field fill, 1 px border, 4-point radius, summary indented at 300) whose whole row toggles. The hero meta still wraps to two lines at 430 because the editor counts 29 rows (11 unchecked) where the mockup counts 22 (4); the panel data cannot show 4 without changing the limit row set. One new test clicks the Setup summary, and the waived-scope expectations now read `F.CU`

- **ui:** the DFM dock follows the mockup in both states: the header is the word mark, one state pill (`not run`, the last-run age, `current` or `stale`) and `?`, while the profile and the counts move out of it. Before a run the hero draws `DESIGN FOR MANUFACTURING`, `Ready to check` or `No profile yet` with **New profile**, and one meta line that keeps only the known parts (`Custom 1 · Резонит · Advanced · 35 µm · IPC class 2 · 17 template · 11 not checked · 634 nets imported`); the action is one full-width amber **Run DFM** with `18 checked limits · 38063 objects · 11 layers` under the label, followed by one note for an attached netlist, the extracted caveat or the capability-table line. Setup starts closed and reads `17 template · 1 IPC · 11 not checked · 634 imported`, and the footer pairs `38063 objects · 11 layers` with `no report`. After a run the kicker is `LAST RUN · 2 MIN AGO` and the meta `Custom 1 · 18 limits · 634 nets imported · 38063 objects`; the counts are three bordered cards, the waived line names its rules and layers only when something is waived, the top three rules carry their layers and a severity dot, **Open checklist** shares a row with **Waive…** at 430 and stacks at 300, re-running moved into the open Setup, and the footer repeats the header's state. 25 panel tests pin both heroes, the meta composition, the wide action, the three notes, the closed Setup and its summary, the cards, the waived scope, the rules' layers and order, both action layouts, the Setup re-run and the shared footer state
- **ui:** the DFM dock no longer looks empty before a run: a `Report · not run` kicker and the title sit above **Run DFM**, and Profile (origin chips and the `17 template · 1 IPC · 0 manual · 11 not checked` summary, or **New profile**), Netlist, Limits and the `Run DFM to see findings` placeholder are drawn without a report. At 300 points each limit row takes two lines with its source (`● template`, `● IPC-6012F`, `● not checked`) under the value instead of hiding it in a tooltip, while 430 keeps the three-column table; section headings are sentence case and the kicker turns into `Report · checked 2 min ago` once a report lands. Five new tests pin the no-report sections and summary, the sentence-case headings, the kicker age and the origin chips, and the narrow-source and width tests now assert the visible label and no overflow
- **ui:** a DFM template is chosen, not typed: **Choose…** opens the shared browser filtered to `.json`, the row shows the chosen file name (`a private file` under a private root) and **Import** validates and copies it only after a choice; a small «or paste a path» toggle keeps the typed path, and a `.json` dropped on the window fills the row. An untouched row says `No file chosen` and prints no reader error, the empty state says `No templates installed — import one, or start from an empty profile` with `docs/templates/rezonit.json` as plain text, the scroll areas draw at `scroll_content_width` so right-aligned values and counts clear the floating bar at 780 and in the 560 stack, and the three service-level chips sit on one row with the chosen level's note under them, wrapping instead of widening. Eight tests pin the picker import, the file name and its private replacement, the quiet row, the empty state, the width kept clear, a right-aligned value against the bar, and the chips' baseline and 560 visibility
- **dfm:** judge an annular ring against the limit for its own copper layer: `Profile::resolve` replaced `annular_nm` with `annular_multilayer_nm` on a multilayer board and the rule then compared the narrowest ring with that one number, so an outer 0.030 mm ring passed an IPC class-3 external limit of 0.050 mm because the board-wide limit had become 0.025 mm. The rule now uses `annular_nm` for top and bottom, `annular_multilayer_nm` for an inner layer (falling back to `annular_nm` when unset), reports the layer with the worst `ring − limit` and sets `limit_nm` to that layer's limit; `resolve` no longer touches the annular fields. An outer 0.030 mm ring fails at 0.050, an inner 0.030 mm ring stays silent at 0.025, and a hole with a good outer ring and a 0.020 mm inner one reports one finding on the inner layer. Seven DFM tests pin the four cases plus a two-layer board, the untouched resolve and the inner fallback to the external field; the IPC-6012 class-3 fallback already wrote 0.050 external and 0.025 internal and is unchanged
- **ui:** a resume is clock skew, not silence: the detector compared the larger of the wall-clock and monotonic gaps, so a window left in the background for ten minutes — no frames, both clocks equal — looked like a suspend and restarted on return. It now declares a suspend only when the wall clock runs at least 60 s ahead of the monotonic clock over the same interval, logs both numbers as `resume: gap N s (monotonic M s)`, and is silent for a plain idle. The 4 s focus wait, the two-relaunch cap and `Ctrl+Alt+R` are unchanged; `CLOCK_BOOTTIME` would need a direct `libc`, so wall-minus-monotonic is used
- **ui:** wait for the compositor before relaunching after a resume: the first recovery spawned its child immediately after wake and produced a second black window, so the child now starts only after 4 s of frame clock and a focused, visible window. `ETCHARION_RECOVERED=<unix-ts>` and a small `relaunch.count` permit two relaunches per suspend (parent + child); the child gets its extra attempt on ten seconds without focus or a second ≥60 s resume, and a third is blocked. `View → Restart the renderer` (`Ctrl+Alt+R`; `Ctrl+Shift+R` already rotates) always spawns on the same board, writes a recovery copy for dirty work, and logs `relaunch: manual`
- **ui:** recover a Wayland window that stays black after a resume: a frame gap of 60 s or more is a suspend, not a slow frame, and is measured with the wall clock because the monotonic one stops while the machine sleeps. After one rebuild of `BoardGpu`, the scene buffers, the label cache, the glyph atlas and the paint callback, an unmodified board is reopened from its path, a dirty board is written to `~/.local/state/etcharion/recovery-<timestamp>.etchio` first, and the process starts again on that file with `ETCHARION_RECOVERED=1`. An empty window and a modal entry over a dirty unsaved board are not restarted; a second resume in the recovered process only rebuilds. The present result is not observable through eframe 0.36.2, so a fresh device and surface are the only honest repair
- **dfm:** compare a measurement with a minimum through one rounding allowance: a Gerber coordinate is a 100 nm grid and a clearance is the difference of two rounded points, so a conductor drawn to the limit can measure a fraction of a micrometre short. `CLEARANCE_TOLERANCE_NM` is 1 µm, ten times that grid and below a fabrication step, and every minimum comparison in the board rules uses it while maximum checks keep their exact comparison. On the customer IPC-2581 document `copper.spacing` falls from 2 449 sites to 250, all still at least 2.258 µm short, so the remainder is a real gap rather than rounding.
- **odbpp:** round an ODB++ symbol dimension to the micrometre it is written in instead of keeping its sub-micrometre fraction: a 0.5 mm pad arrives as `r499.999` after a millimetre-to-mil round trip, and the 499 999 nm result left a 0.2 mm drill with a 149 999 nm ring against a 150 000 nm limit, so 1 162 of the 1 171 `drill.annular_ring` errors on a customer 10-copper-layer job were one nanometre of noise. A drill with no copper at its centre now reports the distinct `drill.no_pad` rule instead of being skipped or read as a zero-width ring; the 9 remaining annular findings on that job all measure 0.000 mm and the IPC-2581 export of the same design reports the same holes
- **dfm:** match a mask opening to the pad it exposes, not to a trace crossing it: ranking by box area let a 2.5 × 0.25 mm trace stand in for a 1.55 × 0.40 mm opening and reported −0.5025 mm, so most of the 228 `mask.expansion` warnings on the owner's panel were the trace's long side; the rule now prefers a contained flash and the smallest per-side difference, skips clear-polarity objects, and a negative expansion says a mask-defined pad is intentional instead of reading as a defect. `mask.expansion` falls from 228 to 24, all −0.360/−0.370 mm windows over the RF filter ground paddles
- **dfm:** a finding carries the board layer index instead of being resolved by an exact name: `assembly.missing` no longer claims to sit on `Top` (the board says `top`, so the card read the unknown name as "hidden" with every layer visible), component and board rules carry no layer and say they look at components or the whole board, a genuinely hidden layer still offers Show all layers, a missing layer says the report is older than the board, and a stale name-only report falls back to a case-insensitive match
- **dfm:** close a flash's ring when measuring clearance: the edge from its last point back to its first is copper, and dropping it made a trace landing on a rotated pad's corner measure to the far side of the pad instead of to the edge it crosses. On the owner's panel all 176 `copper.spacing` sites (19.956–98.901 µm) and all 64 `mask.copper` sites (35–67.329 µm) were that edge and are silent now, while a genuine 20 µm gap beside the same edge still fires
- **dfm:** a short needs an imported net: `Netlist` and the report carry `NetSource`, the header prints `Nets: 368 extracted` or `imported`, extracted nets emit no `copper.short` and collapse their disagreeing groups into one `copper.junctions` info row with the count, while imported nets report two touching names as one named short and same-name copper stays silent; on the owner's 368-net panel the 28 extracted «shorts» become one 28-junction info row and the 176 spacing and 64 mask sites are unchanged
- **dfm:** group copper per layer before judging clearance: a pad on its own trace and a same-net pair in a pour are connections, a group carrying two nets is one `copper.short` naming both nets, unattributed copper is one info line, and the mask rules skip the copper an opening exposes; on the owner's 368-net panel `copper.spacing` drops from 298 sites at 0.0002 mm to 176 at 19.956 µm and the mask rule from 242 at 0.0000 mm to 64 at 35 µm
- **dfm:** report `copper.pour_spacing` at a zero gap only when both objects carry known, different nets; an unattributed touch is copper the pour owns, a same-net touch is a connection, and a stroked trace points the finding at its edge (12 findings to the 4 genuine 0.1 µm overlaps on the owner's 2 × 2 panel)
- **dfm:** treat the template's single mask allowance as a minimum, leave `mask_expansion_max_nm` unset, compare both sides with a 2 µm rounding allowance, and keep a negative expansion reported; a stage-1 profile keeps its mirrored maximum and the rule ignores the template-sourced mirror (1462 findings to 216)
- **ui:** stop the status coordinate card from warping the pointer on every frame; a warp is now asked for once per committed edit, is refused while a button is down, and the `wlrctl`/`ydotool` helper is opt-in in Preferences → Input (default off) with every decision written to the startup log

### Performance

- **ui:** stop asking for a repaint at the end of every frame; clips, cards, workers, the About confirmation, a pointer warp and the panel-tab drag ask for their own frames, the GPU watchdog wakes only a loop that owed one, and an idle window now draws nothing (600 frames and 17.9 % CPU per ten seconds before, 0 and 0.3 % after) while `--frames N` still renders exactly N

### Features

- **ui:** the Help window carries its own reading language: `HelpUi.language: Option<String>` follows the interface until an `EN`/`RU` chip is clicked, `read_in` rebuilds one cached `Localizer`, and the chips, the search hint, the topic list, the page, the check line and the clip captions read it while the window title, the ribbon and every panel keep the shell's localiser. The search indexes the reading language, a topic change or a reopen keeps the choice, and choosing the interface language again clears it. Tests click `RU`, read Russian prose with an unchanged English interface, click `EN` and follow again, and find a Russian topic by a word only the Russian page holds

- **ui:** a quoted Help label stays in the interface language: the guide's backticked spans are looked up in a value-to-key index built with each locale (`Localizer::key_for_label`, `leading_label`) and printed through the interface localiser whenever the reading language differs, so `Файл → Открыть…` reads `File → Open…` under an English interface while the prose stays Russian; a menu path resolves part by part, a label with a suffix (`Apply to D…`, `Selected: N`) keeps its suffix, and a key name or file name with no key is left as written. Tests pin the exact label, the menu path, the suffix and the untouched key name, and the i18n crate pins the index for both languages

- **model:** the stencil job gets its own datum: `OriginKind::Stencil` and `Origins::stencil`/`stencil_or_space` sit beside Space, grid, film box and panel array but never follow Space, so setting the stencil origin leaves the other four where they are and setting any of them leaves the stencil alone; clearing it reads `None` and falls back to Space for display, not by copying it. In Stencil the datum window names the origin the command will move, offers `Return to the Space origin` with a sentence saying Space is not erased, and the Coords readout and Info card read from the stencil origin when one exists; CAM, DFM and Panel keep reading Space. The stencil export now copies the paste layers by `-stencil_or_space()` — apertures, attributes, holes and arc hints kept — and the status line, CLI text and `datum` schema field name the datum used, so the file and the screen agree. `board.origins.stencil` is optional and an archive without it reads `None`, so `VERSION` stays 6 (ADR 0016). Tests pin each origin moving alone, the old archive, the round trip, Stencil versus CAM readouts, clearing back to Space, and the exported points with and without a stencil datum

- **ui:** arm the stencil aperture tool instead of firing on the first click: `New aperture` in Stencil is now a `Pending::StencilAperture` command that collects pads before it opens the window, so a set can be built across the board. Only a flash on top or bottom copper joins; a silkscreen mark, a pour, an inner layer or a paste opening is refused at the click with `stencil-aperture-needs-pad` and does not count, a second click takes a pad back out, and a box collects every eligible pad inside it. The status line reads `Open stencil aperture: N pads · right-click to confirm · Esc to cancel`, the toolbar shows the tool active, and the menu entry arms without a selection. The right button refuses an empty set with `stencil-aperture-empty` and otherwise opens the window on the collected pads; `Esc` disarms and clears the set. Arming ignores whatever was selected before it, and tests pin the route, the kind and side rules, the toggle, the box, the empty confirmation and that stale selection

- **ui:** fill an existing profile from a template without losing a hand edit: the editor's template, level and foil chips choose a fill source, and **Fill from template…** passes it to `Template::fill_profile`, which writes only limits that are unset or were filled from a template before (including NCAB's guideline rows) and keeps values the user typed or that came from an IPC standard. The profile's id, name and IPC class stay, every written limit records the new template, level and foil, and the window and status line report `Filled 12 of 29 limits; 5 manual kept`; the fill is one profile-book write because the book has no separate edit history. Tests pin an empty profile filling, two manual values surviving with the count, and a second fill at another level moving only the templated values

- **ui:** a template import reports what it did and a broken file is never hidden: the profile window shows `Imported rezonit-rigid (18 rows)` or the reader's exact refusal with its field or row, keeps the line in the window and mirrors it on the status line, clears the chosen path and reads the store back at once. `TemplateLibrary` keeps a `TemplateEntry` for every JSON file (path, id, name, error), so a file that does not validate appears as `rezonit-flex.json — cannot read: <reason>` with a Delete action and cannot be chosen, and a folder that cannot be read is reported once instead of as an empty store. Delete takes the file path, so a broken file can be removed; profiles are separate data and keep their origin. Tests pin the import read-back, the blank-`source` refusal that writes nothing, the broken file with its reason, its Delete, the unreadable folder, and a profile surviving template deletion

- **ui:** give Preferences an explicit **Apply**: the footer writes `layout.json` at that moment, moves the applied copy and shows `Saved · 14:32` in the window and on the status line; **Apply & close** does the same and closes. Apply is enabled only while the layout differs from the startup or last-Apply copy, so the end-of-frame automatic save does not disable it, and a failed write reports the error while keeping the old file and the change in memory. `Reset all settings…` replaces the one-click `Reset layout` behind a `Reset`/`Cancel` row that lists theme, units, panel widths, ribbons, shortcuts, recent files and window positions, and the same question opens from the View menu; the per-mode ribbon reset asks and offers `Undo`, and the all-modes ribbon reset asks. A layout that fails to parse is renamed to `layout.json.broken-<timestamp>` before defaults are written and the footer and status line name the path; an older-version file is kept the same way. Tests pin dirty/clean Apply, the confirmation and failure sentences, a failing write, reset confirmation and undo, append-only adoption, and every field read back by a fresh `Layout`

- **ui:** make ribbon separators editable entries: a divider is the name `separator` in the mode's stored `order`, the factory lists carry one at every group change, and the mode keeps its own through serde and a restart. Preferences → Tools shows the catalogue's `— separator —` row, whose plus or double click inserts one before the last command, and the right pane draws each separator as its own row with the same grip, arrows and ✕ as a command, so it can be dragged, moved and removed. A leading or trailing divider is dropped, two in a row collapse into one, and removing a command takes a divider that would be left dangling with it; the catalogue's hidden set still remembers a removed command. Tests pin insertion, the refused ends, collapse, move, removal, the dangling case, persistence and the width each divider adds to the row

- **ui:** the DFM dock has two states. Before a run it is `DFM · Custom 1 · not run` (or `DFM · no profile · not run`), one primary **Run DFM**, and a closed **Setup** row whose summary names the limit sources and the netlist; an earlier run of the same board adds `Last run · 2 min ago`. After a run the age is the kicker, `0/236/9` take the severity colours with a green zero, `12 waived · 3 rules · 2 layers` follows, the top three rules are ordered by count and filter the checklist, and **Open checklist** is primary with **Run DFM** and **Waive…** beside it. Setup remembers its state for the session and opens to the profile chips and actions, the 29 sourced limits and the netlist file and actions; it starts closed in both states, and with no profile the closed row offers **New profile**. At 300 the summary wraps and the result actions stack, no row leaves the dock, and the footer keeps `38063 objects · 11 layers` with the stale note. The always-visible limits table, netlist block and findings placeholder are gone
- **ui:** the DFM dock reads as a report instead of a settings form: `DFM · Custom 1 · 0 errors · 236 warnings · 9 info` takes the theme's severity colours, says `not run` with only **Run DFM** before a report and puts **Checklist** beside the run afterwards. Limits are a table of the editor's 29 rows with a `template`/`IPC`/`manual`/`not checked` source column, the `17 template · 1 IPC · 0 manual · 11 not checked` line and rows that open the profile window; the netlist is one count-and-source line (`634 imported (netlist, propagated)` or `368 extracted`) with one Attach/Replace action and Remove in a small menu, replacing the old `Выбрать…`/`Extract netlist` pair and the `.N` hint; findings filter by severity, carry the waived scope and rank the top three rules by count. The footer stays outside the scroll at `38063 objects · 11 layers` with the stale note after an edit, below 340 points the header takes two lines and the limits source moves into the tooltip, and no row asks the dock to widen. The profile window's footer gains the **Delete** that left the dock, asking once before it removes the profile. Fourteen panel tests pin the two header states, the report counts, the profile's source counts, the three netlist states, the rule ranking, both filter clicks, the footer and both widths
- **ui:** the DFM profile window is two columns at 780 × 620 (minimum 560 × 620, maximum 1040 × 900) with its target remembered in `layout.json` and a stacked single scroll below 720 points. The left column is the identity: name, installed templates plus an empty profile, `Import…`, one delete per template, and level, foil and IPC class as one-line rows. The right column is the summary of the limits that will apply, grouped by source with a count — template naming the template, level and foil, IPC naming the edition and class, manual, and not checked — recomputed from the chosen template, level, foil and class without writing the draft; an unset limit says `not checked` instead of disappearing and a changed row still moves to manual. The footer carries Cancel and Create/Save, `Esc` cancels, `Enter` saves when no text field has focus, and a changed profile shows the dirty note. Seventeen tests pin the sizes, the narrow stack, the source counts for a template and an empty profile, the level and foil preview, the unset rows, the missing-template note, Save/Cancel and the two keys
- **ui:** templates are user files the profile window lists, imports and deletes: `TemplateLibrary` reads `~/.config/etcharion/dfm-templates/*.json` beside the profile book, validates an imported path with `Template::from_json` and copies it to `<id>.json`, and removes one by identifier without touching the profiles made from it. The creation wizard offers `Empty profile` plus installed templates, a delete button per template and an import row; an empty store says how to add one and names `docs/templates/rezonit.json` and the fabricator form as text, not a fetching button. A profile whose template file is gone keeps its recorded id and shows `template no longer installed`. Four library tests pin the empty store, the example import with its rows, a blank `source` refused before writing and deletion leaving the profile intact; a window test pins the origin note and the filled 0.200 mm trace width
- **dfm:** check a derived microvia's lands and drill against one fabricator's HDI guideline: `microvia_capture_min_nm` compares the pad on the outermost layer of the span, `microvia_target_min_nm` the pad on the innermost one, and `microvia_diameter_min_nm`/`microvia_diameter_max_nm` the drill. Every field is optional and only a set field fires; a non-circular land is skipped, and a `no span` or `unknown` span becomes one counted info row rather than one per hole. The numbers are NCAB's class-dependent advice, not IPC; a template that carries the rows records `NCAB, class N` and a hand edit records `manual`. Six rule tests pin the capture, target, drill-range and counted no-span cases, and a template test pins the provenance strings
- **dfm:** check the press-out dielectric thickness between adjacent copper layers: `Profile::dielectric_min_nm` defaults from the IPC class when the JSON omits it (class 2 and 3 → 0.065 mm, class 1 → 0), an explicit 0 disables the check, and a pre-2024 drawing keeps 0.090 mm only when the field is raised by hand. `stackup.dielectric` reports the thinnest offending dielectric row with its copper pair and the limit; a missing stackup or a zero-thickness dielectric row becomes one info row, `stackup has no dielectric thicknesses`. The value is IPC-6012F from a secondary source and the provenance string says `(secondary)`. Seven tests pin 0.060/0.065/0.066 mm, the class-1 silence, the class-3 default, a raised 0.090 mm field against a 0.080 mm row, and the two info cases
- **model:** a net carries its own peak voltage: `Board::net_voltages` maps the `.N` name to volts, the project writes `board.net_voltages` beside `object_nets`, and `VERSION` stays 6 because the object is optional and a missing one reads as empty (ADR 0015). The Info card edits a value with three decimals as one history step; zero is not stored, so ground is an absent entry. A pair uses `max(profile.spacing, IPC(|V_A − V_B|))` when both nets state a value, the known magnitude against zero when only one does, and the profile-wide `voltage_v` only when neither does; a pour takes the same limit and the finding names the pair and difference
- **dfm:** derive a drill hit's layer span instead of storing it: copper flashes within 5 µm of the hit name the layers, the stackup rows between the first and last give the depth, and the microvia aspect is computed from them. One pad or none reports `no span`, a missing or zero-thickness stackup reports `unknown depth (no stackup)`, and a measured ratio above the limit is an error naming the span, depth, diameter and ratio. An exact-coordinate map handles the common case and the 5 µm R-tree search is the fallback; 2 000 vias cost about 63 ms in the debug test profile
- **dfm:** apply IPC-2221B Table 6-1 conductor spacing from two profile rows: `voltage_v` (peak volts between conductors, 0 = ignore) and `conductor_condition` (`B1` internal, `B2` external uncoated, `B4` external coated; default `B4`, because a board is normally mask-covered). A pair takes `max(profile spacing, IPC limit)`; inner copper is always `B1`, masked outer copper is `B4`, an outer pair touching a mask opening is `B2`, and an outer side with no mask or a gap the model cannot prove covered also takes `B2`, the larger column. The finding names the column, voltage and value, the Markdown and window headers print `Spacing: profile 0.150 · IPC-2221B 2.50 (B2, 325 V)` when the IPC limit governs, and the old profile JSON reads as 0 V and `B4`. Twelve tests pin 0 V, 48 V in all three columns, 325 V, 1000 V, the defaults, the inner-layer override and an exposed outer gap; 1000 V `B4` is 2.325 mm because 0.80 mm is the base row, not 2.50 mm
- **ui:** attach an IPC-D-356A netlist in the DFM panel: the netlist row shows the file name or `нет`, offers `Выбрать…` and `Убрать`, and filters the existing browser to `.ipc`, `.d356`, `.net` and `.txt`. Attaching re-runs an open report or arms `Run DFM`; a folder with exactly one netlist is attached on open and says so in the status line, while two are left for the picker. The file is parsed beside the board and applied to a copy for each run, so removing returns the report to `Nets: N extracted`, and the header and row share `Report::net_summary` plus the matched, unmatched, unnamed and skipped counts. No archive field is added: a saved project remembers only the board and the file is re-attached after reopening
- **dfm:** import an IPC-D-356A test netlist: `--netlist <file>` reads `317` and `327` records, decodes UTF-8 or Latin-1 names, treats `N/C` as no net, scales `CUST 1` as micrometres, counts malformed lines instead of panicking, and caps the file at 256 MiB and 1 000 000 records. Each point names the smallest copper pad whose flash contains it within 5 µm (or lies just outside), the access code limits the search to the top, bottom, inner or every copper layer, a pad whose `.N` already differs keeps the artwork's name and is reported once as `netlist.conflict`, and the header says `Nets: N imported (netlist)`. A folder with exactly one file whose head names IPC-D-356 is used without a flag; the report prints the file name only, or `a private netlist` under `ETCHARION_PRIVATE_ROOTS`
- **dfm:** propagate a netlist name through the copper it touches: after a pad receives an IPC-D-356A name, the connectivity groups the rules already build give that name to every pad, trace, arc and region in the same conductor, so a trace touching a named pad stops being anonymous. A group with several netlist names stays one named short; a group with one artwork name and netlist names is one `netlist.conflict` that keeps the artwork's name and says which met. The header becomes `Nets: N imported (netlist, propagated)`, the report names the few conductors that stayed unnamed and their kinds, and pads on a negative plane are left alone because their flash is a clearance opening, not copper. On a customer Gerber folder the unattributed objects fall from 23 695 to 7 788, identical to the ODB++ job, and `copper.spacing` sites from 6 084 to 5 996; the 4 787 of ODB++ remain lower because per-layer propagation cannot cross the missing drill stack
- **gerber:** read the net a Gerber object states: `%TO.N` becomes the object's `.N` and stays in force until `%TD*%` clears the set or `%TD.<name>*%` removes one entry, regions included; the first comma-separated field is the name, so `\u002c` and quotes stay verbatim and `%TO.C` is never mistaken for a net. The DFM treats a file with any named copper as `Imported`, names both nets in a short and reports each unnamed conductor as `copper.unattributed`, while a file without `%TO.N` keeps `extracted`; a malformed attribute is skipped and counted rather than refusing the file
- **dfm:** use the net names an artwork states instead of the extractor's guess: `imported_nets` turns each copper object's `.N` into one id per distinct name with `NetSource::Imported`, the CLI and the UI DFM job try it first and fall back to geometric extraction only when no copper object names a net, so the header says `Nets: 634 imported`, `Nets: N extracted` or `Nets: not checked` for what the run had. On the customer ODB++ job and IPC-2581 document the header moves from 233/223 extracted to 634 imported; `copper.spacing` sites go from 236/244 to 5 041/5 452 because a pad in a pour's clearance hole no longer shares the pour's extracted id, the junction rows fall silent, and no new `copper.short` appears
- **ipc2581:** keep the net scope an element sits in: a `Set net` around layer features and a `PadStack net` around a component's pads now give every pad, line, polyline, arc and region the innermost name as its `.N` attribute, `No Net`, an empty name and `$NONE$` are not names, a nested scope that contradicts its parent is counted once and the innermost name kept, and pads merged from outside a `LayerFeature` are named after the merge so their attribute pool survives. With names the DFM header says `imported` and a crossing conductor names both nets; a document with no `Set` or `PadStack` net names nothing and the extractor remains the fallback
- **odbpp:** take a job's net names from its own `eda/data` netlist and write each name into the feature's `.N` attribute: `FID C <layer> <feature>` names the record by its position in the layer's features file, the reader keeps that position while it builds the layer, a feature named by two nets is left unattributed and counted once, and component pins still resolve through `netlists/cadnet/netlist`. With names, the DFM header says `imported` and clearance can tell two nets apart; a job without `eda/data` names nothing and the extractor remains the fallback
- **ui:** keep customer folders out of the interface: `--no-recent` on a bare launch or `view` records no path for the session, `ETCHARION_PRIVATE_ROOTS` (colon-separated on Unix, semicolon on Windows, both accepted on Unix) drops every path equal to or under a listed folder from the recent lists, the browser history, the startup log and every layout write, a stale entry disappears as the layout is read, a sibling with a common prefix is untouched because comparison is by component, and the status line and log say "a private job" instead of the path; it is a courtesy, not a security boundary
- **ui:** waive by rule and layer in one action: the `×216` count on a DFM rule row opens a menu that accepts the rule on one layer or on every layer with the same reason a single finding asks for, stores one entry (`rule`, optional `layer`, `profile`, `reason`, `created`, `count_at_time`) instead of one per finding, and keeps the header honest with `49 errors · 429 warnings · 216 waived`; waivers match on the profile, so one profile's decision does not silence another, waived rules stay listed dimmed with their count and their own un-waive, two layers of one rule coexist, old single-finding waivers still load, and the clear button removes both kinds after one confirmation
- **ui:** the copper selection is visible on a pour: the Select tool tints and outlines the selected objects with the same marks a finding uses, at a rim of at least 1.5 pt at every zoom, and the bounding-box overlay follows the preference upwards but never below 1.5 pt; the old hairline box sat on the copper edge with no fill and disappeared over a pour or at a fit zoom
- **ui:** a DFM finding marks the copper it compared: locating a row queries the pick index around the site and both ends of the measured pair within the finding's limit (capped at 1 mm), paints each object with a light tint and an accent rim at least 1.5 pt wide, and lists the first five in the card by kind, D-code or width, absolute centre and `.N` net, with «…и ещё N» for the rest; a hidden finding layer keeps its camera target and names the hidden layer, a stale report finds nothing, and Escape drops the mark
- **ui:** group DFM limits by source, mark unset and unmeasurable rows with their reason, re-fill only IPC values when the class changes, and print the template, level and class in the DFM header
- **dfm:** check via diameter, inner-layer plated-hole clearance, non-plated-hole clearance and the scored-edge inset from the template, add the IPC-7525B paste area ratio and IPC-2226A microvia aspect, and name the value, limit and source in every new finding
- **dfm:** no profile ships; create one from the Rezonit capability template at a service level and foil, edit it freely, and carry an IPC class through the store and the report header
- **ui:** the DFM profile window creates a profile from a template or an empty form, shows unset limits as unchecked, and deletes without falling back to a built-in

### Documentation

- **dfm:** say how the IPC-2221B voltage column is chosen, why an unprovable mask web takes the conservative `B2`, that a per-net voltage needs a model change and an ADR, and that IPC-2221 is a design reference rather than a safety standard

- **dfm:** a section that separates unusual-but-legal geometry from a real defect

- **dfm:** cite the secondary IPC editions beside every fallback, say which limits are not implemented and why, and list what still needs the owner
- **dfm:** a fabricator capability form to ask a shop for, and the minimum profile it becomes

- **shell:** name the real Help chapter mapping, including the shared edit, draw and parts page

- **agents:** count the four snapshot baselines and list the public documentation pages

- **ci:** say what the jobs really do: the bench uploads criterion without comparing budgets, and the conformance check reads only `standards/` and `conformance/`

- **truth:** make the front page, shell, trademark, asset, package and docs index match the program: Windows and DX12, the Trim modes, Help, About, the volume list, the 430/400 panel widths, the single `icons.zip` and the removed still diagram

- **truth:** name the Linux build packages and the startup log, and say the detailed first-run guide is Russian-only
- **readme:** say the stages are complete up to the current one, and point at the roadmap for the per-stage history

- **roadmap:** repair the stage history into one chronology, fold the duplicate rows, move 0.824 after 823 and mark the oracle-era acceptance rows as historical

- **windows:** name the uninstaller the NSIS installer actually writes, and say a portable copy has none

- stop naming the private repository in the public tree

- publish the engineering rules and say how to contribute

- **adr:** number the new records after the existing ones

- **conformance:** say which check proves what

- **shell:** describe the export dialog, the Parts window, the real key bindings, the DFM staleness rule and Help → About, and drop the native-picker claim
- **automation:** make `--dry-run` resolve the profile, pour layer and panel cap, and say so
- **formats:** say a hinted arc is written as `G02`/`G03`, and record the panel cell cap

- **help:** the first-run guide and its clips match the program, claim by claim

- keep an append-only metrics log
- **roadmap:** record 0.0.13 as done and open 0.0.14
- **roadmap:** consolidate the remaining work into a backlog
- **shell:** describe the current panel, grid and snap behaviour
- **agents:** close the gaps the audit found
- **backlog:** put the health-pass findings first and correct the tail
- **gerber:** explain the round-trip gap and pin it with a test
- **adr:** 0007 replace the behavioural oracle with conformance
- **conformance:** a generated matrix, and a gate that keeps it true
- **agents:** conformance replaced the oracle, and the rules say how
- **agents:** 0.1.0 waits for an explicit owner command
- **agents:** record the snapshot exception
- **formats:** declare the limits every reader enforces, with their code paths

### Fixes

- **render:** log every surface failure and device loss, rebuild the board pass and atlas once after a resume or focus regain, and offer `View → Rebuild GPU resources` / `Ctrl+Shift+G` plus a device-lost panel, so a black window after Wayland suspend leaves a startup-log reason and a way out instead of silence

- **app:** send `ETCHARION_LANG` through `language_of`, so an unknown value opens in English instead of exiting with `unsupported locale`

- **xtask:** resolve the build directory from `CARGO_TARGET_DIR` in one helper for `legacy`, both binary-backed `conformance` runs and the Windows packaging script, so an external target directory no longer reports "build the app first"

- **i18n:** drop the unused `fluent` dependency, and stop the gate from skipping an installed `cargo machete` because the inherited `CARGO_PKG_NAME` made its version probe treat the subcommand as a directory

- **ui:** compare the startup log's whole messages instead of searching the text, so the truncation and source-chain test passes from a checkout whose path contains the marker

- **ui:** open the side panels at 430 and 400 points, the width the working layout settled at

- **ui:** offer mounted filesystems and removable media as places beside `Home` and `/`, so a Linux file dialog can enter a stick or a second disk instead of typing its path, while Windows drives reach the same list

- **windows:** rebuild the portable payload from an empty folder and tell the reader to unblock a downloaded zip, so the portable copy matches the installer's program and is not blocked silently

- **app:** read file names as `OsStr`/`Path` end to end, keep Unicode in the default save name, and pin the owner's Cyrillic Gerber and drill names with a test

- **ui:** offer the drives at a Windows volume root, so the file dialog is not limited to the drive it opened on, while Unix navigation stays unchanged

- **windows:** write a startup log before the window and log panics, so a launch that dies without a console leaves the step and the full error on disk

- **windows:** link the MSVC runtime statically and ask wgpu for Vulkan before DX12, so the exe starts on a clean system and names a missing driver instead of saying "no adapter"

- **app:** build the release Windows binary as a window program, so no console window opens before the interface, while debug builds keep the terminal

- **ui:** make Delete and Edit → Delete one path, so both act on the selection and both arm the Panel tab tool, instead of the key deleting and the menu arming

- **i18n:** localise every refused edit's status line through `EditError::key`/`args`, and print the Russian measurements with the point the fields use
- **ui:** give each export format card an accessible radio-button name and each aperture arrow an action label, with kittest coverage of the export cards

- **model:** widen the object point and hole ranges to `usize`, so a layer past `u32::MAX` points cannot alias a neighbour, and refuse an archive member that yields fewer bytes than it declares

- **app:** give the ODB++ unzip root and the print PDF unpredictable names, refuse a non-positive `%SF`/`%LS` scale and drop an unrepresentable offset instead of saturating it, and neutralise the owner's board and path names in the docs and test names

- **gerber:** cap the objects `SR` and `AB` can produce, and saturate `Nm` arithmetic so an extreme coordinate cannot panic; cap the panel grid a manifest may ask for

- **ui:** key the DFM report on the board the job ran against, so an edit during the run or a part or stackup change keeps the findings stale

- **app:** sanitise a layer name before it becomes an output file, so `%LN` and a manifest cannot write outside `-o`, and refuse an ODB++ matrix name that leaves the job root

- **ops:** validate a net, an aperture scan and a via before writing, refuse a drill D-code that names another tool, and undo the tool with the via

- **ops:** keep the arc hint and the net when an object is restored, so a move no longer exports an arc as chords and undoing a pour no longer strips every `.N`

- **about:** centre the author row and the link buttons with the layout, and let both copy buttons end on the block's edge

- **ui:** commit a dragged tab field once on release, while a typed value and an arrow key commit at once

- **panel:** select a tab on the press that starts its drag, so one motion moves it

- **help:** drop the still picture and its captions that the sections and clips replaced

- **about:** centre the author and the links as one column

- **ui:** give arrows, operators and the copy glyph a bundled face, and draw quoted paths in monospace

- **project:** store the board's name instead of the window title, so reopening adds no `Etcharion — ` prefix

### Features

- **cli:** accept `--version` and `-V` as aliases of `version`, name all three spellings in the usage and cover each in the CLI test

- **ui:** redraw the twelve help clips on one canvas, with real proportions, a haloed pointer and a motion test per clip

- **ui:** build the About window on the finished brand

- **help:** the first-run guide reads as named sections, with the clip at the end of the section it shows
- **help:** twelve painter clips in the Help window, with one pause for all of them

- **app:** start the interface in the system locale, and let `ETCHARION_LANG` override it

- **ui:** merge Cut into Trim, one tool with an object cut and a line trim

- **ops:** trim every trace, arc and region a drawn line crosses, as one undo step

- **panel:** put every fiducial pad and mask opening on both copper sides, and let the spec choose `Both | Top | Bottom`

- **panel:** place a tab from the spec's hole count and mouse-bite drill, so 5 holes make a 4.5 mm bridge

- **panel:** export a tab's waist and fillets as true `G02`/`G03` arcs and draw them adaptively at any zoom

- **panel:** compute a tab's width from its hole count, so 3 holes build 3.0 mm and 5 build 4.5 mm at a 0.25 mm ligament

- **panel:** make a rail bridge carry the same two hole rows as a board bridge, and draw the body as a filleted contour

- **panel:** draw a dragged tab's snapped channel as a dashed ghost

- **panel:** build every tab from one bridge template and snap a manual one

- **ui:** keep a ribbon arrangement per mode and edit it on two panes
- **ui:** draw Preferences on the app's panels and list the icons as thumbnails
- **ui:** open Preferences on a card grid with the topic's page under it
- **render:** select the Vulkan device explicitly and present on it
- **viewer:** parse Gerber and draw a real board on the GPU
- **ui:** add the egui shell, Excellon drills and an offscreen benchmark
- **pick:** click an object in a million-object board
- **render:** drop sub-pixel geometry and label D-codes
- **project:** read and write the v6 archive, with oracle interop
- **ops:** edit objects with undo, and write Gerber and Excellon
- **geom:** boolean kernel over rings
- **ops:** pour a layer into regions
- **geom:** stroke traces so a pour sees real copper
- **odbpp:** read ODB++ jobs
- **ipc2581:** read and write IPC-2581, and write ODB++
- **dfm:** rule engine, profiles and reports
- **dfm:** copper spacing and a findings list
- **ops:** array a board into a panel
- **model:** stackup rows, validation and an isometric preview
- **netlist:** extract connectivity from copper geometry
- **model:** reusable library items, apertures and footprints
- **project:** run automation recipes
- **ui:** rebuild the shell around modes and overlay panels
- **ui:** group layers by kind and tab the table
- **ui:** Analysis mode with a finding card
- **ui:** Panelize mode builds a panel from the specification
- **ui:** Aperture and Component modes over the library
- **ops:** derive paste from copper and meter its release
- **ops:** compensate copper for etching and film shrinkage
- **ui:** edit the stackup in its window
- **ui:** shape the stackup preview from the board outline and its drilled holes
- **ui:** command palette, help and the missing view shortcuts
- **ui:** named workspaces for layout, mode and theme
- **ui:** stencil recipes and authoring dialogs
- **ui:** adopt the V5 console language
- **ui:** persist preferences and finish the console details
- **xtask:** compare the committed parity corpus
- **diff:** compare two board revisions
- **ui:** run DFM and netlist on worker threads
- **model:** place components and read them from ODB++
- **ipc2581:** read placed components and their pins
- **dfm:** skip same-net clearance and measure annular rings
- **ui:** enlarge the type scale, size panels to content and add snapping
- **dfm:** check drill aspect ratio
- **dfm:** check mask expansion and silkscreen
- **cli:** add info, debris, accept and batch
- **netlist:** select probe candidates
- **project:** extrude the board to OBJ and STL
- round-trip components through ODB++ and IPC-2581, add BOM
- assembly checks and pick-and-place positions
- **dfm:** accept findings with waivers
- **dfm:** measure clearance to pour boundaries
- **cli:** parse, native, schema and export aliases
- **cli:** finish the reference command set
- **ui:** an orbitable 3D view and draggable panel widths
- **dfm:** pour-to-pour, mask webs and hole spacing
- **ui:** edit a component pin net
- **project:** persist components in the archive manifest
- **ui:** separate mouse and touchpad gesture profiles
- **panel:** tabs, mouse bites, vents, rotation and bad-board marks
- **ops:** make heavy commands undoable
- **ui:** edit layer name, purpose, side and object aperture/polarity
- **app:** build a fabrication package in one command
- **diff:** compare components, pin nets and connectivity
- **library:** a portable package, authoring and search
- **ui:** open, save and remember the boards the shell has seen
- **dfm:** report the same outcome as the reference engine
- **dfm:** measure clearance edge to edge, not box to box
- **ui:** import the icon pack as one archive, with built-ins as fallback
- **project:** expose the guarded zip reader for non-project archives
- **ui:** lay the shortcut reference out as a fixed two-column table with every group header

### Performance

- **ui:** build the drill row's label, size, localised names and search haystack once per board, and carry a lowercased search vector with the net report, so neither table formats or lowercases a row per frame
- **ui:** build the scene, the GPU pass, the pick index, the connectivity and the pin report after an edit on workers that serve the newest board only, so the click returns inside a frame (904 → 0.06 ms debug on 38 060 objects)
- **ui:** find the Trim line's crossings through the pick index and reject a segment by its box first, so the preview costs what it crosses rather than what the board holds (5.8 → 0.33 ms debug on 32 000 objects)
- **ui:** draw only the rows in view in the aperture, nets, findings and DFM tables, and flatten the findings groups so an open rule costs its band rather than its members (79.8 → 0.41 ms debug on 5 000 rows)
- **ui:** query the D-code anchors for a viewport snapped to a quarter-screen cell and key the label buffer on the anchor set instead of the camera, so a pan re-uploads once per cell rather than every frame (21 → 0.0004 ms debug, 1.5 MB/frame → once)
- **ui:** draw a round pad in the pad stack as one circle from a cached radius instead of a sixty-four-point outline built per frame, and reuse the hole buffer (1.03 → 0.18 ms debug, 0.29 → 0.02 ms release on 300 holes); the pick index was measured at 1.39 ms against the 0.08 ms drill walk and refused

### Fixes

- **ui:** start the Panelize array step expanded, and let every panel length field take a fraction (three decimals, 0.05 mm step) while the counts stay whole numbers

- **panel:** score a cell border only for a V-cut frame, so Mixed and Tabs keep no gold line on the board edge and nothing crosses the moat at a tab

- **panel:** box only the scored cell edges of a mixed array, so the rail keeps its outline and no second line sits on the board edge across the tabs

- **ui:** let Panel run `Move`, `Rotate`, `Copy`, `Mirror` and `Delete`, and adopt a newly applicable command into a mode whose saved list predates it

- **ui:** keep the Tools page inside the card that holds it, so opening Preferences no longer widens and re-centres the window

- **ui:** give `Select tabs` its own cursor icon so the ribbon's `Move` entry is the only four-way move

- **ui:** draw a selected, staged, dragged or ghost tab's real waist-and-fillet contour instead of its rectangle

- **panel:** anchor a tab to the board and rail outlines, cut the router's waist into the bridge, and drill `tab_holes` per row
- **ui:** order the stackup by the board's layer list and number its dielectrics by position
- **ui:** keep the inspector width fixed and make snapping explicit
- **ui:** exaggerate preview thickness
- **ui:** contain panel bodies and anchor the grid in world space
- **ui:** fit after resize and snap to the nearest vertex
- **render:** prefer pads when picking and snap to the picked object
- **ui:** anchor slider zoom at the cursor and cap panel width
- **ui:** handle pinch zoom and make the board origin real
- **app:** keep panel instance names and report net-aware DFM
- **project:** keep edited geometry in the archive
- **ui:** save only into a project file
- **dfm:** quote the limits the fabricator actually quotes
- **dfm:** a zero mask minimum is a limit, not an absence of one
- **gerber:** let the X2 file attribute decide the layer function
- **excellon:** a routed slot is one object, not a hit at each end
- **conformance:** make the gate fail when it cannot see
- **schema:** describe every report, not just three
- **parsers:** two panics on malformed numbers
- **parsers:** saturate hostile coordinates and refuse counts above the declared limits
- **excellon:** refuse an `R#` repeat above 1 024 instead of clamping it
- **ui:** follow the tool-options strip's width in one frame, with a two-point hysteresis
- **ui:** open Preferences at a fixed size and scroll each page in a fixed viewport
- **ui:** clamp a remembered Preferences rectangle to 900 by 720 and centre it
- **ui:** give Preferences Help's window, list, search and page metrics
- **ui:** force the computed rect on the frame Preferences and Help open
- **ui:** converge the topic windows to their target rect across frames
- **ui:** save the target rectangle of the topic windows, not egui's reported one
- **ui:** open Reports, Shortcuts, Datum and Quick part at one stable size
- **ui:** one ribbon arrangement for every mode, edited once and shared by CAM, DFM, Panel and Stencil
- **ui:** keep the grid step editable with grid snapping off
- **ui:** keep the Coords rows and the hint inside a narrow left stack
- **ui:** arm the pointer warp only on a real press, not a held launch button
- **ui:** split Preferences into six topics laid out like Help, with a search and a fixed row grid
- **ui:** force every floating window for two frames instead of chasing a rect that can never match
- **ui:** keep Preferences at the size its window was given, with a one-column card grid and stacked ribbon panes when narrow
- **ui:** open the topic windows at 860 by 700, with a 1000 by 900 maximum
- **ui:** move an older save's 860 by 520 topic-window default to the taller one
- **ops:** place a perforated tab by hand with its bridge, drill row and copper keepout
- **ui:** adopt a ribbon command the saved per-mode arrangement has never seen
- **deps:** update `url` to 2.5.9 for RUSTSEC-2026-0592

### Maintenance

- **windows:** render the resource version and the copyright line from `Cargo.toml`, so the exe, the installer and the package README cannot disagree

- **changelog:** correct the generator header, map `build` commits and bring the Unreleased section up to the last twenty commits

- **windows:** ship the licence and the third-party notices in both payloads, with the installer's licence page

- **windows:** cross-build an x64 installer and a portable package from one staging folder

- **ci:** make the workflow and `AGENTS.md` agree, add the hygiene and Windows jobs, drop the duplicate deny job, and add the manual `fuzz-campaign` workflow

- **ci:** check the Windows dependency graph in `deny.toml`, and scan the tracked tree for private paths, stray archives and files above 1 MiB

- bootstrap the Etcharion Rust workspace at 0.0.1
- retire empty crates and unused dependency edges
- enforce code shape and record the test rules
- **deps:** make cargo deny run and pass
- **ci:** enforce one version of the egui family
- **conformance:** demote parity to legacy and wire the jobs
- **fuzz:** keep the committed seeds to the named four
- actually run the schedule jobs

### Performance

- **netlist:** index segments and regions, and read IPC-D-356
- **ui:** apply theme styles only when the theme changes
- **ui:** share the board with workers instead of cloning it

### Refactoring

- **model:** give every aperture an outline and normalise macros
- **ui:** put camera pan, zoom and fit in a tested module
- **ui:** split the shell into camera, canvas, chrome, panels and windows
- **app:** group command implementations by domain
- **dfm:** split rules by object family
- **ipc2581:** split the parser state machine
- **ui:** make grid snapping a pure helper

### Tests

- **ui:** give the finding group its own snapshot after the widget was renamed

- **ui:** drive the chrome with egui_kittest
- **parity:** compare the info report against the oracle
- **standards:** fabrication limits as cited data
- **conformance:** cases and a runner, on top of the requirements
- **conformance:** the Ucamco corpus, by hash and not by commit
- **conformance:** an independent DRC on the same board
- **conformance:** boundary cases for three fabricator limits
- **conformance:** three more limits at their boundary
- **conformance:** the multilayer column, proved by geometry
- **conformance:** the last three fabricator limits
- **fuzz:** gerber and excellon targets in CI
- **readers:** adversarial fixtures for empty, truncated, wrong-unit and extreme inputs
- **fuzz:** ODB++, IPC-2581 and project-archive targets
- budgets, property checks and allocation guards
- **ui:** three opt-in widget snapshots

