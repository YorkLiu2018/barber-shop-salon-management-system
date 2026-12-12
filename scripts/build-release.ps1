$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

Write-Host "Building reset-admin sidecar..."
cargo build --manifest-path src-tauri/Cargo.toml --release --bin reset-admin
Copy-Item `
  "src-tauri/target/release/reset-admin.exe" `
  "src-tauri/binaries/reset-admin-x86_64-pc-windows-msvc.exe" `
  -Force

Write-Host "Building NSIS installer..."
npm run tauri:build

Write-Host "Done. Installer:"
Get-ChildItem "src-tauri/target/release/bundle/nsis/*.exe" | Select-Object FullName, Length
