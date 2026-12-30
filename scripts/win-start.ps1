# Starts the installed HubDeck in the tray as Windows' own child, not as this session's: a program started from a session's
# shell ends with it (2026-12-27: his deck stood dark from 13:49 to 15:43 after `claude stop` of the session that had started it).
#   powershell -File scripts/win-start.ps1
$exe = Join-Path $env:LOCALAPPDATA "HubDeck\hubdeck.exe"
if (Get-CimInstance Win32_Process -Filter "Name='hubdeck.exe'" | Where-Object { $_.ExecutablePath -eq $exe }) { "HubDeck already runs"; exit 0 }
$r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "`"$exe`" --hidden" }
if ($r.ReturnValue -ne 0) { "did not start: $($r.ReturnValue)"; exit 1 }
$log = Join-Path $env:LOCALAPPDATA "dev.hubdeck.app\logs\hubdeck.log"
$from = (Get-Date).AddSeconds(-2)
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Seconds 1
    $deck = Get-Content $log -Tail 80 -ErrorAction SilentlyContinue | Select-String "\] connected " | Where-Object { [datetime]::ParseExact($_.Line.Substring(1, 10) + $_.Line.Substring(13, 8), "yyyy-MM-ddHH:mm:ss", $null) -ge $from }
    if ($deck.Count -ge 5) { break }
}
"HubDeck runs (pid $($r.ProcessId)), $($deck.Count) modules connected"
