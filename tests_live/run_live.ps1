# Starts the debug app and drives it with cdp_smoke.mjs. Build first: cargo build in src-tauri.
$root = Split-Path $PSScriptRoot
$log = "$PSScriptRoot\live_run.log"
$env:LAH_CDP_PORT = "9222"
Get-Process LocalAIStudio -ErrorAction SilentlyContinue | Stop-Process -Force
$p = Start-Process "$root\apps\desktop\src-tauri\target\debug\LocalAIStudio.exe" -PassThru -RedirectStandardError "$PSScriptRoot\app_stderr.log" -RedirectStandardOutput "$PSScriptRoot\app_stdout.log"
"=== $(Get-Date -f s) app pid $($p.Id)" | Out-File $log -Encoding utf8
node "$PSScriptRoot\cdp_smoke.mjs" 9222 2>&1 | Out-File $log -Append -Encoding utf8
"SMOKE_EXIT=$LASTEXITCODE" | Out-File $log -Append -Encoding utf8
Start-Sleep 1
if ($p.HasExited) { "APP_EXITED code=$($p.ExitCode)" | Out-File $log -Append -Encoding utf8 } else { "APP_ALIVE" | Out-File $log -Append -Encoding utf8 }
