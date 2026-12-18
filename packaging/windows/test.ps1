$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot\..\.."
$compiler="$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
& $compiler /Q /DSmoke "/O$PWD\target" packaging\windows\RustMail.iss
if($LASTEXITCODE){throw 'Test installer build failed'}
$dir=Join-Path $PWD ('target\installer test '+[guid]::NewGuid())
New-Item -ItemType Directory $dir | Out-Null
$sample=Join-Path $dir accounts.bin
Set-Content $sample 'test-only'
$old=(Get-FileHash $sample).Hash
foreach($lang in 'en','vi'){
  $job=Start-Process -WindowStyle Hidden -FilePath "$PWD\target\RustMail-TestSetup.exe" -ArgumentList @('/VERYSILENT','/NORESTART','/SUPPRESSMSGBOXES',"/LANG=$lang",('/DIR="'+$dir+'"'),('/LOG="'+$dir+'\'+$lang+'.log"')) -PassThru -Wait
  if($job.ExitCode){throw "Test setup failed $($job.ExitCode)"}
  if((Get-FileHash "$dir\RustMail.exe").Hash -ne (Get-FileHash dist\RustMail.exe).Hash -or (Get-FileHash $sample).Hash -ne $old){throw 'Installed content mismatch'}
  Write-Host "Verified $lang install, account file unchanged"
  if($lang -eq 'en'){Add-Content -LiteralPath "$dir\RustMail.exe" 'test changed bytes'}
}
