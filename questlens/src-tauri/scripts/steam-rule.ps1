$ErrorActionPreference='Stop'
$tag='SteamConnec.v2'
$ip='__IP__'
function Own { Get-DnsClientNrptRule | Where-Object { $_.Comment -eq $tag -and "$($_.Namespace)" -eq 'store.steampowered.com' } }
function Undo($id) {
 Own | Where-Object { !$id -or $_.Name -eq $id } | ForEach-Object { Remove-DnsClientNrptRule -Name $_.Name -Force }
 Clear-DnsClientCache
}
if(!$ip){Undo $null;exit 0}
if(Get-DnsClientNrptPolicy -Effective | Where-Object { $_.Namespace -match 'steampowered|^\.$' }){exit 8}
if(Own){exit 8}
$r=Add-DnsClientNrptRule -Namespace 'store.steampowered.com' -NameServers $ip -Comment $tag -PassThru
try {
 Clear-DnsClientCache
 Start-Sleep 2
 $body=& "$env:SystemRoot\System32\curl.exe" -q -fsS --noproxy "*" --max-time 10 https://store.steampowered.com/
 if($LASTEXITCODE -ne 0 -or !($body -match "store.steampowered.com") -or !($body -match 'store_nav|game_area|store_header|store_capsule')){exit 9}
 for($i=0;$i -lt 180;$i++){
 Start-Sleep 10
 if(!(Own | Where-Object {$_.Name -eq $r.Name})){break}
 }
} finally {Undo $r.Name}
