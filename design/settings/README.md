# Preferences panel — five mockups

Static HTML studies for the Preferences window. Same content in every file: the
six real topics and their rows (language, theme, UI scale, layer colours, icon
pack; toolbar width/density, HUD, D-code labels; input profile, zoom anchor,
selection frame, shortcuts; ribbon arrangement; recent count, project folder;
V-Sync, panel cache). Only the structure changes, so the comparison is about
layout rather than content.

## Open

```sh
cd design/settings
xdg-open index.html
```

`index.html` links all five. Every page is self-contained: no build step, no
external fonts, no CDN, no network. Search filtering, topic switching, tabs,
segmented controls, toggles, steppers and the range read-out are plain inline
JavaScript.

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

## Palette

Colours, radii and fonts are CSS custom properties in each page's `:root`.
Change them once per file to retune the mockup:

```css
--bg:#16161d; --panel:#1b1b24; --panel-2:#20202b;
--line:#2b2b3a; --text:#e8e8f2; --accent:#7b6cf6;
```

Only system font stacks are used (`ui-sans-serif`, `ui-monospace`). The little
topic glyphs are inline SVG drawn in the page; there are no image files.

## Notes

- Search fields filter the rows in view and hide empty groups or sections;
  `v4` also accepts `/` to focus and `Esc` to clear.
- Row content is illustrative but matches the labels and value ranges in
  `crates/i18n/locales/en/etcharion.ftl` and `crates/ui/src/preferences/`.
- Nothing here is wired to the application; the files are for choosing a
  direction before Rust work starts.
