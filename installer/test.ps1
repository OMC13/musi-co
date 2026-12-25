# Tries the installer on a computer that is thrown away afterwards: it installs and removes Musi-Co for the user it runs as.
param([string]$Setup)
$ErrorActionPreference = "Stop"
$dir = "$env:LOCALAPPDATA\Programs\Musi-Co"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
$list = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall"
function Must($ok, $why) { if (!$ok) { throw $why } }
function Answers($exe) {
  # a pipe of PowerShell does not wait for a program without a console: files do
  '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | Set-Content ask.txt
  $p = Start-Process -Wait -PassThru $exe -ArgumentList "--mcp" -RedirectStandardInput ask.txt -RedirectStandardOutput said.txt
  Must (Select-String -Quiet -Path said.txt -Pattern "write_notes") "the installed program does not answer (it ended with $($p.ExitCode)): $(Get-Content said.txt -Raw)"
}

"== a new install"
Start-Process -Wait $Setup -ArgumentList "/S"
Get-ChildItem $dir | Format-Table Name, Length
Answers "$dir\Musi-Co.exe"
Must (Test-Path "$menu\Musi-Co\Musi-Co.lnk") "no shortcut"
Start-Process -Wait "$dir\Uninstall.exe" -ArgumentList "/S", "_?=$dir"
Must (!(Test-Path "$dir\Musi-Co.exe")) "it is still there"
Must (!(Test-Path "$list\Musi-Co")) "Windows still lists it"

"== over Musi-Co 0.7.6 and a test version"
gh release download v0.7.6 -R $env:GITHUB_REPOSITORY -p "Musi-Co-Setup-0.7.6.exe" -O old.exe
if ($LASTEXITCODE -eq 0) { Start-Process -Wait .\old.exe -ArgumentList "/S" } else {
  "0.7.6 can't be downloaded: its files are made by hand"
  New-Item -Force -ItemType Directory "$dir\musico\web\js", "$dir\bin" | Out-Null
  "x" | Set-Content "$dir\musico\app.py"; "x" | Set-Content "$dir\musico\web\js\app.js"; "x" | Set-Content "$dir\bin\uv.exe"; "x" | Set-Content "$dir\pyproject.toml"; "x" | Set-Content "$dir\Musi-Co.exe"
  New-Item -Force "HKCU:\Software\Musi-Co" | Set-ItemProperty -Name InstallDir -Value $dir
}
Must (Test-Path "$dir\musico\app.py") "the older version was not installed"
New-Item -Force -ItemType Directory "$dir\.venv\Scripts" | Out-Null
"x" | Set-Content "$dir\.venv\Scripts\pythonw.exe"
$song = "$env:LOCALAPPDATA\Musi-Co\projects\Song\project.json"
New-Item -Force -ItemType File $song | Out-Null
$test = "$env:LOCALAPPDATA\Programs\Musi-Co Rust"
New-Item -Force -ItemType Directory $test | Out-Null
"x" | Set-Content "$test\Musi-Co.exe"
New-Item -Force "HKCU:\Software\Musi-Co Rust" | Set-ItemProperty -Name InstallDir -Value $test
# as Musi-Co 0.7.6 does it
$down = "$env:LOCALAPPDATA\Musi-Co\downloads"
New-Item -Force -ItemType Directory $down | Out-Null
Copy-Item $Setup "$down\Musi-Co-Setup-x64.exe"
$env:MUSICO_HOME = "$PWD\home"
$p = Start-Process -PassThru "$down\Musi-Co-Setup-x64.exe" -ArgumentList "/UPDATE"
Must ($p.WaitForExit(60000)) "the update does not end"
Start-Sleep 3
"opened again: $((Get-Process "Musi-Co" -ErrorAction SilentlyContinue).Path)"
Get-Process "Musi-Co" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1
Get-ChildItem $dir | Format-Table Name, Length
Answers "$dir\Musi-Co.exe"
foreach ($f in "musico", ".venv", "bin", "pyproject.toml", "Musi-Co.exe.new") { Must (!(Test-Path "$dir\$f")) "$f of the older version is still there" }
Must (Test-Path $song) "a song is gone"
Must (!(Test-Path $test)) "the test version is still there"
$open = (Get-ItemProperty "HKCU:\Software\Classes\MusiCo.Song\shell\open\command").'(default)'
Must ($open -eq "`"$dir\Musi-Co.exe`" `"%1`"") "songs open with $open"
Start-Process -Wait "$dir\Uninstall.exe" -ArgumentList "/S", "_?=$dir"
Must (!(Test-Path "$dir\Musi-Co.exe")) "it is still there"
Must (Test-Path $song) "uninstalling removed a song"
"the installer works"
