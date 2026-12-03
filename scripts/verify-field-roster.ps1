$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
if (-not (Test-Path -LiteralPath $godotBinary)) {
    throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}

$stamp = [Guid]::NewGuid().ToString('N')
$stdoutPath = Join-Path $env:TEMP "healer-duty-field-roster-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-field-roster-$stamp.stderr"
$arguments = '--headless --path "{0}" --script res://scripts/verify_field_roster.gd' -f $projectPath

try {
    $process = Start-Process `
        -FilePath $godotBinary `
        -ArgumentList $arguments `
        -WindowStyle Hidden `
        -PassThru `
        -RedirectStandardOutput $stdoutPath `
        -RedirectStandardError $stderrPath

    if (-not $process.WaitForExit(180000)) {
        $process.Kill()
        $process.WaitForExit()
        throw 'Godot field roster verification exceeded its 180-second process limit.'
    }

    if (Test-Path -LiteralPath $stdoutPath) {
        Get-Content -LiteralPath $stdoutPath
    }
    if (Test-Path -LiteralPath $stderrPath) {
        Get-Content -LiteralPath $stderrPath
    }
    Write-Output "Godot field roster headless exit code: $($process.ExitCode)"
    if ($process.ExitCode -ne 0) {
        throw "Godot field roster verification failed with exit code $($process.ExitCode)."
    }
}
finally {
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
}
