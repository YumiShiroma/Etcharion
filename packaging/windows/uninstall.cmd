@echo off
rem Etcharion uninstaller, registered in the per-user Uninstall key.
setlocal EnableExtensions
if not "%~1"=="" goto cleanup

set "DEST=%~dp0"
if "%DEST:~-1%"=="\" set "DEST=%DEST:~0,-1%"
set "LINK=%APPDATA%\Microsoft\Windows\Start Menu\Programs\Etcharion.lnk"
set "DESKTOP=%USERPROFILE%\Desktop\Etcharion.lnk"
set "KEY=HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Etcharion"

del /q "%LINK%" >nul 2>&1
del /q "%DESKTOP%" >nul 2>&1
reg delete "HKCU\Software\Classes\.etchio" /f >nul 2>&1
reg delete "HKCU\Software\Classes\Etcharion.Project" /f >nul 2>&1
reg delete "%KEY%" /f >nul 2>&1
reg delete "HKCU\Software\Etcharion" /f >nul 2>&1

rem A running batch file cannot reliably delete the folder that holds it, so a
rem copy in %TEMP% waits for this process to end and then removes the tree.
rem Settings in %APPDATA%\etcharion are deliberately left in place.
set "CLEANUP=%TEMP%\etcharion-uninstall-%RANDOM%.cmd"
copy /y "%~f0" "%CLEANUP%" >nul
start "" /min "%CLEANUP%" "%DEST%"
exit /b 0

:cleanup
set "TARGET=%~1"
ping -n 3 127.0.0.1 >nul
rmdir /s /q "%TARGET%" >nul 2>&1
del /q "%~f0" >nul 2>&1
exit /b 0
