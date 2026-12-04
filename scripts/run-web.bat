@echo off
setlocal EnableExtensions

set "DIR=%~dp0"
if "%DIR:~-1%"=="\" set "DIR_NOSLASH=%DIR:~0,-1%"
for %%I in ("%DIR%..") do set "ROOT=%%~fI"
set "APP_ROOT=%ROOT%"
if exist "%DIR%pcgen-web.exe" set "APP_ROOT=%DIR_NOSLASH%"
if exist "%DIR%release.json" set "APP_ROOT=%DIR_NOSLASH%"

set "BIN="
set "DATA="
set "CHARACTERS="

rem ---- locate pcgen-web.exe ----
if not "%PCGEN_WEB_BIN%"=="" (
    set "BIN=%PCGEN_WEB_BIN%"
) else (
    if exist "%DIR%pcgen-web.exe" (
        set "BIN=%DIR%pcgen-web.exe"
    ) else if exist "%ROOT%\dist\bin\pcgen-web.exe" (
        set "BIN=%ROOT%\dist\bin\pcgen-web.exe"
    ) else if exist "%ROOT%\target\release\pcgen-web.exe" (
        set "BIN=%ROOT%\target\release\pcgen-web.exe"
    )
)

if not defined BIN (
    echo [ERROR] pcgen-web.exe not found.
    echo.
    if exist "%DIR%pcgen-web" (
        echo The release package contains "%DIR%pcgen-web".
        echo This looks like a Linux build; it cannot run directly on Windows.
    )
    echo Please use a Windows release build, or build locally with:
    echo   cargo build --release -p pcgen-web
    echo.
    pause
    exit /b 1
)

if not exist "%BIN%" (
    echo [ERROR] pcgen-web binary not found: %BIN%
    echo.
    pause
    exit /b 1
)

rem ---- locate self-contained RAW TOML rules (or legacy data pack) ----
if not "%PCGEN_DATA_ROOT%"=="" (
    set "DATA=%PCGEN_DATA_ROOT%"
) else (
    if exist "%DIR%data\profiles\wotc_official.toml" (
        set "DATA=%DIR_NOSLASH%"
    ) else if exist "%APP_ROOT%\data\profiles\wotc_official.toml" (
        set "DATA=%APP_ROOT%"
    ) else if exist "%DIR%data\packs\custom\curated\bahamut-all-35e3e" (
        set "DATA=%DIR%data\packs\custom\curated\bahamut-all-35e3e"
    ) else if exist "%ROOT%\data\packs\custom\curated\bahamut-all-35e3e" (
        set "DATA=%ROOT%\data\packs\custom\curated\bahamut-all-35e3e"
    ) else if exist "%DIR%data\packs\rsrd35" (
        set "DATA=%DIR%data\packs\rsrd35"
    ) else if exist "%ROOT%\data\packs\rsrd35" (
        set "DATA=%ROOT%\data\packs\rsrd35"
    ) else if exist "%ROOT%\..\raw\pcgen-master" (
        set "DATA=%ROOT%\..\raw\pcgen-master"
    ) else (
        set "DATA=%APP_ROOT%"
    )
)

if not exist "%DATA%" (
    echo [ERROR] rule data not found: %DATA%
    echo.
    echo Ensure data\profiles\wotc_official.toml exists or set PCGEN_DATA_ROOT.
    echo.
    pause
    exit /b 1
)

rem ---- locate/create characters dir ----
if not "%PCGEN_CHARACTERS_ROOT%"=="" (
    set "CHARACTERS=%PCGEN_CHARACTERS_ROOT%"
) else (
    set "CHARACTERS=%APP_ROOT%\characters"
)
if not exist "%CHARACTERS%" mkdir "%CHARACTERS%"

echo data root:   %DATA%
echo cohort root: %APP_ROOT%
echo characters:  %CHARACTERS%
echo starting:    %BIN%
echo.
echo Opening browser at http://127.0.0.1:8787 after 2 seconds...
start "" /b cmd /c "timeout /t 2 /nobreak >nul & start http://127.0.0.1:8787"

echo Starting PCGen-Rust Web server. Keep this window open; close it to stop.
"%BIN%" --data-root "%DATA%" --cohort-root "%APP_ROOT%" --characters-root "%CHARACTERS%" %*

echo.
echo Server stopped.
pause
