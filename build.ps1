# Tests, then builds releases/<version>: a portable zip and its checksum.
# -Installer also builds a setup program; for that Tauri downloads NSIS once.
param([switch]$SkipTests, [switch]$Installer)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
function Invoke-Checked([scriptblock]$Command) { & $Command; if ($LASTEXITCODE -ne 0) { throw "Failed: $Command" } }

if (-not (Test-Path node_modules)) { Invoke-Checked { npm ci } }
if (-not $SkipTests) {
    Invoke-Checked { cargo test -p storyforge-core }
    Invoke-Checked { npm test }
}
# Compilers write the places of source files into the program. They would show the name of the Windows account.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$HOME=home", "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$PSScriptRoot=storyforge") -join [char]0x1f
# The same for the C code of SQLite. This setting cannot hold spaces.
if ($HOME -notmatch ' ') { $env:CFLAGS = "/d1trimfile:$HOME\" }
if ($Installer) { Invoke-Checked { npx tauri build } } else { Invoke-Checked { npx tauri build --no-bundle } }
$out = Join-Path $PSScriptRoot "releases/$version"
$app = Join-Path $out 'StoryForge'
if ([Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes("$PSScriptRoot/target/release/storyforge.exe")).Contains($HOME)) { throw 'The program contains the path of your user folder. The package was not built.' }
if (Test-Path $app) { Remove-Item $app -Recurse -Force }
New-Item -ItemType Directory -Force $app | Out-Null
Copy-Item target/release/storyforge.exe (Join-Path $app 'StoryForge.exe')
# Everything that the README links to.
Copy-Item LICENSE, THIRD_PARTY_NOTICES.md, README.md, README.tr.md, CHANGELOG.md, CONTRIBUTING.md, SECURITY.md, docs $app -Recurse
New-Item -ItemType Directory -Force (Join-Path $app 'assets') | Out-Null
Copy-Item assets/logo.svg (Join-Path $app 'assets')
$zip = Join-Path $out "StoryForge-$version-win-x64.zip"
if (Test-Path $zip) { Remove-Item $zip }
Invoke-Checked { & "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C $out StoryForge }
$files = @($zip)
$setup = Join-Path $out "StoryForge-$version-setup.exe"
if (Test-Path $setup) { Remove-Item $setup }
if ($Installer) { Copy-Item "target/release/bundle/nsis/StoryForge_${version}_x64-setup.exe" $setup; $files += $setup }
$sums = foreach ($file in $files) { "$((Get-FileHash $file -Algorithm SHA256).Hash.ToLower())  $(Split-Path $file -Leaf)`n" }
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), -join $sums)
Get-ChildItem $out -File | ForEach-Object { Write-Output "$($_.Name) ($([math]::Round($_.Length / 1MB, 1)) MB)" }
