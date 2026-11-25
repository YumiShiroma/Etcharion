@echo off
rem Etcharion per-user installer. The 7-Zip self-extracting setup extracts
rem this file beside the payload and runs it, so %~dp0 is the temporary folder.
setlocal EnableExtensions
set "SRC=%~dp0"
set "DEST=%LOCALAPPDATA%\Programs\Etcharion"
set "LINK=%APPDATA%\Microsoft\Windows\Start Menu\Programs\Etcharion.lnk"
set "KEY=HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Etcharion"
set "VERSION=@VERSION@"

if not exist "%DEST%" mkdir "%DEST%" >nul 2>&1
if errorlevel 1 goto failed
copy /Y "%SRC%Etcharion.exe" "%DEST%\Etcharion.exe" >nul
if errorlevel 1 goto failed
copy /Y "%SRC%README.txt" "%DEST%\README.txt" >nul
copy /Y "%SRC%LICENSE" "%DEST%\LICENSE" >nul
copy /Y "%SRC%THIRD-PARTY.md" "%DEST%\THIRD-PARTY.md" >nul
copy /Y "%SRC%uninstall.cmd" "%DEST%\uninstall.cmd" >nul

rem A .lnk needs WScript.Shell. Windows PowerShell is part of Windows 10/11;
rem a machine that has removed it still gets the program and the uninstall
rem entry, only without the Start Menu shortcut.
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('%LINK%'); $s.TargetPath='%DEST%\Etcharion.exe'; $s.WorkingDirectory='%DEST%'; $s.IconLocation='%DEST%\Etcharion.exe,0'; $s.Description='Etcharion CAM/DFM workstation'; $s.Save()" >nul 2>&1

reg add "%KEY%" /v DisplayName /t REG_SZ /d "Etcharion @VERSION@" /f >nul
reg add "%KEY%" /v DisplayVersion /t REG_SZ /d "@VERSION@" /f >nul
reg add "%KEY%" /v Publisher /t REG_SZ /d "Etcharion contributors" /f >nul
reg add "%KEY%" /v InstallLocation /t REG_SZ /d "%DEST%" /f >nul
reg add "%KEY%" /v DisplayIcon /t REG_SZ /d "%DEST%\Etcharion.exe,0" /f >nul
reg add "%KEY%" /v UninstallString /t REG_SZ /d "\"%DEST%\uninstall.cmd\"" /f >nul
reg add "%KEY%" /v NoModify /t REG_DWORD /d 1 /f >nul
reg add "%KEY%" /v NoRepair /t REG_DWORD /d 1 /f >nul

start "" "%DEST%\Etcharion.exe"
exit /b 0

:failed
echo Etcharion setup could not write to "%DEST%".
pause
exit /b 1
