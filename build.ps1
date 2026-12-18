param([switch]$PackageOnly)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$compiler=@("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe","C:\Program Files (x86)\Inno Setup 6\ISCC.exe") | Where-Object {Test-Path $_} | Select-Object -First 1
if(!$compiler){throw 'Inno Setup 6 required'}
cargo test --locked --release
if($LASTEXITCODE){throw 'Tests failed'}
cargo build --locked --release
if($LASTEXITCODE){throw 'Build failed'}
New-Item -Force -ItemType Directory dist | Out-Null
Copy-Item target\release\rustmail.exe dist\RustMail.exe
$expected=(Get-FileHash dist\RustMail.exe).Hash
& $compiler /Q packaging\windows\RustMail.iss
if($LASTEXITCODE){throw 'Installer compilation failed'}
Get-FileHash dist\RustMail.exe,dist\RustMail-Setup.exe | ForEach-Object { $_.Hash+'  '+[IO.Path]::GetFileName($_.Path) } | Set-Content dist\SHA256SUMS.txt -Encoding ascii
if($PackageOnly){return}
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustMail.Desktop_is1'
$dir=(Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation
if(!$dir){$dir=Join-Path $env:LOCALAPPDATA 'RustMail'}
$app=Join-Path $dir 'RustMail.exe'
if(!(Test-Path -LiteralPath $app)){Write-Host 'No installed copy. Run dist\RustMail-Setup.exe for first install.';return}
if((Get-Item -LiteralPath $app).VersionInfo.ProductName -ne 'RustMail'){throw 'Unexpected application at install path'}
if((Get-Process -Name RustMail -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $app})){throw 'Close RustMail and run build.ps1 again. No running application was stopped.'}
if(!(Test-Path $key) -or (Get-FileHash -LiteralPath $app).Hash -ne $expected){
  $setup=Start-Process -FilePath "$PSScriptRoot\dist\RustMail-Setup.exe" -WindowStyle Hidden -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOCLOSEAPPLICATIONS',('/DIR="'+$dir.TrimEnd('\')+'"')) -PassThru -Wait
  if($setup.ExitCode){throw "Setup failed ($($setup.ExitCode))"}
}
if((Get-FileHash -LiteralPath $app).Hash -ne $expected){throw 'Installed binary differs from release'}
Write-Host "Verified RustMail $((Get-Item $app).VersionInfo.FileVersion) at $app SHA256 $expected"

