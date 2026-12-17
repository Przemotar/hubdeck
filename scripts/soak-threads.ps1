# Where the soak's processor time goes, by thread, for several installers in turns on the same deck
# (2026-12-17: 0.2.7 took 4 points more than 0.2.6 while the engine drew the same pictures; the gate's one
# number does not say where). Installs each, runs the gate's soak and reads the threads in the middle of it.
#
#   powershell -ExecutionPolicy Bypass -File scripts/soak-threads.ps1 -Setups <a.exe>,<b.exe> [-Rounds 1]
#
# The last one stays installed. His data: copy it first (gate-ab.ps1 does, this does not).
param([Parameter(Mandatory = $true)][string[]]$Setups, [int]$Rounds = 1)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$nsis = Join-Path $root "target\release\bundle\nsis"
New-Item -ItemType Directory -Force $nsis | Out-Null
$use = Join-Path $nsis "soak-threads_0.0.0_x64-setup.exe" # win-install.ps1 takes the newest installer
for ($r = 0; $r -lt $Rounds; $r++) {
    foreach ($setup in $Setups) {
        Copy-Item $setup $use -Force
        (Get-Item $use).LastWriteTime = Get-Date
        "== $(Split-Path -Leaf $setup)"
        powershell -ExecutionPolicy Bypass -File (Join-Path $root "scripts\win-install.ps1") | Select-Object -Last 1
        Start-Sleep -Seconds 20
        $gate = Start-Job -ScriptBlock { param($d) Set-Location $d; node scripts/release-gate.mjs --minutes 3 --skip audit,sizes,readme,calls,restarts,window,questions,catalog 2>&1 | Out-String } -ArgumentList $root
        Start-Sleep -Seconds 60
        $app = Get-CimInstance Win32_Process -Filter "Name='hubdeck.exe'" | Where-Object { $_.CommandLine -notmatch '--guard|--gpu-reader' } | Select-Object -First 1
        & (Join-Path $root ".venv\Scripts\python.exe") -I (Join-Path $root "scripts\thread-cpu.py") 60 hubdeck.exe $app.ProcessId
        $out = Receive-Job $gate -Wait -AutoRemoveJob
        ($out -split "`n" | Where-Object { $_ -match "soak CPU|rest of the PC|engine busy" } | Select-Object -Last 3) -join "`n"
    }
}
Remove-Item $use -Force
