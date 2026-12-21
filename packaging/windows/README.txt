Etcharion @VERSION@ - Windows 10/11 x64
========================================

This is the @VERSION@ cross-built Windows package of Etcharion, the CAM/DFM
workstation. It is an early build: expect missing features and rough edges.

Where things live
-----------------
Program:   %LOCALAPPDATA%\Programs\Etcharion\Etcharion.exe
Licence:   LICENSE and THIRD-PARTY.md beside the program
Settings:  %APPDATA%\etcharion\
           layout.json, icons.zip, dfm-profiles.json, dfm-waivers.json,
           stencil-recipes.json, workspaces.json
Projects:  wherever you save an .etchio file; the first save defaults to
           %USERPROFILE%\Documents\Etcharion\Projects\
Shortcuts: Start Menu and Desktop, created by the installer
File association: .etchio opens Etcharion with the clicked project
Uninstall: Settings > Apps > Installed apps > Etcharion, or
           %LOCALAPPDATA%\Programs\Etcharion\uninstall.exe

Installing a newer version first removes the previous installation completely
(program files, shortcuts and registry entries). User settings in
%APPDATA%\etcharion are then checked against the new build: a compatible
layout.json is kept as it is, while an incompatible or damaged one is
overwritten with the new defaults. The other settings files keep their readable
entries. Settings are kept when the program is uninstalled. Delete the
%APPDATA%\etcharion folder by hand if you want a clean slate.

The installer registers `.etchio` for the current user, so double-clicking a
project archive starts Etcharion and opens that project. The uninstaller removes
that association too.

Licence and source
------------------
Etcharion is free software under the GNU General Public License, version 3 or
later; the full text is in LICENSE. THIRD-PARTY.md lists every bundled font,
icon and logo with its licence and copyright, and reproduces the non-GPL terms.

Corresponding source for this binary: @SOURCE@

Requirements
------------
- Windows 10 or 11, x64.
- A Vulkan-capable GPU driver. This build asks wgpu for Vulkan first and DX12
  second; if neither backend provides a device the window reports "no usable
  GPU adapter" and exits. The headless commands (info, export, diff, ...) do
  not need a GPU.
- No Visual C++ redistributable is needed: the binary links the MSVC runtime
  statically.

If nothing happens
------------------
A downloaded setup carries the Mark of the Web, and Windows can block it
without a message. Right-click the setup, choose Properties, tick Unblock before
running it, or run this once from its folder:

    powershell -NoProfile -Command "Unblock-File .\Etcharion-*-x64-setup.exe"

Then read %LOCALAPPDATA%\etcharion\startup.log: it records the startup step
that failed, including every GPU adapter wgpu saw and the full error. If that
file does not exist, the Windows loader stopped the exe before it could run.

Reporting a bug
---------------
Run `Etcharion.exe version > version.txt` and
`Etcharion.exe gpu-probe --list >> version.txt` in a terminal, then send the
file, the startup log, the board or Gerber that failed, and the steps to the
project maintainer (or open an issue in the project repository). A release
build has no console of its own, so the redirection is what captures the
output.
Settings and project files never leave the machine unless you attach them
yourself.
