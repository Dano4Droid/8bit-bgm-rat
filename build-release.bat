@echo off
cargo build --release
if errorlevel 1 (
    echo Build failed.
    exit /b 1
)
if not exist "C:\development\github\games\8bit-bgm-rat-exe" mkdir "C:\development\github\games\8bit-bgm-rat-exe"
copy /Y "target\release\bgmrat.exe" "C:\development\github\games\8bit-bgm-rat-exe\"
if errorlevel 1 (
    echo Copy failed.
    exit /b 1
)
echo Copied bgmrat.exe to C:\development\github\games\8bit-bgm-rat-exe
