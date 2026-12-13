@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
cargo fmt --check || exit /b 1
cargo clippy --all-targets -- -D warnings || exit /b 1
