# macOS

Etcharion builds as an Apple Silicon (`aarch64-apple-darwin`) application bundle
for macOS 12 and newer, and the same script builds an Intel bundle by setting
`TARGET=x86_64-apple-darwin`. The renderer uses wgpu's **Metal** backend on
macOS; there is no Vulkan runtime to install, and the free `packages` workflow builds
the arm64 bundle on a free `macos-15-intel` GitHub runner by cross-building for `aarch64-apple-darwin`.

## Build

The build must run on macOS with Xcode command-line tools (`clang`, `sips`,
`iconutil`, `codesign`, `ditto`, `hdiutil`):

```bash
rustup target add aarch64-apple-darwin
packaging/macos/build.sh
```

Outputs in `dist/macos/`:

```text
Etcharion-<version>-macos-arm64.zip
Etcharion-<version>-macos-arm64.dmg
Etcharion.app/                       staging bundle
```

`packaging/macos/build.sh --no-build` re-packages an already built
`target/aarch64-apple-darwin/release/etcharion-app`. The bundle contains
`Contents/MacOS/Etcharion`, `Contents/Resources/AppIcon.icns`, `LICENSE`,
`THIRD-PARTY.md` and a short `README.txt`.

The bundle is ad-hoc signed (`codesign --force --deep --sign -`), not notarized:
a downloaded copy may be quarantined by Gatekeeper until the user opens it from
Finder with **Open**, or clears the attribute:

```bash
xattr -dr com.apple.quarantine /Applications/Etcharion.app
```

`Info.plist` exports the `io.github.yumi_shiroma.Etcharion.etchio` document type
(`*.etchio`, conforming to `public.zip-archive` and `public.data`), so Finder
opens a double-clicked project with Etcharion; the path arrives as the
executable's first argument and the interface opens it like `view <path>`.

## Where state lives

The shared Unix layout code uses the user's home directory when no XDG variable
is set:

| What | Where |
| --- | --- |
| Settings and layout | `~/.config/etcharion/` |
| Startup log | `~/.local/state/etcharion/startup.log` |
| Projects | `~/Documents/Etcharion/Projects/` |

Projects, settings and the log are per-user files; the app never writes into the
bundle or over an input Gerber.

## GPU and first launch

`crates/render/src/adapter.rs` requests `wgpu::Backends::METAL` on macOS. If no
Metal adapter is available (for example a virtual machine without Metal
passthrough), the window reports that Metal found no adapter instead of falling
back to software; the headless CLI commands (`info`, `parts`, `dfm`, `export`,
`version`, ...) still work without a GPU.

The startup log is the first place to look when a window does not open; it is
written at `~/.local/state/etcharion/startup.log` and lists the requested
backend, every adapter and each launch step.

## What "tested" means here

The macOS build is compiled and packaged by the `macos` checkout job and the
manual `packages` workflow on GitHub's free `macos-15-intel` runner. The local Linux
host cannot sign or run Mach-O binaries, so a CPU smoke test on Apple Silicon
(`Etcharion version`, `Etcharion info <fixture>`, `Etcharion view <fixture>
--frames 3`) belongs on the owner's Mac before distributing a release.
