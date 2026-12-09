$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
$sourceRoot = Join-Path $repoRoot 'routines'
if (-not (Test-Path -LiteralPath $godotBinary)) {
	throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}

$stamp = [Guid]::NewGuid().ToString('N')
$isolatedDataPath = Join-Path $env:TEMP "healer-duty-phase8nf-data-$stamp"
$isolatedGameDataPath = Join-Path $isolatedDataPath 'Godot\app_userdata\HealerDuty (仮称)\HealerDuty'
$isolatedRoutinesPath = Join-Path $env:TEMP "healer-duty-phase8nf-routines-$stamp"
$stdoutPath = Join-Path $env:TEMP "healer-duty-phase8nf-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-phase8nf-$stamp.stderr"
$previousAppData = $env:APPDATA
$previousLocalAppData = $env:LOCALAPPDATA
$previousRoutineRoot = $env:HEALER_DUTY_ROUTINES_DIR

try {
	New-Item -ItemType Directory -Path $isolatedGameDataPath, $isolatedRoutinesPath -Force | Out-Null
	Copy-Item -LiteralPath (Join-Path $sourceRoot 'manifest.toml') -Destination $isolatedRoutinesPath
	foreach ($directory in @('common', 'monsters', 'npc_templates', 'player', 'party')) {
		$sourcePath = Join-Path $sourceRoot $directory
		if (Test-Path -LiteralPath $sourcePath) {
			Copy-Item -LiteralPath $sourcePath -Destination $isolatedRoutinesPath -Recurse
		}
	}
	$env:APPDATA = $isolatedDataPath
	$env:LOCALAPPDATA = $isolatedDataPath
	$env:HEALER_DUTY_ROUTINES_DIR = $isolatedRoutinesPath

	$import = Start-Process `
		-FilePath $godotBinary `
		-ArgumentList ('--headless --editor --path "{0}" --import --quit' -f $projectPath) `
		-WindowStyle Hidden `
		-PassThru `
		-Wait
	if ($import.ExitCode -ne 0) {
		throw "Godot 8N-F verifier asset import failed with exit code $($import.ExitCode)."
	}

	$arguments = '--headless --path "{0}" --script res://scripts/verify_phase8nf_party_routines.gd' -f $projectPath
	$process = Start-Process `
		-FilePath $godotBinary `
		-ArgumentList $arguments `
		-WindowStyle Hidden `
		-PassThru `
		-Wait `
		-RedirectStandardOutput $stdoutPath `
		-RedirectStandardError $stderrPath
	if (Test-Path -LiteralPath $stdoutPath) { Get-Content -LiteralPath $stdoutPath }
	if (Test-Path -LiteralPath $stderrPath) { Get-Content -LiteralPath $stderrPath }
	Write-Output "Godot 8N-F normal-main-scene verification exit code: $($process.ExitCode)"
	if ($process.ExitCode -ne 0) {
		throw "Godot 8N-F main-scene verification failed with exit code $($process.ExitCode)."
	}
}
finally {
	$env:APPDATA = $previousAppData
	$env:LOCALAPPDATA = $previousLocalAppData
	$env:HEALER_DUTY_ROUTINES_DIR = $previousRoutineRoot
	Remove-Item -LiteralPath $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
	$temporaryRoot = [System.IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') + '\'
	foreach ($targetPath in @($isolatedDataPath, $isolatedRoutinesPath)) {
		$targetFullPath = [System.IO.Path]::GetFullPath($targetPath)
		if (-not $targetFullPath.StartsWith($temporaryRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
			throw "Refusing to remove verifier data outside TEMP: $targetFullPath"
		}
		Remove-Item -LiteralPath $targetFullPath -Recurse -Force -ErrorAction SilentlyContinue
	}
}
