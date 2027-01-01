@echo off
setlocal
cd /d "%~dp0"

echo === Searchify v1.3 Release Builder ===
where cargo >nul 2>&1
if errorlevel 1 (
  echo [ERROR] Rust / cargo not found in PATH. Install from https://rustup.rs/
  pause
  exit /b 1
)

if not exist "Cargo.toml" (
  echo [ERROR] Cargo.toml not found in "%CD%".
  pause
  exit /b 1
)

if not exist "main.rs" (
  if exist "src\main.rs" (
    echo [INFO] Copying src\main.rs to main.rs for Cargo.toml binary target...
    copy /Y "src\main.rs" "main.rs" >nul
  ) else (
    echo [ERROR] main.rs not found in "%CD%".
    pause
    exit /b 1
  )
)

echo [1/3] Running cargo build --release...
cargo build --release
if errorlevel 1 (
  echo [ERROR] Release build failed.
  pause
  exit /b 1
)

echo [2/3] Generating SHA-256 checksum...
powershell -NoProfile -Command "$h = (Get-FileHash 'target\release\searchify.exe' -Algorithm SHA256).Hash.ToLowerInvariant(); \"$h  searchify.exe\" | Set-Content -Path 'target\release\searchify.exe.sha256' -Encoding Ascii -NoNewline; Write-Host ('SHA-256: ' + $h)"
if errorlevel 1 (
  echo [ERROR] Could not generate SHA-256 checksum.
  pause
  exit /b 1
)

echo [3/3] Running headless --diag smoke test...
"target\release\searchify.exe" --diag --diag-out "target\release\searchify_diag.txt"
if errorlevel 1 (
  echo [WARN] --diag returned a non-zero exit code.
) else (
  echo [OK] Diagnostics saved to target\release\searchify_diag.txt
)

echo.
echo Done! Build outputs:
echo   target\release\searchify.exe
echo   target\release\searchify.exe.sha256
echo   target\release\searchify_diag.txt
echo.
if "%~1"=="" pause
exit /b 0
