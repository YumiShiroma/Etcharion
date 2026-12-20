# A practical DFM guide

Русская версия: [dfm-guide.ru.md](dfm-guide.ru.md).

Design for manufacturing is the step where the board is checked against what a
fabricator can actually build. The same Gerbers can pass one shop and fail
another, because the limits are a property of the process, not of the design.
Etcharion runs a profile — a set of numeric limits — over the board and reports
every place where the geometry is outside them.

The goal is not a board with zero findings. It is a board where every finding is
either fixed or deliberately accepted, and the acceptance is written down.

## The three inputs

1. **The board** — copper, mask, paste, silkscreen, drill and outline geometry.
2. **The profile** — the limits: minimum trace width, copper spacing, annular
   ring, drill range, aspect ratio, mask expansion, silkscreen width and so on.
   No profile ships: create the first one from a fabricator's capability table
   in the profile window, then edit it freely.
3. **The netlist** — which pieces of copper are supposed to be connected. The
   spacing rules only complain about copper that belongs to *different* nets, so
   without a netlist every object is its own net and the report fills with false
   spacing findings. Extract the netlist first.

## The workflow

1. Open the board and switch to **DFM**.
2. Choose a **profile**. The card under the chips shows the limits that will be
   used; multilayer boards resolve to tighter numbers than two-layer ones. If
   none exists yet, create one from a fabricator template — five example tables
   are compiled in and `Examples…` copies them into the template store, while
   `Choose…`/`Import…` loads another JSON — or start from an empty form.
3. **Extract netlist** if the count shows `—`.
4. **Run DFM**. The checklist fills with rule groups.
5. **Read the groups, not the instances.** Each row is one rule with the number
   of violations (`×32`) and the worst measurement against its limit.
6. **Click a finding** to locate it: every other layer is hidden, the camera
   moves to the spot at ten times the fit scale, and the rule's other sites are
   marked with arrows — red for errors, yellow for warnings, grey for
   information. An arrow on the edge of the view points at a site outside it.
   A rule row stands for many violations: its card counts the spots and the
   footer's chevrons, like `←`/`→`, walk them one by one, drawing the measured
   distance between the pair when the rule compares two objects. The outline
   stays visible throughout — it is the edge the finding is measured against.
   `Esc` or **Show all layers** restores the view.
7. **Repair** with the DFM toolbar: `Net`, `Connect`, `Trim` (Object), `Via`, `Draw trace`,
   `Move`, `Delete`, `Undo`, `Redo`. Draw trace arms on the active copper layer,
   takes a click per vertex and commits with the right button or Enter; the
   width sits in the status line. While drawing, the segment under the pointer
   is dashed, a ring marks the snapped point and its length is printed beside
   it, so you can see whether the next click is on the grid.
8. **Re-run** after a batch of repairs; fixing copper changes spacing, so the
   report is only meaningful after the fixes. The checklist marks itself
   `The board changed after this run` until the next run; a run requested while
   another job is busy starts when that one ends.
9. **Waive what is intentional**, with a reason. A waiver is stored per board,
   survives restarts, and is counted separately — the finding stays in the
   report, marked accepted.
10. Finish when the remaining errors are all waived. Warnings can be accepted in
    bulk or fixed later; information rows never need an action.

## Reading one finding

| Field | Meaning |
| --- | --- |
| Rule | What was measured, e.g. `copper.spacing`. Dotted: area, then subject. |
| Severity | **Error** — the shop cannot build it as drawn. **Warning** — it will build, but yield or quality suffers. **Info** — a note, not a defect. |
| Layer | Where to look. Board-level rules have no layer. |
| Measured / Limit | The value found and the value the profile demands. `0.011 / 0.200` is a violation; `0.250 / 0.200` would not be reported. |
| ×N | How many violations this row stands for. A row is one problem, not one instance. |
| Message | One sentence in words. |

The bar in the card shows measured against limit; a nearly empty bar is a
finding that is far outside the process window.

## What each rule means and what to do

### Copper

| Rule | Severity | Meaning | Usual fix |
| --- | --- | --- | --- |
| `copper.trace_width` | Error | The narrowest trace is below the profile minimum. | Widen the trace, or accept a finer process and change the profile. |
| `copper.spacing` | Error | Two pieces of copper on different nets are closer than the profile allows. | Move or reroute one of them; if the netlist is missing, extract it first. |
| `copper.pour_spacing` | Error | A pour is closer to an object (or another pour) than allowed. | Increase the pour clearance and re-pour, or move the object. |
| `copper.copper_to_edge` | Error | Copper is closer to the board outline than allowed. | Pull the copper in, or move the outline; a routed edge needs more room than a scored one. |
| `copper.short` | Error | One connected copper group carries more than one imported net. | Remove the bridge or fix the net assignment; only imported names can prove a short. |
| `copper.pth_clearance` | Error | Copper on an inner layer is too close to a plated hole. | Move the copper or pad, or enlarge the hole clearance. |
| `copper.npth_clearance` | Error | Copper on any layer is too close to a non-plated hole. | Move the copper or the hole. |
| `copper.scored_edge` | Error | Copper sits closer to the edge than allowed on a job marked by a `V-Cut` layer. | Pull the copper back from the score line. |
| `copper.junctions` | Info | Junctions where extracted net numbers disagree; connect a netlist for short checking. | No action unless short checking matters. |
| `copper.unattributed` | Info | Conductors that no name reaches, especially with an imported netlist. | Attach or complete the netlist. |

### Drill and via

| Rule | Severity | Meaning | Usual fix |
| --- | --- | --- | --- |
| `drill.diameter` | Error | A hole is smaller or larger than the process range. | Choose another tool, or resize the pad's hole. |
| `drill.annular_ring` | Error | The copper ring around a hole is too thin: `(pad − hole) / 2`. | Enlarge the pad or shrink the hole; a ring below the limit breaks in drilling. |
| `drill.no_pad` | Error | The drill has no copper pad at its centre on any layer. | Add the pad the hole was meant to sit in, or remove the stray drill. |
| `drill.hole_to_hole` | Error | Two holes are closer than the web the shop can keep. | Move the holes apart. |
| `via.aspect_ratio` | Error | Board thickness divided by drill diameter is too high. | Larger drill, thinner board, or a different via style. |
| `via.diameter` | Error | A hole marked as a via is outside the profile's via-diameter range. | Change the via size. |
| `via.microvia_drill` | Info | The hole is microvia-sized; it needs laser drilling. | No action, or confirm with the shop that laser vias are available. |
| `via.microvia_aspect` | Error / Info | Derived microvia aspect exceeds the limit (error), or its span/stackup is missing (info). | Adjust the via or the stackup. |
| `via.microvia_land` | Error / Info | Capture/target land and drill against the optional fabricator guideline. | Adjust the pad or drill to the guideline. |

### Solder mask, paste and silkscreen

| Rule | Severity | Meaning | Usual fix |
| --- | --- | --- | --- |
| `mask.expansion` | Warning | The mask opening is smaller or larger than the pad by more than the profile allows. | Adjust the mask expansion. |
| `mask.web` | Warning | Two mask openings are so close that the mask web between them will not form. | Widen the gap or merge the openings. |
| `mask.copper` | Warning | Copper sits too close to a mask opening; the mask may not cover it. | Move the copper or the opening. |
| `paste.stencil_wall` | Warning | A paste opening is narrower than the stencil wall the shop can make. | Enlarge the opening, or use a thinner stencil. |
| `paste.area_ratio` | Warning / Info | Opening area against its wall area at the stencil thickness is below the process ratio. | Enlarge the opening or use a thinner stencil. |
| `silkscreen.min_width` | Warning | A silkscreen stroke is thinner than the printer resolves. | Thicken the line or delete it. |
| `silkscreen.pad_clearance` | Warning | Silkscreen touches or nearly touches a pad; it will be printed on solder. | Move the text or trim the line. |

### Board and assembly

| Rule | Severity | Meaning | Usual fix |
| --- | --- | --- | --- |
| `board.size` | Error | The board does not fit the shop's panel or minimum size. | Change the outline, or pick a shop with a larger panel. |
| `outline.missing` | Warning | The board has no outline layer. | Add one; nothing can be routed without it. |
| `assembly.reference` | Error | A component has no reference designator. | Give it one. |
| `assembly.missing` | Warning | A component is in the netlist but not placed. | Place it or remove it from the schematic. |
| `assembly.component_outside` | Warning | A component sits outside the board outline. | Move it inside. |
| `stackup.dielectric` | Error / Info | The thinnest dielectric between adjacent copper rows is below the minimum (or thickness is missing). | Set or increase the dielectric thickness in the stackup. |
| `netlist.conflict` | Warning | The IPC-D-356 netlist and the artwork name a pad differently; the artwork name stays. | Fix the netlist or the artwork net attribute. |

### Panel handling

Panel rules run on an array rather than on the artwork, through the same DFM
report when the job carries a panel specification:

| Rule | Severity | Meaning | Usual fix |
| --- | --- | --- | --- |
| `panel.edge_clearance` | Error | Material between an image and the panel edge is too thin. | Add a rail or widen the margin. |
| `panel.rail_clearance` | Error | A rail is narrower than required, or rails are required and absent. | Widen or add the rail. |
| `panel.board_to_board` | Error | Neighbouring images are closer than the router allows. | Increase the gap. |
| `panel.tab_width` | Error | A bridging tab is narrower than the process minimum. | Add holes or widen the tab. |
| `panel.fiducial_count` | Error | Too few fiducials for the assembly requirement. | Add fiducials to the rails. |
| `panel.vscore` | Error | A V-score seam is narrower than the profile allows. | Move the seam or use routing. |
| `panel.mouse_bite` | Error | A mouse-bite drill is outside the fabrication range. | Change the mouse-bite diameter. |
| `panel.bad_board` | Info | Images deliberately marked bad. | None; the fabricator is told. |

## The order that works

1. **Netlist first.** A wrong or missing netlist poisons the copper rules.
2. **Copper spacing and width.** These are the errors a shop rejects outright.
3. **Drill and annular ring.** Fixing a pad changes copper spacing, so do it
   before the final spacing pass.
4. **Mask and paste.** Warnings mostly; a batch pass is fine.
5. **Silkscreen.** Cosmetic until it lands on a pad; fix the pad clearances.

Then run again from the top. Two or three passes is normal; the report is not a
one-shot grade.

## Fix or waive

Fix when the board can be changed without breaking the design. Waive when the
deviation is deliberate and the shop has agreed — a controlled-impedance stack,
a known connector footprint, a test point that has to sit near the edge. Always
write the reason: six months later "accepted" says nothing, while "J1 keep-out,
agreed with the shop 12.03" does.

Waivers are stored in `~/.config/etcharion/dfm-waivers.json`, keyed by the
board's layer names, so renaming the project or moving the folder keeps them.
Changing the stack (adding or removing a layer) is treated as a different board.

A rule that fires hundreds of times is one decision, not hundreds. The `×216`
count on a rule row is the waive menu: **Waive this rule on this layer** accepts
every instance of that rule on that layer, and **Waive this rule on every
layer** accepts all of them. Both ask for the same reason as a single finding,
store one entry (`rule`, optional `layer`, `profile`, `reason`, `created`,
`count_at_time`) rather than one per finding, and survive a restart. The profile
is part of the match: a waiver made under one set of limits does not silence the
same rule under another.

The header keeps both numbers — `49 errors · 429 warnings · 216 waived` — and a
waived rule stays in the checklist, dimmed with its count and a `waived: 216`
line that has its own **Un-waive**. Nothing that a waiver did not match changes
its severity. **Clear waivers** removes single and rule waivers together after
one confirmation.

## Common traps

- **A huge count is one rule.** `silkscreen.pad_clearance ×350` is one fix, not
  350: move the footprint's silk or adjust the rule.
- **Measured 0.000 mm** usually means two objects overlap, or a mask opening and
  a pad are the same size. Look at the spot before trusting the number.
- **The profile changes the verdict.** A 0.1 mm trace is fine for one shop and
  a finding for another; the report is only as strict as the profile.
- **Locating hides layers on purpose.** It is a reading mode; `Esc` brings the
  stack back. Do not edit while isolated unless the layer you see is the one you
  mean to edit.
- **Warnings are not noise.** Mask bridging and stencil walls decide yield; they
  just do not stop the board from being made.

## What is not a defect

Some findings look like errors to a person who does not trace boards for a
living, and the honest answer is that they are not defects at all. The list
below is the short version; each row says what the geometry means and who owns
the decision.

| What you see | What it is | Verdict |
| --- | --- | --- |
| A trace that joins a pad but does not pass through its centre | A conductor entering a pad off-centre. Nothing in IPC-2221/2222 requires the centre entry; teardrops are a reliability measure, not a rule, and a junction is judged by the reduction of its width (IPC-A-600), not by centring | not an error; add a teardrop if the joint will carry current or see thermal cycles |
| A pad and the trace on it reported at 0.000 mm | Two shapes of one conductor touching. Clearance is only measured between different conductors | it was a false positive; if the number came from an imported netlist, connect the netlist so the pair is known to be one net |
| Mask openings wider or narrower than one published "припуск", including a negative expansion | Fabricators adjust mask openings in CAM; KiCad's own manual expects the design value to be zero and the shop to compensate. A different opening is a request, not a violation. A negative expansion is often a **mask-defined pad** — a deliberately smaller solderable area, common on an RF filter ground paddle or a large tab — and the fabricator accepts it | a warning at most; waive it when the opening is intentional |
| `assembly.missing` on a set of Gerbers | The artwork carries no component or assembly data to compare | expected outside a project with components; waive the rule |
| Many findings with the same rule | One rule, one fix: a footprint, a mask layer or a profile limit | fix once, waive in bulk |

What **is** a defect, and stays an error:

- copper of two different nets closer than the profile allows — an unwanted
  conductor path;
- copper of two different nets that touch — a short, when the nets come from a
  file rather than from extraction;
- a trace narrower than the profile, an annular ring below the profile, a drill
  outside the range, an aspect ratio above the limit;
- a via diameter outside the published range, a plated hole too close to copper
  on an inner layer.

The rule of thumb: **geometry can be unusual and legal; a net that reaches
another net cannot.** When a finding sits between those two, it is a question
for the fabricator, not for the drawing.
