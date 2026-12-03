# Build the Deenozor desktop and command-line clients for Windows.
# Run from the repository root:  .\build-windows.ps1

$ErrorActionPreference = "Stop"

Write-Host "Building Deenozor for Windows..." -ForegroundColor Cyan

cargo build --release -p deenozor-gui
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

cargo build --release -p deenozor
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ""
Write-Host "Built:" -ForegroundColor Green
Write-Host "  target\release\deenozor-gui.exe   (desktop client)"
Write-Host "  target\release\deenozor.exe       (command-line client)"
