$ErrorActionPreference='Stop'
$dest=$env:QUESTLENS_APP
$new=Join-Path $env:QL_STAGE 'QuestLens.exe'
$backup=$dest+'.bak'
$changed=$false
try {
 $proc=Get-Process -Id ([int]$env:QL_PID) -ErrorAction SilentlyContinue
 if ($proc -and !$proc.WaitForExit(30000)){throw 'App đang chạy.'}
 Start-Sleep -Milliseconds 900
 if ((Get-FileHash -LiteralPath $new -Algorithm SHA256).Hash -ne $env:QL_HASH){throw 'Tệp cập nhật đã thay đổi.'}
 [IO.File]::Replace($new,$dest,$backup)
 $changed=$true
 $p=Start-Process -FilePath $dest -WorkingDirectory ([IO.Path]::GetDirectoryName($dest)) -PassThru
 if ($p.WaitForExit(3500) -and $p.ExitCode -ne 0){throw 'Không mở được phiên bản mới.'}
} catch {
 $msg=$_.Exception.Message
 if ($changed){[IO.File]::Replace($backup,$dest,(Join-Path $env:QL_STAGE "failed.exe"))}
 if (!(Get-Process -Id ([int]$env:QL_PID) -ErrorAction SilentlyContinue)){Start-Process -FilePath $dest}
 Add-Type -AssemblyName System.Windows.Forms
 [void][Windows.Forms.MessageBox]::Show($msg,'QuestLens • Cập nhật thất bại')
} finally {Remove-Item -LiteralPath $env:QL_STAGE -Recurse -Force -ErrorAction SilentlyContinue}
