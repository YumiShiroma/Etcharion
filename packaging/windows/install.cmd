@echo off
rem Etcharion per-user installer. The 7-Zip self-extracting setup extracts
rem this file beside the payload and runs it, so %~dp0 is the temporary folder.
setlocal EnableExtensions
set "SRC=%~dp0"
set "DEST=%LOCALAPPDATA%\Programs\Etcharion"
set "LINK=%APPDATA%\Microsoft\Windows\Start Menu\Programs\Etcharion.lnk"
set "DESKTOP=%USERPROFILE%\Desktop\Etcharion.lnk"
set "KEY=HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Etcharion"
set "VERSION=@VERSION@"

rem Stop a running copy: Windows locks its executable and the old install is
rem removed completely before the new one is written.
taskkill /IM Etcharion.exe /F >nul 2>&1
if not errorlevel 1 ping -n 3 127.0.0.1 >nul

rem Remove any previous directory registered by either installer path.
set "OLD="
for /f "tokens=2,*" %%A in ('reg query "HKCU\Software\Etcharion" /v InstallDir 2^>nul ^| findstr /i "InstallDir"') do set "OLD=%%B"
if defined OLD if /i not "%OLD%"=="%DEST%" if exist "%OLD%" rmdir /s /q "%OLD%" >nul 2>&1
set "OLD="
for /f "tokens=2,*" %%A in ('reg query "%KEY%" /v InstallLocation 2^>nul ^| findstr /i "InstallLocation"') do set "OLD=%%B"
if defined OLD if /i not "%OLD%"=="%DEST%" if exist "%OLD%" rmdir /s /q "%OLD%" >nul 2>&1

if exist "%DEST%" rmdir /s /q "%DEST%" >nul 2>&1
if exist "%DEST%" goto failed
del /q "%LINK%" >nul 2>&1
del /q "%DESKTOP%" >nul 2>&1
reg delete "HKCU\Software\Etcharion" /f >nul 2>&1
reg delete "%KEY%" /f >nul 2>&1

if not exist "%DEST%" mkdir "%DEST%" >nul 2>&1
if errorlevel 1 goto failed
copy /Y "%SRC%Etcharion.exe" "%DEST%\Etcharion.exe" >nul
if errorlevel 1 goto failed
copy /Y "%SRC%etcharion-update-check.exe" "%DEST%\etcharion-update-check.exe" >nul
if errorlevel 1 goto failed
copy /Y "%SRC%README.txt" "%DEST%\README.txt" >nul
copy /Y "%SRC%LICENSE" "%DEST%\LICENSE" >nul
copy /Y "%SRC%THIRD-PARTY.md" "%DEST%\THIRD-PARTY.md" >nul
copy /Y "%SRC%uninstall.cmd" "%DEST%\uninstall.cmd" >nul

rem Keep compatible saved settings; an incompatible or damaged layout is
rem overwritten with this build's defaults.
"%DEST%\Etcharion.exe" settings-install >nul 2>&1

rem A .lnk needs WScript.Shell. Windows PowerShell is part of Windows 10/11;
rem a machine that has removed it still gets the program and the uninstall
rem entry, only without the shortcuts.
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('%LINK%'); $s.TargetPath='%DEST%\Etcharion.exe'; $s.WorkingDirectory='%DEST%'; $s.IconLocation='%DEST%\Etcharion.exe,0'; $s.Description='Etcharion CAM/DFM workstation'; $s.Save(); $d=(New-Object -ComObject WScript.Shell).CreateShortcut('%DESKTOP%'); $d.TargetPath='%DEST%\Etcharion.exe'; $d.WorkingDirectory='%DEST%'; $d.IconLocation='%DEST%\Etcharion.exe,0'; $d.Description='Etcharion CAM/DFM workstation'; $d.Save()" >nul 2>&1

reg add "HKCU\Software\Etcharion" /v InstallDir /t REG_SZ /d "%DEST%" /f >nul
reg add "%KEY%" /v DisplayName /t REG_SZ /d "Etcharion @VERSION@" /f >nul
reg add "%KEY%" /v DisplayVersion /t REG_SZ /d "@VERSION@" /f >nul
reg add "%KEY%" /v Publisher /t REG_SZ /d "Etcharion" /f >nul
reg add "%KEY%" /v InstallLocation /t REG_SZ /d "%DEST%" /f >nul
reg add "%KEY%" /v DisplayIcon /t REG_SZ /d "%DEST%\Etcharion.exe,0" /f >nul
reg add "%KEY%" /v UninstallString /t REG_SZ /d "\"%DEST%\uninstall.cmd\"" /f >nul
reg add "%KEY%" /v NoModify /t REG_DWORD /d 1 /f >nul
reg add "%KEY%" /v NoRepair /t REG_DWORD /d 1 /f >nul

rem Per-user .etchio association so double-clicking a project opens it.
reg add "HKCU\Software\Classes\.etchio" /ve /t REG_SZ /d "Etcharion.Project" /f >nul
reg add "HKCU\Software\Classes\.etchio" /v "Content Type" /t REG_SZ /d "application/x-etcharion-project" /f >nul
reg add "HKCU\Software\Classes\Etcharion.Project" /ve /t REG_SZ /d "Etcharion project" /f >nul
reg add "HKCU\Software\Classes\Etcharion.Project\DefaultIcon" /ve /t REG_SZ /d "%DEST%\Etcharion.exe,0" /f >nul
reg add "HKCU\Software\Classes\Etcharion.Project\shell\open\command" /ve /t REG_SZ /d "\"%DEST%\Etcharion.exe\" \"%%1\"" /f >nul

start "" "%DEST%\Etcharion.exe"
exit /b 0

:failed
echo Etcharion setup could not replace "%DEST%". Close Etcharion and try again.
pause
exit /b 1
