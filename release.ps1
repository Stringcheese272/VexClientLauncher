# Builds a signed launcher release (native UI) into .\dist. Upload to the website's launcher folder:
#   webroot/launcher/VexClientLauncher-<version>.exe  and then  webroot/launcher/latest.json
# plus VexClientLauncher-<version>-setup.exe / VexClientLauncher-setup.exe for new players.
# Bump `version` in native\Cargo.toml first. Needs release-key\private.key (never upload or commit it).
# Patch notes: -Notes "one line", or -NotesFile notes.md (one change per line, "- " for bullets, "# " for headings).
param([string]$Notes = "", [string]$NotesFile = "", [string]$BaseUrl = "https://vexclient.dev/launcher")
Set-Location $PSScriptRoot
$version = (Select-String -Path native\Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
cmd /c "cargo build --release -p vexnative 2>&1"
if ($LASTEXITCODE) { Write-Error "build failed"; exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null
$exe = "dist\VexClientLauncher-$version.exe"
Copy-Item target\release\vexclient-launcher.exe $exe -Force
Copy-Item target\release\vexclient-launcher.exe dist\VexClientLauncher.exe -Force
if ($NotesFile) { $Notes = "@" + (Resolve-Path $NotesFile).Path }
$json = cmd /c "cargo run -q --release --bin vexrelease -- sign `"$exe`" $version `"$BaseUrl/VexClientLauncher-$version.exe`" `"$Notes`""
if ($LASTEXITCODE) { Write-Error "signing failed"; exit 1 }
# Older releases' notes ride along in latest.json ("history"), so someone several versions behind
# jumps straight to the newest build and still sees everything that changed. dist\history.json keeps them.
$hist = @()
if (Test-Path dist\history.json) { $raw = Get-Content dist\history.json -Raw -Encoding UTF8 | ConvertFrom-Json; $hist = @($raw | ForEach-Object { $_ }) }
$hist = @($hist | Where-Object { $_.version -and $_.version -ne $version })
$new = ($json -join "`n") | ConvertFrom-Json
$new | Add-Member -NotePropertyName history -NotePropertyValue @($hist | Select-Object -First 30) -Force
[IO.File]::WriteAllText("$PWD\dist\latest.json", ($new | ConvertTo-Json -Depth 6))
$hist = @([pscustomobject]@{ version = $version; notes = $new.notes }) + $hist
[IO.File]::WriteAllText("$PWD\dist\history.json", (ConvertTo-Json -InputObject @($hist | Select-Object -First 30) -Depth 6))
# setup wizard for new players
$nsis = "$env:LOCALAPPDATA\tauri\NSIS-3.13\makensis.exe"
if (Test-Path $nsis) {
    Push-Location installer
    & $nsis -V1 "-DVERSION=$version" "-DEXE=..\target\release\vexclient-launcher.exe" "-DOUT=..\dist\VexClientLauncher-$version-setup.exe" setup.nsi
    Pop-Location
    if ($LASTEXITCODE) { Write-Error "installer failed"; exit 1 }
    Copy-Item "dist\VexClientLauncher-$version-setup.exe" dist\VexClientLauncher-setup.exe -Force
} else {
    Write-Warning "makensis not found at $nsis; skipped the setup wizard"
}
Write-Host "Built $exe, dist\latest.json and the setup wizard (version $version)"
