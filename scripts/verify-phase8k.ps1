$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
if (-not (Test-Path -LiteralPath $godotBinary)) {
	throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}

$stamp = [Guid]::NewGuid().ToString('N')
$stdoutPath = Join-Path $env:TEMP "healer-duty-phase8k-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-phase8k-$stamp.stderr"
$arguments = '--headless --path "{0}" --script res://scripts/verify_phase8k.gd' -f $projectPath

try {
	$importProcess = Start-Process `
		-FilePath $godotBinary `
		-ArgumentList ('--headless --editor --path "{0}" --import --quit' -f $projectPath) `
		-WindowStyle Hidden `
		-PassThru `
		-Wait
	if ($importProcess.ExitCode -ne 0) { throw "Godot Phase 8K asset import failed with exit code $($importProcess.ExitCode)." }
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
		throw 'Godot Phase 8K verification exceeded its 180-second process limit.'
	}
	if (Test-Path -LiteralPath $stdoutPath) { Get-Content -LiteralPath $stdoutPath }
	if (Test-Path -LiteralPath $stderrPath) { Get-Content -LiteralPath $stderrPath }
	Write-Output "Godot Phase 8K verification exit code: $($process.ExitCode)"
	if ($process.ExitCode -ne 0) { throw "Godot Phase 8K verification failed with exit code $($process.ExitCode)." }
}
finally {
	Remove-Item -LiteralPath $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
}
