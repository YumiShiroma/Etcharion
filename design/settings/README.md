# Preferences panel — mockups

Static HTML studies for the Preferences window. The five full layouts carry the
same content in every file, the six real topics and their rows (language, theme, UI scale, layer colours, icon
pack; toolbar width/density, HUD, D-code labels; input profile, zoom anchor,
selection frame, shortcuts; ribbon arrangement; recent count, project folder;
V-Sync, panel cache). Only the structure changes, so the comparison is about
layout rather than content. The ribbon section below is separate: four structures
for the per-mode ribbon alone.

## Open

The gallery (`index.html`) is in the private `etcharion-internal` repository, not
in the public tree. The variant pages below stay here and are self-contained: no
build step, no external fonts, no CDN, no network. Search filtering, topic
switching, tabs, segmented controls, toggles, steppers and the range read-out are
plain inline JavaScript.

## Files

| File | Variant | Optimises for |
| --- | --- | --- |
| `v1.html` | Two columns, topic list + page | The familiar Help-style shape: scan a short list, edit one page at a time. |
| `v2.html` | One scrolling page, sticky section headers, jump list | Reading the whole preference set in order without losing the current section. |
| `v3.html` | Topic cards with an inline detail card | Choosing a topic by description first, then editing it in place. |
| `v4.html` | Search-first, grouped results, icon-only rail | Finding one setting by name quickly, with browsing as a fallback. |
| `v5.html` | Top tabs, dense two-column form, changed markers | Comparing many values at once and seeing what differs from the defaults. |

All five keep a 38 px title bar (“Preferences — Etcharion”, close cross), 24 px
row rhythm, monospace numeric values and the app's near-black panel stack.

## Ribbon section

The ribbon is chosen per mode — CAM, DFM, Panel, Stencil — and each mode picks
from the complete list of the program's commands. The four pages carry the same
content: mode tabs, a searchable catalogue of 34 commands, the active mode's
ordered ribbon with add/remove and up/down, a live “N of 34 shown” counter,
per-mode counts (CAM 30, DFM 12, Panel 8, Stencil 9) and amber markers on rows
that differ from the default. Only the structure changes.

| File | Variant | Optimises for |
| --- | --- | --- |
| `ribbon-v1.html` | Two panes: catalogue left, active ribbon right | One mode at a time, with the whole command list in view. |
| `ribbon-v2.html` | Mode columns over a draggable palette | Seeing all four modes side by side and moving entries between them. |
| `ribbon-v3.html` | Table: one command per row, one checkbox column per mode | Comparing which command each mode carries, at a glance. |
| `ribbon-v4.html` | Canvas strip: icon ribbon above a chip palette | Judging the real strip while dragging commands into it. |

## Palette

Colours, radii and fonts are CSS custom properties in each page's `:root`.
Change them once per file to retune the mockup:

```css
--bg:#101014; --bg-2:#16161a; --panel:#1b1b20; --panel-2:#202026;
--line:#2b2b31; --text:#cfcfd4; --muted:#8a8a91;
--accent:#d8a542; --accent-hi:#e8b95c; --danger:#e07a7a;
```

These are sampled from the running window: a near-black background, 1 px
`#2b2b31` borders, body text at `#cfcfd4`, muted at `#8a8a91` and an amber accent
for selection and active controls. Fonts are 11–12 px; numbers and shortcuts are
monospaced. Only system font stacks are used (`ui-sans-serif`, `ui-monospace`).
The little topic glyphs are inline SVG drawn in the page; there are no image
files.

## Notes

- Search fields filter the rows in view and hide empty groups or sections;
  `v4` also accepts `/` to focus and `Esc` to clear.
- Row content is illustrative but matches the labels and value ranges in
  `crates/i18n/locales/en/etcharion.ftl` and `crates/ui/src/preferences/`.
- Nothing here is wired to the application; the files are for choosing a
  direction before Rust work starts.
