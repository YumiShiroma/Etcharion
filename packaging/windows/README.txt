Etcharion @VERSION@ - Windows 10/11 x64
========================================

This is the 0.0.1 cross-built Windows package of Etcharion, the CAM/DFM
workstation. It is an early build: expect missing features and rough edges.

Where things live
-----------------
Program:   %LOCALAPPDATA%\Programs\Etcharion\Etcharion.exe
Settings:  %APPDATA%\etcharion\
           layout.json, icons.zip, dfm-profiles.json, dfm-waivers.json,
           stencil-recipes.json, workspaces.json
Projects:  wherever you save an .etchio file; the first save defaults to
           %USERPROFILE%\Documents\Etcharion\Projects\
Uninstall: Settings > Apps > Installed apps > Etcharion
           (or %LOCALAPPDATA%\Programs\Etcharion\uninstall.cmd)

Settings are kept when the program is uninstalled. Delete the
%APPDATA%\etcharion folder by hand if you want a clean slate.

Requirements
------------
- Windows 10 or 11, x64.
- A Vulkan-capable GPU driver. This build asks wgpu for a Vulkan adapter only;
  the window reports "no Vulkan adapter is available" and exits if the driver
  does not provide one. The headless commands (info, export, diff, ...) do not
  need a GPU.
- No Visual C++ redistributable is needed: the binary links the MSVC runtime
  statically.

Reporting a bug
---------------
Run `Etcharion.exe version` and `Etcharion.exe gpu-probe --list` in a terminal,
then send the output, the board or Gerber that failed, and the steps to the
project maintainer (or open an issue in the project repository). Settings and
project files never leave the machine unless you attach them yourself.
