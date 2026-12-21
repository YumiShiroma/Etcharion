# Windows

Etcharion development builds are developed and tested on Linux. This page
describes the Windows 10/11 x64 build: how it is cross-compiled, what it expects
from the GPU, where it stores state, and what the word "tested" means for it.

The package contains `Etcharion.exe`, built from the same source as the Linux
binary, `README.txt`, `LICENSE` and `THIRD-PARTY.md`, delivered as a single
installer:

| File | What it is |
| --- | --- |
| `Etcharion-<version>-x64-setup.exe` | NSIS installer for the current user |

No portable zip is built.

## Building the target

The build host is Linux with `clang`, `lld`, `llvm-rc`, `llvm-cvtres` and
`7z`. MSVC itself is not needed: `cargo-xwin` downloads the Windows SDK and CRT
headers and links with `rust-lld`.

```bash
cargo install --locked cargo-xwin
rustup target add x86_64-pc-windows-msvc
packaging/windows/build.sh
```

`build.sh` renders `packaging/windows/etcharion.rc` with the workspace version
and compiles it with `llvm-rc`, converts it to a COFF object with
`llvm-cvtres`, and passes that object to the linker with
`-C link-arg=...`. The resource block gives the executable its icon from
`design/logo/icons/etcharion.ico` and its version strings. It then stages the
payload in `dist/windows/staging` and compiles
`packaging/windows/etcharion.nsi` with `makensis`. Only the setup is packaged;
the script removes any portable files left by an older build.

The Windows target links the C runtime statically
(`-C target-feature=+crt-static`, set in `.cargo/config.toml` and repeated by
`build.sh`, because `RUSTFLAGS` overrides the config): a clean Windows install
has no `vcruntime140.dll` or UCRT forwarders, and importing them makes the
loader kill the process before `main`, with no window and no log. `build.sh`
reads the finished exe's import table and refuses to package one that still
imports `VCRUNTIME`, `MSVCP` or `api-ms-win-crt`.

`build.sh` uses the system `makensis` when it is on `PATH`, otherwise the
compiler named in `MAKENSIS` (which may be a portable `makensis.exe` under
`wine`), and only falls back to a self-extracting 7-Zip archive when neither
runs. `MAKENSIS=/path/to/makensis` overrides the search. The NSIS script uses
only relative Windows paths and `File
/oname=...` entries from the staging directory, so the same file compiles on
Windows later.

To rebuild only the packaging around an already built executable:

```bash
packaging/windows/build.sh --no-build
```

Artifacts are written to `dist/windows/`, which is ignored by git: a build
output is never committed. The manual `packages` workflow builds the installer
on a free Ubuntu runner, but nothing is signed or published automatically: the
owner still attaches the setup to the release by hand, so a tag alone produces
nothing.

## Package payload

The installer payload holds `Etcharion.exe`, `README.txt`, `LICENSE` and
`THIRD-PARTY.md`; NSIS also adds its own `uninstall.exe`, and the 7-Zip SFX
fallback adds `install.cmd` and `uninstall.cmd`, which the executable never
loads. There is no icon, config seed or DLL beside the exe: the icons and fonts
are compiled in, and settings are created under `%APPDATA%` on first use.

A downloaded setup is marked as coming from the internet, and Windows may block
it with no message at all. Unblock it in Properties or run `powershell
Unblock-File .\Etcharion-*-x64-setup.exe` once. If the process still exits before
writing the startup log, the loader failed before `main`; the static CRT removes
the usual cause.

## GPU backends

The renderer is wgpu. On Windows the window (`crates/ui/src/lib.rs`) and the
probe (`crates/render/src/{adapter,probe}.rs`) ask for **Vulkan first and DX12
second** (`Backends::VULKAN | Backends::DX12`); an adapter's backend ranks
before its device type, so a Vulkan adapter is chosen even when a DX12 one is
discrete. Vulkan is preferred because DX12 wants `dxcompiler.dll`, which a
clean Windows does not carry; shipping that DLL was rejected as a licence and
payload burden. On Linux and the BSDs only Vulkan is requested; on macOS only
Metal is requested (see [macos.md](macos.md)). `etcharion gpu-probe --list`
prints every adapter it sees, with its backend:

```text
#0 Intel(R) HD Graphics 520 [Vulkan, integrated, driver ...]
#1 NVIDIA GeForce 940M [Vulkan, discrete, driver ...]
```

`--gpu discrete|integrated|software|index:N` picks one by device type or by its
position in that list. If neither backend reports an adapter, the window stops
at adapter selection and the message names both backends, the missing graphics
driver or Vulkan runtime, and the preference that was asked for; it does not
fall back to a software rasteriser. NVIDIA, AMD and Intel graphics drivers
normally install a Vulkan runtime; the Microsoft Basic Display Adapter and a
remote desktop session do not. The headless commands (`info`, `export`, `diff`,
`dfm`, ...) need no GPU at all.

## Where state lives

| What | Where |
| --- | --- |
| Settings | `%APPDATA%\etcharion\` |
| Layout and preferences | `%APPDATA%\etcharion\layout.json` |
| Icon pack | `%APPDATA%\etcharion\icons.zip` |
| DFM profiles and waivers | `%APPDATA%\etcharion\dfm-profiles.json`, `dfm-waivers.json` |
| Stencil recipes, frames, workspaces | `%APPDATA%\etcharion\stencil-recipes.json`, `stencil-frames.json`, `workspaces.json` |
| New project default | `%USERPROFILE%\Documents\Etcharion\Projects\<name>\<name>.etchio` |
| Program (installed) | `%LOCALAPPDATA%\Programs\Etcharion\` |

Settings and projects are per-user files, not registry state. The installer
registers the `.etchio` association for the current user under
`HKCU\Software\Classes` (ProgID `Etcharion.Project`, open command
`"$INSTDIR\Etcharion.exe" "%1"`), so double-clicking a project starts the
program and opens the archive; the executable treats a bare path argument like
`view <path>`. The uninstaller removes the association together with the
program, the Start Menu and desktop shortcuts and the uninstall entry, and
deliberately leaves `%APPDATA%\etcharion\` in place.

`--no-recent` on a bare launch or on `view` records no opened or saved path in
the recent lists for that session; the entries already in `layout.json` stay.
`ETCHARION_PRIVATE_ROOTS` lists folders whose contents must not appear: a path
equal to or under one is dropped from the recent lists, the browser history, the
startup log and every layout write, and a stale entry disappears on load. The
list is semicolon-separated on Windows and colon-separated on Unix, with both
separators accepted on Unix; comparison is by path component, so a sibling with
a common prefix still shows. It keeps customer work out of the interface, not
out of reach: file system permissions are the security boundary.

## What "tested" means here

The Windows package is **cross-compiled on Linux and smoke-tested under wine
11.22**, not on real Windows hardware. The checks that were run are:

- `Etcharion.exe --help` and `Etcharion.exe version` under wine;
- `Etcharion.exe info <fixture>` on `tests/legacy/simple/input/simple.ger`;
- `Etcharion.exe gpu-probe --list`;
- `Etcharion.exe view <fixture> --frames 3`, which enumerates the host Vulkan
  adapters through wine, draws the board and exits;
- the NSIS installer, run silently under wine, including its uninstaller.

A release binary is a GUI program (`windows_subsystem = "windows"`), so it has
no console of its own: a command typed in a terminal shows nothing unless its
output is redirected. Wine captures the streams, which is how the checks above
were read. To see the same output on Windows, redirect it to a file:

```bat
Etcharion.exe version > version.txt
Etcharion.exe gpu-probe --list >> version.txt
```

A pass under wine proves the PE loads, the CLI works and the renderer reaches a
real Vulkan device. It does **not** prove Windows font rendering, native file
dialogs, DPI handling, printing, or behaviour on a machine without Vulkan. Those
need a run on the owner's Windows 10/11 x64 machine.

## Suspend, resume and device removal

The same monitor described in [render.md](render.md#suspend-resume-and-device-loss)
runs on Windows. A sleep or a driver reset can make DX12 report
`DXGI_ERROR_DEVICE_REMOVED`, and Vulkan a lost device; wgpu delivers either as
a device-lost callback, which eframe 0.36.2 does not read. The startup log gets
the same lines (`gpu [adapter] device lost:`, `surface:`, `resume:`,
`recover:`, `recovery file:`, `relaunch:`), in
`%LOCALAPPDATA%\etcharion\startup.log`.

A monitor power-off, a Remote Desktop disconnect or a GPU driver update can
lose the surface or the device in exactly the same way. The recovery state
machine, the `View → Rebuild GPU resources` action and `Ctrl+Shift+G` are the
same on both platforms; a lost device still needs a program restart, because
eframe 0.36.2 has no API to replace the device in a running painter.

## File dialogs and drives

The open, import and save dialogs use the built-in browser, not a native
picker. At a volume root the up button has no useful parent to show, so it opens
the places list: `Home`, `/` and every mounted volume. On Windows `A:` through
`Z:` are probed with `is_dir` (no new dependency) and each root that answered
becomes a row; on Unix the same rows come from `/proc/mounts` (falling back to
`/etc/mtab`), with removable media under `/run/media/<user>` and `/media` named
by their last path component. Both platforms feed one `Volume` list and one
drawing path, described in [the browser's places
list](shell.md#files). `Home` still goes to `%USERPROFILE%`, and clicking a
drive or volume shows its folder.

## When it does not start: read the startup log first

A Windows GUI launch has no console, so a crash or a refused GPU leaves nothing
on screen. Every launch therefore truncates and writes
`%LOCALAPPDATA%\etcharion\startup.log` (on Unix,
`$XDG_STATE_HOME/etcharion/startup.log`, or
`~/.local/state/etcharion/startup.log`) before the window is created. It records
the version, the executable path, the working directory, the requested locale,
the config file and theme, every adapter wgpu saw with its backend and driver,
the adapter actually used, font installation, window creation and, on an early
return or a panic, the full message with its source chain. The panic hook writes
and flushes before the default hook; the release profile uses `panic = "unwind"`,
so the hook also runs on a worker or UI panic without losing the log line.

If the file itself is missing, the process died before `main`: most often the
Windows loader could not find a DLL. The packaged exe links the CRT statically
for exactly that reason; check the import table before suspecting anything
inside the program.

## Printing

`Print` writes a PDF through the built-in writer on every platform. Sending the
plot straight to a system printer uses CUPS's `lp` on Unix and is reported as
unavailable on Windows: save the PDF and print it from a viewer.

## Rebuilding and reporting

```bash
packaging/windows/build.sh            # exe and setup.exe in dist/windows/
packaging/windows/build.sh --no-build # re-package the existing exe
```

To report a Windows bug, redirect the output to a file and include it:
`Etcharion.exe version > version.txt` and
`Etcharion.exe gpu-probe --list >> version.txt`. Send both files, the startup
log, the failing board or Gerber, and the steps.
The Windows-specific code lives in `packaging/windows/` and the cfg guards in
`crates/ui/src/layout/mod.rs` (settings folder) and `crates/app/src/print.rs`
(CUPS).
