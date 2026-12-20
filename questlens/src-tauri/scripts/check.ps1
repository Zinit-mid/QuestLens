$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$stage=$null
try {
 [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
 $base='https://raw.githubusercontent.com/Zinit-mid/QuestLens/main/questlens'
 $m=Invoke-RestMethod -Uri "$base/update.json?t=$([DateTime]::UtcNow.Ticks)" -TimeoutSec 25
 $v=[string]$m.version
 if ($m.app -cne 'QuestLens' -or $v -notmatch '^[0-9]+\.[0-9]+\.[0-9]+$' -or $m.sha256 -notmatch '^[a-fA-F0-9]{64}$'){throw 'Thông tin cập nhật không hợp lệ.'}
 if ([version]$v -le [version]$env:QL_CURRENT){Write-Output 'current';exit 0}
 if (!$env:QL_WANT){Write-Output $v;exit 0}
 if ($env:QL_WANT -cne $v){throw 'Đã có bản khác. Hãy kiểm tra lại.'}
 $stage=Join-Path ([IO.Path]::GetDirectoryName($env:QL_EXE)) ('.questlens-'+[Guid]::NewGuid().ToString('N'))
 [void][IO.Directory]::CreateDirectory($stage)
 $zip=Join-Path $stage 'update.zip'
 Invoke-WebRequest -UseBasicParsing -Uri "$base/QuestLens-$v-Windows-x64.zip" -OutFile $zip -TimeoutSec 180
 if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $m.sha256){throw 'Mã SHA-256 không khớp.'}
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 $archive=[IO.Compression.ZipFile]::OpenRead($zip)
 $exe=Join-Path $stage 'QuestLens.exe'
 try {
   $entry=$archive.GetEntry('QuestLens.exe')
   if (!$entry -or $entry.Length -lt 100KB -or $entry.Length -gt 150MB){throw 'Gói thiếu QuestLens.exe hợp lệ.'}
   [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$exe)
 } finally {$archive.Dispose()}
 if ([Diagnostics.FileVersionInfo]::GetVersionInfo($exe).ProductVersion -ne $v){throw 'Sai phiên bản chương trình.'}
 Write-Output ($stage+'|'+(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash)
} catch {
 if ($stage){Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue}
 [Console]::Error.WriteLine($_.Exception.Message)
 exit 1
}
