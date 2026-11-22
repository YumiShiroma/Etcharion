# Bundled fonts and icons

## Icons

`icons/*.svg` is the whole icon pack: every picture the interface draws, on a
24 × 24 canvas with a white stroke, so a widget can tint it with the theme and one
file serves both palettes. The files are compiled into the binary and named after
what an icon means (`fit`, not `dfm/fit`), and `crates/ui/src/icons.rs` declares
them one per line - the enum, the order, the file name and the bytes all come
from that line, so a new icon cannot be half-added.

A user replaces an icon by dropping an SVG of the same name into
`~/.config/etcharion/icons/` (or `$XDG_CONFIG_HOME/etcharion/icons/`); the pack
is read when the window opens and on Reload in Preferences → Icons, which also
lists every icon with its source, writes a copy out for editing and takes a
replacement away again. A file that is empty, larger than 256 KiB or not an SVG
is reported beside its name instead of being drawn.

# Bundled fonts

`SymbolsNerdFont-Regular.ttf` is a subset of Nerd Fonts `Symbols Nerd Font`
3.5.1, <https://github.com/ryanoasis/nerd-fonts>, licence MIT (see
`SymbolsNerdFont-LICENSE.txt`). It carries the icon range `U+F000–F2FF` only,
about 170 KB instead of the 2.5 MB full face.

The interface must not load a font from the system: every glyph the program
draws ships here, so a project looks the same on a machine with no matching
fonts installed. To add an icon outside the range, re-subset the upstream face
with `pyftsubset` and update this note:

```
pyftsubset SymbolsNerdFont-Regular.ttf \
  --unicodes="U+F000-F2FF" --layout-features='' --no-hinting --desubroutinize \
  --output-file=crates/ui/assets/SymbolsNerdFont-Regular.ttf
```

`SymbolsPlane-Regular.ttf` is a 30 KB subset of Noto Sans Mono, licence SIL Open
Font License 1.1 (see `SymbolsPlane-LICENSE.txt`). It is not an icon face: it
covers arrows `U+2190–21FF`, operators `U+2200–22FF`, technical marks
`U+2300–23FF`, geometric shapes `U+25A0–25FF`, symbols `U+2600–27BF` and the
miscellaneous operators `U+2980–29FF`, which the text faces do not carry. It is
installed after the icon face at the lowest priority, so a normal letter still
comes from Ubuntu Light or Hack and only a missing glyph falls through to it.
Re-subset it the same way:

```
pyftsubset SymbolsPlane-Regular.ttf \
  --unicodes="U+2190-21FF,U+2200-22FF,U+2300-23FF,U+25A0-25FF,U+2600-27BF,U+2980-29FF" \
  --layout-features='' --no-hinting --desubroutinize \
  --output-file=crates/ui/assets/SymbolsPlane-Regular.ttf
```
