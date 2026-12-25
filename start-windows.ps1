# Starts Mains: the database, the API and the website, then opens it in the browser.
# The API and the website each get their own window. Close those windows to stop them.

$root = $PSScriptRoot
Set-Location $root
docker compose up -d
if ($LASTEXITCODE -ne 0) { Write-Host "Open Docker Desktop first, then try again." -ForegroundColor Red; exit 1 }

Start-Process powershell -WorkingDirectory (Join-Path $root "backend") -ArgumentList "-NoExit", "-Command", "cargo run"
Start-Process powershell -WorkingDirectory (Join-Path $root "web") -ArgumentList "-NoExit", "-Command", "npm.cmd run dev"

Write-Host "Starting... this can take a minute."
foreach ($i in 1..150) {
    Start-Sleep -Seconds 2
    try {
        Invoke-WebRequest "http://localhost:8080/api/v1/health" -UseBasicParsing -TimeoutSec 3 | Out-Null
        Invoke-WebRequest "http://localhost:3000" -UseBasicParsing -TimeoutSec 30 | Out-Null
        if (-not $env:CI) { Start-Process "http://localhost:3000" }
        Write-Host "Mains is running at http://localhost:3000" -ForegroundColor Green
        exit 0
    } catch { }
}
Write-Host "It didn't start. Look for red text in the two other windows." -ForegroundColor Red
exit 1
