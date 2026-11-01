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
