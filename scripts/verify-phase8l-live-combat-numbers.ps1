param(
	[string]$RendererCaptureDirectory = ''
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
if (-not (Test-Path -LiteralPath $godotBinary)) {
	throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}

$stamp = [Guid]::NewGuid().ToString('N')
$isolatedDataPath = Join-Path $env:TEMP "healer-duty-phase8l-live-data-$stamp"
$stdoutPath = Join-Path $env:TEMP "healer-duty-phase8l-live-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-phase8l-live-$stamp.stderr"
$processEnvironment = @{
	APPDATA = $isolatedDataPath
	LOCALAPPDATA = $isolatedDataPath
}
$headlessArgument = ''
if ([string]::IsNullOrWhiteSpace($RendererCaptureDirectory)) {
	$headlessArgument = '--headless '
}
$arguments = '{0}--path "{1}" --script res://scripts/verify_phase8l_live_combat_numbers.gd' -f $headlessArgument, $projectPath
if (-not [string]::IsNullOrWhiteSpace($RendererCaptureDirectory)) {
	$processEnvironment['HEALERDUTY_8L_LIVE_CAPTURE_DIR'] = [System.IO.Path]::GetFullPath($RendererCaptureDirectory)
}

try {
	$importProcess = Start-Process `
		-FilePath $godotBinary `
		-ArgumentList ('--headless --editor --path "{0}" --import --quit' -f $projectPath) `
		-WindowStyle Hidden `
		-PassThru `
		-Wait `
		-Environment $processEnvironment
	if ($importProcess.ExitCode -ne 0) {
		throw "Godot 8L live-combat asset import failed with exit code $($importProcess.ExitCode)."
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
	Write-Output "Godot 8L live-combat verification exit code: $($process.ExitCode)"
	if ($process.ExitCode -ne 0) {
		throw "Godot 8L live-combat verification failed with exit code $($process.ExitCode)."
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
