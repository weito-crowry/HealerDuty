$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
$exportDirectory = Join-Path $projectPath 'export'
$outputPath = Join-Path $exportDirectory 'HealerDuty.exe'

if (-not (Test-Path -LiteralPath $godotBinary)) {
    throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}
New-Item -ItemType Directory -Path $exportDirectory -Force | Out-Null

$stamp = [Guid]::NewGuid().ToString('N')
$stdoutPath = Join-Path $env:TEMP "healer-duty-export-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-export-$stamp.stderr"
$arguments = '--headless --path "{0}" --export-release "Windows Desktop" "{1}"' -f $projectPath, $outputPath

try {
    $process = Start-Process `
        -FilePath $godotBinary `
        -ArgumentList $arguments `
        -NoNewWindow `
        -Wait `
        -PassThru `
        -RedirectStandardOutput $stdoutPath `
        -RedirectStandardError $stderrPath

    if (Test-Path -LiteralPath $stdoutPath) {
        Get-Content -LiteralPath $stdoutPath
    }
    if (Test-Path -LiteralPath $stderrPath) {
        Get-Content -LiteralPath $stderrPath
    }
    if ($process.ExitCode -ne 0) {
        throw "Windows export failed with exit code $($process.ExitCode)."
    }
    if (-not (Test-Path -LiteralPath $outputPath)) {
        throw 'Godot returned exit code 0 but did not create the expected Windows executable.'
    }

    $artifact = Get-Item -LiteralPath $outputPath
    Write-Output "Windows export created: $($artifact.Name) ($($artifact.Length) bytes)"
}
finally {
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
}
