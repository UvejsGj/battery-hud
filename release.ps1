# Builds the release and packs it into dist\battery-hud-<version>-windows-x64.zip, and with Inno Setup 7 also into
# dist\battery-hud-<version>-setup.exe. The app updates itself with the zip, so a release always needs that one.
param(
    # The compiler of Inno Setup
    [string]$Iscc = "$env:ProgramFiles\Inno Setup 7\ISCC.exe"
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# The remapping keeps folder names of this PC out of the programs. Setting flags here replaces the ones in
# .cargo\config.toml, so the C runtime flag is repeated.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @(
    '-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$PSScriptRoot=battery-hud"
) -join [char]0x1f
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'The build failed.' }
} finally {
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

$project = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$built = Join-Path $project.target_directory 'release'
$version = $project.packages[0].version
$name = "battery-hud-$version-windows-x64"
$folder = Join-Path $PSScriptRoot "dist\$name"

if (Test-Path $folder) { Remove-Item $folder -Recurse }
New-Item -ItemType Directory "$folder\tools" | Out-Null
Copy-Item "$built\battery-hud.exe", appsettings.json, LICENSE.txt, THIRD-PARTY.txt $folder
# The pictures stay on GitHub, because they are bigger than the app.
$pictures = "https://raw.githubusercontent.com/UvejsGj/battery-hud/v$version/assets/"
$readme = [IO.File]::ReadAllText("$PSScriptRoot\README.md") -replace '(src|srcset)="assets/', "`$1=`"$pictures"
[IO.File]::WriteAllText("$folder\README.md", $readme)
Copy-Item "$built\battery-probe.exe", "$built\airpods-sniffer.exe" "$folder\tools"
Compress-Archive $folder "$folder.zip" -Force
Get-FileHash "$folder.zip" | Format-List Hash, Path

if (Test-Path $Iscc) {
    & $Iscc /Q installer.iss "/DVersion=$version" "/DFiles=$folder"
    if ($LASTEXITCODE) { throw 'The installer could not be made.' }
    Get-FileHash "dist\battery-hud-$version-setup.exe" | Format-List Hash, Path
} else {
    Write-Warning "There is no installer, because Inno Setup is not at $Iscc"
}
