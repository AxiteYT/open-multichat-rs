$ErrorActionPreference = "Stop"

cargo build --release

Write-Host "Built: target\release\open-multichat-rs.exe"
