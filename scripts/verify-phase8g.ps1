$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$godotBinary = Join-Path $repoRoot 'tools\godot\Godot_v4.7.2-stable_win64.exe'
$projectPath = Join-Path $repoRoot 'godot'
if (-not (Test-Path -LiteralPath $godotBinary)) {
	throw 'Godot 4.7.2 Standard is missing. See README.md for the official download and local tools path.'
}

function Invoke-GodotBounded {
	param(
		[string]$Arguments,
		[int]$TimeoutMilliseconds,
		[string]$StdoutPath,
		[string]$StderrPath,
		[string]$TimeoutMessage
	)

	$startInfo = New-Object System.Diagnostics.ProcessStartInfo
	$startInfo.FileName = $godotBinary
	$startInfo.Arguments = $Arguments
	$startInfo.WorkingDirectory = $repoRoot
	$startInfo.UseShellExecute = $false
	$startInfo.CreateNoWindow = $true
	$startInfo.RedirectStandardOutput = $true
	$startInfo.RedirectStandardError = $true
	$process = New-Object System.Diagnostics.Process
	$process.StartInfo = $startInfo
	[void]$process.Start()
	$stdout = $process.StandardOutput.ReadToEndAsync()
	$stderr = $process.StandardError.ReadToEndAsync()

	if (-not $process.WaitForExit($TimeoutMilliseconds)) {
		$process.Kill()
		$process.WaitForExit()
		[System.IO.File]::WriteAllText($StdoutPath, $stdout.Result, [System.Text.Encoding]::UTF8)
		[System.IO.File]::WriteAllText($StderrPath, $stderr.Result, [System.Text.Encoding]::UTF8)
		throw $TimeoutMessage
	}
	$process.WaitForExit()
	[System.IO.File]::WriteAllText($StdoutPath, $stdout.Result, [System.Text.Encoding]::UTF8)
	[System.IO.File]::WriteAllText($StderrPath, $stderr.Result, [System.Text.Encoding]::UTF8)
	return [int]$process.ExitCode
}

$stamp = [Guid]::NewGuid().ToString('N')
$importStdoutPath = Join-Path $env:TEMP "healer-duty-phase8g-import-$stamp.stdout"
$importStderrPath = Join-Path $env:TEMP "healer-duty-phase8g-import-$stamp.stderr"
$stdoutPath = Join-Path $env:TEMP "healer-duty-phase8g-$stamp.stdout"
$stderrPath = Join-Path $env:TEMP "healer-duty-phase8g-$stamp.stderr"
$arguments = '--headless --path "{0}" --script res://scripts/verify_phase8g.gd' -f $projectPath

try {
	$importArguments = '--headless --editor --path "{0}" --import --quit' -f $projectPath
	$importExitCode = Invoke-GodotBounded `
		-Arguments $importArguments `
		-TimeoutMilliseconds 90000 `
		-StdoutPath $importStdoutPath `
		-StderrPath $importStderrPath `
		-TimeoutMessage 'Godot Phase 8G asset import exceeded its 90-second process limit.'
	if (Test-Path -LiteralPath $importStdoutPath) { Get-Content -LiteralPath $importStdoutPath }
	if (Test-Path -LiteralPath $importStderrPath) { Get-Content -LiteralPath $importStderrPath }
	if ($importExitCode -ne 0) { throw "Godot Phase 8G asset import failed with exit code $importExitCode." }

	$verifyExitCode = Invoke-GodotBounded `
		-Arguments $arguments `
		-TimeoutMilliseconds 180000 `
		-StdoutPath $stdoutPath `
		-StderrPath $stderrPath `
		-TimeoutMessage 'Godot Phase 8G verification exceeded its 180-second process limit.'

	if (Test-Path -LiteralPath $stdoutPath) { Get-Content -LiteralPath $stdoutPath }
	if (Test-Path -LiteralPath $stderrPath) { Get-Content -LiteralPath $stderrPath }
	Write-Output "Godot Phase 8G verification exit code: $verifyExitCode"
	if ($verifyExitCode -ne 0) { throw "Godot Phase 8G verification failed with exit code $verifyExitCode." }
}
finally {
	Remove-Item -LiteralPath $importStdoutPath, $importStderrPath, $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
}
