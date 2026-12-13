# Builds a signed launcher release into .\dist. Upload both files to the website's launcher folder:
#   webroot/launcher/VexClientLauncher-<version>.exe  and  webroot/launcher/latest.json
# Bump `version` in Cargo.toml first. Needs release-key\private.key (never upload or commit it).
param([string]$Notes = "", [string]$BaseUrl = "https://vexclient.dev/launcher")
Set-Location $PSScriptRoot
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
cmd /c "cargo build --release --bin vexlauncher 2>&1"
if ($LASTEXITCODE) { Write-Error "build failed"; exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null
$exe = "dist\VexClientLauncher-$version.exe"
Copy-Item target\release\vexlauncher.exe $exe -Force
Copy-Item target\release\vexlauncher.exe dist\VexClientLauncher.exe -Force
$json = cmd /c "cargo run -q --release --bin vexrelease -- sign `"$exe`" $version `"$BaseUrl/VexClientLauncher-$version.exe`" `"$Notes`""
if ($LASTEXITCODE) { Write-Error "signing failed"; exit 1 }
[IO.File]::WriteAllText("$PWD\dist\latest.json", ($json -join "`n"))
Write-Host "Built $exe and dist\latest.json (version $version)"
