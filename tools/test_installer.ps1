$ErrorActionPreference = 'Stop'
$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
$folder = Join-Path $env:LOCALAPPDATA 'Programs\SeedCat'
$program = Join-Path $folder 'seedcat.exe'
$setup = @(Get-ChildItem (Join-Path $PSScriptRoot '..\target\installer\*-setup.exe'))
if ($setup.Count -ne 1) { throw "Expected one installer, found $($setup.Count)" }
if (Test-Path $folder) { throw 'SeedCat is already installed here' }

function Wait-Exit($process) {
    $null = $process.Handle
    if (-not $process.WaitForExit(120000)) { throw "$($process.ProcessName) did not finish" }
    if ($process.ExitCode -ne 0) { throw "Exit code $($process.ExitCode)" }
}

function Get-Running {
    foreach ($attempt in 1..50) {
        $running = @(Get-Process seedcat -ErrorAction SilentlyContinue)
        if ($running.Count -eq 1 -and $running[0].MainWindowHandle -ne 0) { return $running[0] }
        Start-Sleep -Milliseconds 200
    }
    throw 'SeedCat is not running'
}

Wait-Exit (Start-Process $setup[0] $silent -PassThru)
$first = Get-Running

$update = Start-Process $setup[0] $silent -PassThru
Start-Sleep -Seconds 3
if ($update.HasExited) { throw 'The update did not wait for SeedCat' }
Stop-Process $first
Wait-Exit $update
$second = Get-Running
if ($second.Id -eq $first.Id) { throw 'The update did not restart SeedCat' }

Stop-Process $second
$second.WaitForExit()
Wait-Exit (Start-Process (Join-Path $folder 'unins000.exe') $silent -PassThru)
foreach ($attempt in 1..50) {
    if (-not (Test-Path $program)) { break }
    Start-Sleep -Milliseconds 200
}
if (Test-Path $program) { throw 'The program was not removed' }
'Install, update and removal succeeded'
