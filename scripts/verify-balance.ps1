$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
    $output = & cargo run --quiet -p healer-duty-cli -- --balance-scenario
    $cargoExit = $LASTEXITCODE
    $output | Write-Output
    if ($cargoExit -ne 0) {
        throw "Normal progression balance scenario failed with exit code $cargoExit."
    }

    $text = $output -join [Environment]::NewLine
    foreach ($marker in @(
        'practice_access=false; Base/Job=1/1; five initial healer skills',
        'slime x2 / no-support: Defeat',
        'slime x2 / initial-basic-support: Victory',
        'normal progression: 8/8 initial field enemies defeated by ordinary requests',
        'potion ordinary-request effective heal=',
        'normal autonomous hunt: Retreat',
        'retreat_return=true, rest_and_search_resume=true',
        'progressed-support comparison: poison_spider x1',
        'same scenario replay=PASS',
        'normal progression guardian: Victory',
        'player dodges cone/circle=',
        'same fixture replay: PASS',
        'GUI/OS mouse/render FPS: NOT_RUN'
    )) {
        if (-not $text.Contains($marker)) {
            throw "Balance scenario output omitted the required acceptance marker: $marker"
        }
    }

    Write-Output 'BALANCE_VERIFY_PASS normal progression, recovery, guardian, and deterministic replay'
}
finally {
    Pop-Location
}
