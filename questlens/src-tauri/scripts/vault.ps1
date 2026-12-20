$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Security
[Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$d=ConvertFrom-Json -InputObject ([Console]::In.ReadToEnd())
$b=[Convert]::FromBase64String($d.data)
$scope=[Security.Cryptography.DataProtectionScope]::CurrentUser
if($d.save){$out=[Security.Cryptography.ProtectedData]::Protect($b,$null,$scope)}
else{$out=[Security.Cryptography.ProtectedData]::Unprotect($b,$null,$scope)}
[Console]::Write([Convert]::ToBase64String($out))
