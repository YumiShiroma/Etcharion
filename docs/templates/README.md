# Fabricator templates

Five published capability tables, transcribed as JSON so a user can import one
and create a profile from it. None is a profile: a fresh install checks nothing
until a profile exists. The five files are compiled into the build as examples,
and `Examples…` in the DFM profile window copies them into
`~/.config/etcharion/dfm-templates/` on request without overwriting an existing
file.

| File | Fabricator | Board type | Levels | Source | Retrieved |
| --- | --- | --- | --- | --- | --- |
| [rezonit-rigid.json](rezonit-rigid.json) | Резонит | rigid | 3 tiers | <https://www.rezonit.ru/directory/tekhnologicheskie-osobennosti-proizvodstva/?active_tab=capabilities&type[]=urgent> | 2026-12-10 |
| [rezonit-flex.json](rezonit-flex.json) | Резонит | flex | 3 tiers, advanced mostly blank | <https://www.rezonit.ru/pcb/gibkie/> | 2026-11-29 |
| [jlcpcb-rigid.json](jlcpcb-rigid.json) | JLCPCB | rigid | 1 | <https://jlcpcb.com/capabilities/pcb-capabilities> | 2026-11-29 |
| [jlcpcb-flex.json](jlcpcb-flex.json) | JLCPCB | flex | 1 | <https://jlcpcb.com/capabilities/flex-pcb-capabilities> | 2026-11-29 |
| [jlcpcb-hdi.json](jlcpcb-hdi.json) | JLCPCB | HDI | 1 | <https://jlcpcb.com/help/article/hdi-pcb-capabilities-faq> | 2026-11-29 |

In the DFM profile window `Choose…` picks a JSON file and `Import…` validates
and copies it into the template store; `Examples…` installs the bundled copies.
A file can also be passed to `Template::read` or to `--profile <file>` on the
CLI. The format is described in
[../dfm.md#template-format](../dfm.md#template-format); how to ask a fabricator
for the numbers is in [../fabricator-template.md](../fabricator-template.md).

## What the levels mean

Each file defines its own levels in `level_note`, and the window shows only the
levels that carry at least one value:

- **Резонит, rigid** sells three service levels: `basic` is general electronics,
  `advanced` is industrial and professional work, `extreme` is high reliability
  in harsh conditions. Values also vary by copper foil (18/35/70/105 µm).
- **Резонит, flex** keeps the same three tiers. The published table prints a
  dash for most of `advanced` and gives only the via diameter there, so an
  advanced profile is almost empty by design.
- **JLCPCB** publishes one service per board type, so its files have one column
  and `basic` is the only level. Copper foil is the finished outer-layer copper:
  1 oz = 35 µm, 2 oz = 70 µm; flex also has 12 and 18 µm.

Creating a profile picks one level and one foil. A parameter the table does not
publish at that combination stays unset, and the profile window shows it as not
checked rather than borrowing a value from another column.

## What each file cannot express

- **JLCPCB rigid**: trace width and drill minimum also depend on layer count
  (0.09 mm on 4+ layers, 0.10 mm on 1–2; 1-layer drill 0.30 mm). The file keeps
  the 1–2 layer value and says so in `notes`. The 2.5, 3.5 and 4.5 oz columns
  (87.5/122.5/157.5 µm) are absent because `foil_um` is whole micrometres, and
  the rigid table publishes no aspect ratio.
- **JLCPCB flex**: rigid-flex is not supported by this fabricator. Bend radius,
  stiffener stack-up and the static/dynamic split have no profile field; they
  are recorded in `notes`. No maximum via diameter or aspect ratio is published.
- **JLCPCB HDI**: the 2.7 mil (0.0686 mm) option and the 0.075–0.15 mm laser-via
  range are absent because a level has one column. Mask web, NPTH and a
  maximum drill are not in the HDI table.
- **Резонит flex**: bend radius and the static/dynamic distinction are not
  published on the page; paint marking and electrical test are not offered.
- **Резонит rigid**: stencil, board size and a laser microvia range are not in
  the published capability table.

## Known limits of the format

Board type is a property of the design, and a service level is a property of
the order. The optional `board_type` field states the former without overloading
the level axis; a table that varies by copper weight uses the foil axis and a
table that varies by layer count or tier records the caveat in `notes`.
