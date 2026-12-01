$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$linker = Get-Command 'link.exe' -ErrorAction SilentlyContinue

if (-not (Test-Path -LiteralPath $godotBinary)) {
    throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}
if (-not $linker) {
    throw 'Run this script from the x64 Native Tools Command Prompt/PowerShell for Visual Studio.'
}

Push-Location $repoRoot
try {
    cargo build --release -p healer-duty-gdextension
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $library = Join-Path $repoRoot 'target\release\healer_duty_gdextension.dll'
    $godotBin = Join-Path $repoRoot 'godot\bin'
    if (-not (Test-Path -LiteralPath $library)) {
        throw "Expected GDExtension library was not produced: $library"
    }

    New-Item -ItemType Directory -Path $godotBin -Force | Out-Null
    Copy-Item -LiteralPath $library -Destination (Join-Path $godotBin 'healer_duty_gdextension.dll') -Force
    Write-Output 'GDExtension copied to godot/bin/healer_duty_gdextension.dll'
}
finally {
    Pop-Location
}
