#Requires -Version 7.4
# Exercise the Windows GUI worker in an isolated portable installation.
param([Parameter(Mandatory, Position = 0)][string]$Archive)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$Archive = (Resolve-Path -LiteralPath $Archive).Path
$test = cargo test --locked -p gewu-update --lib --no-run --message-format=json |
    ForEach-Object { ConvertFrom-Json -InputObject $_ } |
    Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable }
if (!$test.executable) { throw 'Missing Gewu update test executable.' }

$root = [IO.Directory]::CreateTempSubdirectory('gewu-rehearsal-')
try {
    $installed = Join-Path $root.FullName 'Gewu.exe'
    $worker = Join-Path $root.FullName '.gewu-update-rehearsal.exe'
    Expand-Archive -LiteralPath $Archive -DestinationPath $root.FullName
    Move-Item -LiteralPath $installed -Destination $worker
    $expected = (Get-FileHash -LiteralPath $worker).Hash
    Copy-Item -LiteralPath $test.executable -Destination $installed

    $start = [Diagnostics.ProcessStartInfo]::new($installed)
    $start.UseShellExecute = $false
    $start.Environment['GEWU_REHEARSAL_ARCHIVE'] = $Archive
    $start.Arguments = '--ignored --exact windows::tests::hand_off_before_exit'
    $process = [Diagnostics.Process]::Start($start)
    if (!$process.WaitForExit(60000)) {
        $process.Kill($true)
        throw 'The update handoff timed out.'
    }
    if ($process.ExitCode -ne 0) { throw 'The update handoff failed.' }

    # The worker may already have committed and exited.
    $workerId = Get-Content -LiteralPath (Join-Path $root.FullName 'worker.pid')
    $pending = Get-Process -Id $workerId -ErrorAction SilentlyContinue
    if ($pending -and $pending.Path -eq $worker -and !$pending.WaitForExit(30000)) {
        $pending.Kill()
        throw 'The update worker timed out.'
    }
    if ((Get-FileHash -LiteralPath $installed).Hash -ne $expected) {
        throw 'The replacement does not match the release executable.'
    }
} finally {
    $root.Delete($true)
}
