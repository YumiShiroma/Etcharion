# О программе — three window mockups

Static page for the About window, drawn in the window's own chrome so the owner
can pick a direction before any Rust changes. Nothing on the page is wired: both
links are `href="#"`, the copy buttons write nothing, and the page says so
outside the frames.

Open it from a checkout of the private `etcharion-internal` repository, where the
page lives: window mockups are not part of the public tree.

## Variants

| Variant | Default | Minimum | Maximum | One line |
|---|---:|---:|---:|---|
| v1 — centred stack | 520 × 560 | 400 × 560 | 720 × 860 | one centred column, links as full-width rows; simplest, but the least dense |
| v2 — card | 600 × 520 | 420 × 520 | 760 × 860 | version and author in one bordered card, links as two compact buttons; adds a card and a grid that collapses below ~480 pt |
| v3 — compact | 400 × 340 | 360 × 320 | 480 × 420 | corner popup, one version line, inline links; drops the `Закрыть` button and clips the adapter string |

Every variant appears twice: at its default size, then at its minimum width and
height, where the layout reflows (copy under the row in v1, the card and the
buttons stack in v2, descriptions are dropped in v3) and long URLs or the
adapter string clip with an ellipsis. No frame widens to fit its content, and
`overflow:hidden` on the window makes the clipping visible.

The mockups carry the app chrome: title bar with `О программе`, panel `#1b1b20`,
1 px `#2b2b31` border, radius 8, text `#e6e6ea`, quiet `#9a9aa2`. Amber
`#d8a542` is used only for the primary link's glyph (the GitHub row) and for
link/focus states; there are no gradients and no shadows.

## Wordmark

The frames use `design/logo/etcharion-wordmark.svg` at its natural 1600 × 400
aspect, centred at 80 % of the content width (60 % in v3), directly on the panel
fill — no plate, no frame. The file is drawn for the app's dark surface; the
colour inks still carry on `#1b1b20` without a `#101014` patch behind them.

One open brand point: the logo README sets a 240 px floor for the wordmark. v1
and v2 clear it (v1: 374 px, v2: 442 px), but v3 at the requested 60 % draws
221 px at its 400 px default and 197 px at its 360 px minimum. Either accept the
smaller size in the corner popup, or raise v3 to 70 % (258 px, 230 px at the
minimum — still short there); the mockup keeps 60 % as specified.

The page footer shows the mono mark (`etcharion-mark-mono.svg`) once at 24 px on
`#eceae3` as the icon-size reference. No window uses the mark separately.

## Placeholder links

Both rows are placeholders and the page says so, not the window:

- `Проект на GitHub` → `https://github.com/yumi_shiroma/etcharion`
- `Поддержать автора` → `https://github.com/sponsors/yumi_shiroma`

Each row carries a short description, a monospaced URL and a copy affordance;
hover and `:focus-visible` states are live.

## i18n keys for the implementing commit

Existing keys, already in `en` and `ru`:

| Key | ru | Used for |
|---|---|---|
| `about-title` | `О программе` | window title, title bar |
| `about-verify` | `Закрашенных пикселей:` | the lit-pixel check (needs the count as an argument) |

New keys the commit must add to both locales in the same commit:

| Key | ru text in the mockup | Used for |
|---|---|---|
| `about-version` | `Etcharion { $version }` | `Etcharion 0.0.1`, `$version` from `env!("CARGO_PKG_VERSION")` |
| `about-build` | `{ $commit } · { $date } · { $profile }` | `8ea1c3f · 2026-11-23 · debug`; commit and date are build-script/environment values, the profile word is `debug`/`release` |
| `about-author` | `yumi_shiroma` | author name (shown with `@yumi_shiroma`) |
| `about-role` | `автор и сопровождающий` | role line under the name |
| `about-github` | `Проект на GitHub` | first link title |
| `about-github-note` | `Исходный код, выпуски и обсуждения` | first link description |
| `about-support` | `Поддержать автора` | second link title |
| `about-support-note` | `Разово или ежемесячно, без обязательств` | second link description |
| `about-copy` | `Копировать` | copy affordance label |
| `about-copied` | `Скопировано` | copy pressed state (either variant needs it) |
| `about-adapter` | `Адаптер Vulkan` | label before the adapter string; the current window prints the string unlabelled |
| `about-close` | `Закрыть` | footer button in v1/v2 (v3 closes from the title bar) |

Notes for the commit:

- The existing pair uses the `about-` prefix even though `AGENTS.md` lists
  `window-`/`action-`/…; keep `about-` so the window keeps one namespace, and let
  `cargo xtask i18n-check` enforce the `en`/`ru` parity.
- `about.rs` today prints `format!("Etcharion {}", …)` and `"{} {}x{}"` with
  literals; those become keyed calls, so the literal scan in `i18n-check` needs
  to pass.
- The adapter line is the string the program already has
  (`name [backend, driver]`, e.g. `AMD Radeon RX 6800 (RADV NAVI21) [Vulkan,
  24.2.7]`); the mockup adds only the quiet label.
- `about-copy` may reuse the general `action-copy` instead of adding a key; if it
  does, drop it from this list and keep `about-copied`.
