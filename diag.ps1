$exe = Resolve-Path target/release/storyforge.exe
whoami /groups | Select-String 'Label'
Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' | Select-Object pv | Out-String
$env:STORYFORGE_DATA = "$env:RUNNER_TEMP\sf"
$env:WEBVIEW2_USER_DATA_FOLDER = "$env:RUNNER_TEMP\sf-webview"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9555'
$p = Start-Process $exe -PassThru
Start-Sleep 25
"exited: $($p.HasExited) title: '$((Get-Process -Id $p.Id).MainWindowTitle)'"
Get-CimInstance Win32_Process -Filter "name='msedgewebview2.exe' or name='storyforge.exe'" | ForEach-Object { "$($_.ProcessId) <- $($_.ParentProcessId) $($_.CommandLine)"; '' }
Get-NetTCPConnection -State Listen | Where-Object LocalPort -eq 9555 | Out-String
try { (Invoke-WebRequest http://127.0.0.1:9555/json -UseBasicParsing).Content } catch { "json: $_" }
Get-ChildItem "$env:RUNNER_TEMP\sf*" -Recurse -Depth 2 | Select-Object -First 30 FullName | Out-String -Width 200
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$i = New-Object Drawing.Bitmap $b.Width, $b.Height
[Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
$i.Save("$PWD\desk.png")
exit 0
