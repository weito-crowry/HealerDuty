param(
	[switch]$AllowFailure
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
if (-not (Test-Path -LiteralPath $godotBinary)) {
	throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}

$stamp = [Guid]::NewGuid().ToString('N')
$isolatedDataPath = Join-Path $env:TEMP "healer-duty-phase8nc-data-$stamp"
$stdoutPath = Join-Path $env:TEMP "healer-duty-phase8nc-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-phase8nc-$stamp.stderr"
$processEnvironment = @{
	APPDATA = $isolatedDataPath
	LOCALAPPDATA = $isolatedDataPath
}
$arguments = '--headless --path "{0}" --script res://scripts/verify_phase8nc_routines.gd' -f $projectPath

try {
	$process = Start-Process `
		-FilePath $godotBinary `
		-ArgumentList ('--headless --editor --path "{0}" --import --quit' -f $projectPath) `
		-WindowStyle Hidden `
		-PassThru `
		-Wait `
		-Environment $processEnvironment
	if ($process.ExitCode -ne 0) {
		throw "Godot 8N-C verifier asset import failed with exit code $($process.ExitCode)."
	}
	$process = Start-Process `
		-FilePath $godotBinary `
		-ArgumentList $arguments `
		-WindowStyle Hidden `
		-PassThru `
		-Wait `
		-Environment $processEnvironment `
		-RedirectStandardOutput $stdoutPath `
		-RedirectStandardError $stderrPath
	if (Test-Path -LiteralPath $stdoutPath) { Get-Content -LiteralPath $stdoutPath }
	if (Test-Path -LiteralPath $stderrPath) { Get-Content -LiteralPath $stderrPath }
	Write-Output "Godot 8N-C main-scene verification exit code: $($process.ExitCode)"
	if ($process.ExitCode -ne 0 -and -not $AllowFailure) {
		throw "Godot 8N-C main-scene verification failed with exit code $($process.ExitCode)."
	}
}
finally {
	Remove-Item -LiteralPath $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
	$temporaryRoot = [System.IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') + '\'
	$isolatedDataFullPath = [System.IO.Path]::GetFullPath($isolatedDataPath)
	if (-not $isolatedDataFullPath.StartsWith($temporaryRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
		throw "Refusing to remove isolated user data outside TEMP: $isolatedDataFullPath"
	}
	Remove-Item -LiteralPath $isolatedDataFullPath -Recurse -Force -ErrorAction SilentlyContinue
}
