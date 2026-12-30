# Install the newest built HubDeck on this PC without taking the owner's focus (the Windows side of
# scripts/mac-install.sh). Build first: scripts/test-build.ps1 (a test build, faster), or
# cd app; pnpm tauri build --bundles nsis (a release build)
#
#   powershell -ExecutionPolicy Bypass -File scripts/win-install.ps1
#   ... -File scripts/win-install.ps1 -Force   # install even while the owner uses the assistant
#   ... -File scripts/win-install.ps1 -Check   # only say whether an install now would interrupt him
#
# It does not install while the owner is in the middle of something the restart would take away:
# an assistant turn running or finished in the last 15 min, or a version on the deck for a try
# (owner's pick 2a, 2026-10-23; at 18:59 on 2026-10-22 an install restarted HubDeck 20 s after his
# assistant turn and took its changes off his deck).
#
# The running copy is asked to quit through the local API (it hands the deck back; killing it can
# leave the keys module mid-picture, docs/KNOWLEDGE.md), the installer runs silently (/S), and the
# app starts in the tray (--hidden).
param([switch]$Force, [switch]$Check)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
# the newest of a release build and a test build (scripts/test-build.ps1)
$setup = Get-ChildItem "$root\target\release\bundle\nsis\*-setup.exe", "$root\target\test-build\release\bundle\nsis\*-setup.exe" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $setup) { Write-Error "no installer in target\release or target\test-build: build first" }
$data = "$env:APPDATA\dev.hubdeck.app"
$exe = "$env:LOCALAPPDATA\HubDeck\hubdeck.exe"

# the app and its guard (hubdeck --guard, which leaves when the app quits) are the same program
$running = Get-Process -Name hubdeck -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }
if ($running -and -not $Force) {
    $busy = @()
    # a turn running now: Claude Code started by HubDeck
    $ids = @($running | ForEach-Object { $_.Id })
    if (Get-CimInstance Win32_Process -Filter "Name = 'claude.exe'" | Where-Object { $ids -contains $_.ParentProcessId }) { $busy += "an assistant turn is running" }
    # a turn finished in the last 15 min
    $log = "$env:LOCALAPPDATA\dev.hubdeck.app\logs\hubdeck.log"
    $since = (Get-Date).AddMinutes(-15)
    $last = Get-Content $log -Tail 20000 -ErrorAction SilentlyContinue | Where-Object { $_ -match '^\[(\d{4}-\d\d-\d\d)\]\[(\d\d:\d\d:\d\d)\].*assistant: turn finished' } | Select-Object -Last 1
    if ($last -match '^\[(\d{4}-\d\d-\d\d)\]\[(\d\d:\d\d:\d\d)\]') {
        $at = [datetime]::ParseExact("$($Matches[1]) $($Matches[2])", "yyyy-MM-dd HH:mm:ss", $null)
        if ($at -gt $since) { $busy += "an assistant turn finished at $($Matches[2])" }
    }
    # a version on the deck for a try
    try {
        $token = (Get-Content "$data\api-token" -Raw).Trim()
        $port = (Get-Content "$data\api-http-port" -Raw).Trim()
        $state = Invoke-RestMethod -Uri "http://127.0.0.1:$port/api/state" -Headers @{ Authorization = "Bearer $token" } -TimeoutSec 5
        if ($state.trying) { $busy += "a version is on the deck for a try" }
    } catch { Write-Output "reading the state through the API failed: $_" }
    if ($busy) {
        Write-Output ("not installed: the owner is using HubDeck ({0}); wait, or run with -Force when he says so" -f ($busy -join "; "))
        exit 2
    }
}
if ($Check) { Write-Output "free: nothing of the owner's would be interrupted"; exit 0 }
if ($running) {
    try {
        $token = (Get-Content "$data\api-token" -Raw).Trim()
        $port = (Get-Content "$data\api-http-port" -Raw).Trim()
        Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$port/api/quit" -Headers @{ Authorization = "Bearer $token" } -TimeoutSec 5 | Out-Null
    } catch { Write-Output "quit through the API failed: $_" }
    for ($i = 0; $i -lt 30 -and (Get-Process -Id $running.Id -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 500 }
    if (Get-Process -Id $running.Id -ErrorAction SilentlyContinue) { Write-Error "HubDeck did not quit within 15 s" }
}

# The app itself, not a step of a Claude Code session (`--claude-hook`), which is the same program for a moment: one met here was
# taken for the app, nothing was started, and a good build was put back as failed (2026-12-28, 10:55)
function Test-AppRuns {
    [bool](Get-CimInstance Win32_Process -Filter "Name = 'hubdeck.exe'" | Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -and $_.CommandLine -notmatch '--(claude-hook|guard|gpu-reader|mcp)' })
}

function Install-And-Start($file) {
    # each step of a connected Claude Code session starts hubdeck.exe for a moment (`--claude-hook`), and an installer that
    # meets one gives up with 2 (2026-12-22, 07:24: the deck stood without HubDeck): again, up to eight times
    for ($try = 1; $try -le 8; $try++) {
        $p = Start-Process -FilePath $file -ArgumentList "/S" -PassThru -Wait
        if ($p.ExitCode -eq 0) { break }
        Write-Output "try ${try}: the installer ended with $($p.ExitCode)"
        Start-Sleep -Milliseconds (300 * $try)
    }
    # never leave the deck without the app: what is there is started, then the failure is told
    $failed = $p.ExitCode
    # a silent NSIS install may start the app itself; start it in the tray only if it did not
    Start-Sleep -Seconds 2
    if (-not (Test-AppRuns)) {
        # started through WMI, not as a child of this shell: a Claude Code session that ends takes its
        # child processes with it, and the app and its guard died with the session at 14:02 on
        # 2026-10-16 without handing the deck back (docs/KNOWLEDGE.md)
        $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "`"$exe`" --hidden" }
        if ($r.ReturnValue -ne 0) { Write-Error "starting HubDeck failed: $($r.ReturnValue)" }
    }
    if ($failed -ne 0) { Write-Error "the installer ended with $failed; the version from before runs" }
}

# the log from here on is this install's start: read 20 s of it after the install, and on a panic,
# a guard line "ended without quitting" or no "guard running" put the last installer that started
# cleanly back (owner's "2a", 2026-10-25: the 11:22 install of session 29 crashed three times at start)
$log = "$env:LOCALAPPDATA\dev.hubdeck.app\logs\hubdeck.log"
$from = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }
$good = "$root\target\last-good-setup.exe"

Write-Output ("installing {0} ({1:N1} MB, built {2})" -f $setup.Name, ($setup.Length / 1MB), $setup.LastWriteTime.ToString("HH:mm"))
Install-And-Start $setup.FullName
Start-Sleep -Seconds 20
$text = ""
if (Test-Path $log) {
    $fs = [IO.File]::Open($log, "Open", "Read", "ReadWrite")
    # the log rotates at 2 MB: a shorter file is a new one, read from its start
    if ($fs.Length -lt $from) { $from = 0 }
    $fs.Position = $from
    $text = (New-Object IO.StreamReader($fs)).ReadToEnd()
    $fs.Close()
}
$bad = @()
if ($text -match "panic in thread") { $bad += "a panic" }
if ($text -match "ended without quitting") { $bad += "the guard saw it end without quitting" }
if ($text -notmatch "guard running") { $bad += "no 'guard running' line" }
if ($bad) {
    Write-Output ("THE NEW BUILD FAILED AT START ({0}); log since the install:" -f ($bad -join "; "))
    Write-Output (($text -split "`n" | Select-Object -First 40) -join "`n")
    if (-not (Test-Path $good)) { Write-Error "no last good installer in target\ to go back to; HubDeck stays on the failed build" }
    Write-Output ("going back to the last good installer ({0})" -f (Get-Item $good).LastWriteTime.ToString("yyyy-MM-dd HH:mm"))
    # quit through the API when it still answers (it hands the deck back), else stop it
    try {
        $token = (Get-Content "$data\api-token" -Raw).Trim()
        $port = (Get-Content "$data\api-http-port" -Raw).Trim()
        Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$port/api/quit" -Headers @{ Authorization = "Bearer $token" } -TimeoutSec 5 | Out-Null
        Start-Sleep -Seconds 5
    } catch { Write-Output "quit through the API failed: $_" }
    Get-Process -Name hubdeck -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force
    Start-Sleep -Seconds 2
    Install-And-Start $good
    Write-Output ("back on the last good build: {0}" -f (Get-Item $exe).LastWriteTime.ToString("yyyy-MM-dd HH:mm"))
    exit 3
}
Copy-Item $setup.FullName $good -Force
$started = ([regex]::Matches($text, "\[(\d\d:\d\d:\d\d)\]\[INFO\]\[hubdeck_lib::guard\] guard running") | Select-Object -Last 1).Groups[1].Value
Write-Output ("installed and running: {0}, guard running {1}, 20 s of its log clean" -f (Get-Item $exe).LastWriteTime.ToString("yyyy-MM-dd HH:mm"), $started)
