Etcharion @VERSION@ for macOS (Apple Silicon)

Double-click Etcharion.app to launch the interface; double-clicking an
`.etchio` project opens Etcharion on that project. The headless commands are
available from Terminal:

  /Applications/Etcharion.app/Contents/MacOS/Etcharion version
  /Applications/Etcharion.app/Contents/MacOS/Etcharion info board.gbr

The package is ad-hoc signed and not notarized yet. On first launch Gatekeeper
may ask you to confirm; use Finder > Open, or remove the quarantine attribute:

  xattr -dr com.apple.quarantine /Applications/Etcharion.app

Source: commit @COMMIT@, https://github.com/yumi_shiroma/etcharion
License: GPL-3.0-or-later (see LICENSE in the bundle)
