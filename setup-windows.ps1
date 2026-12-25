# Sets Mains up on a Windows computer: settings files, database, website packages, first build.
# Safe to run again: it never overwrites your settings or data.
#   powershell -ExecutionPolicy Bypass -File .\setup-windows.ps1

$root = $PSScriptRoot

function Fail($text) { Write-Host "`n$text" -ForegroundColor Red; exit 1 }
function Step($text) { Write-Host "`n== $text" -ForegroundColor Yellow }

Step "Checking the tools"
foreach ($tool in "git", "cargo", "node", "npm.cmd", "docker") {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Fail "$tool isn't installed, or this window was opened before it was. Restart the computer and try again." }
}
docker info --format "Docker {{.ServerVersion}} is running"
if ($LASTEXITCODE -ne 0) { Fail "Docker isn't running. Open Docker Desktop, wait until it says it's running, then try again." }

Step "Settings files"
$envFile = Join-Path $root "backend\.env"
if (-not (Test-Path $envFile)) {
    $text = [IO.File]::ReadAllText((Join-Path $root "backend\.env.example"))
    # A secret that locks saved PlayStation links. Made here, so nobody else ever sees it.
    $bytes = New-Object byte[] 32
    [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    $secret = -join ($bytes | ForEach-Object { $_.ToString("x2") })
    $text = $text -replace "(?m)^TOKEN_ENCRYPTION_KEY=\r?$", "TOKEN_ENCRYPTION_KEY=$secret"
    if (-not $env:CI) {
        $rawg = (Read-Host "Paste your RAWG key and press Enter (or just press Enter to skip)").Trim()
        if ($rawg -match "^[0-9a-zA-Z]+$") { $text = $text -replace "(?m)^RAWG_API_KEY=\r?$", "RAWG_API_KEY=$rawg" }
    }
    [IO.File]::WriteAllText($envFile, $text)
    Write-Host "Created backend\.env (your keys go in this file)"
}
$webEnv = Join-Path $root "web\.env.local"
if (-not (Test-Path $webEnv)) { Copy-Item (Join-Path $root "web\.env.example") $webEnv }

Step "Database"
Set-Location $root
docker compose up -d
if ($LASTEXITCODE -ne 0) { Fail "The database didn't start." }
foreach ($i in 1..40) {
    docker compose exec -T db pg_isready -h 127.0.0.1 -U mains
    if ($LASTEXITCODE -eq 0) { break }
    Start-Sleep -Seconds 2
}

Step "Building the API (the first time takes several minutes)"
Set-Location (Join-Path $root "backend")
cargo run -- migrate
if ($LASTEXITCODE -ne 0) { Fail "The API didn't build or couldn't reach the database. Copy the red text above to Claude." }

Step "Sample games"
Set-Location $root
docker compose cp backend/seeds/dev_games.sql db:/tmp/dev_games.sql
docker compose exec -T db psql -q -U mains -d mains -f /tmp/dev_games.sql
if ($LASTEXITCODE -ne 0) { Fail "Couldn't add the sample games." }

Step "Website packages"
Set-Location (Join-Path $root "web")
npm.cmd install
if ($LASTEXITCODE -ne 0) { Fail "Couldn't install the website packages." }

Set-Location $root
Write-Host "`nDone. Start Mains with:  powershell -ExecutionPolicy Bypass -File .\start-windows.ps1" -ForegroundColor Green
exit 0
