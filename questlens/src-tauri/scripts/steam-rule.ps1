$ErrorActionPreference='Stop'
$tags=@('SteamConnec.v2','QuestLens.Steam')
$tag='QuestLens.Steam'
$ip='__IP__'
$ip2='__IP2__'
$ip6='__IP6__'
$logPath='__LOG__'
$backupDir=Join-Path $env:ProgramData 'QuestLens'
$backupPath=Join-Path $backupDir 'steam-dns-backup.json'
$namespaces=@('.steampowered.com','steampowered.com','.steamcommunity.com','steamcommunity.com')

function Write-Result($text) {
 if ($logPath) {
  [IO.File]::WriteAllText($logPath, $text, (New-Object Text.UTF8Encoding($false)))
 }
}

function Reload-Dns {
 & "$env:SystemRoot\System32\sc.exe" control DnsCache paramchange *> $null
 Clear-DnsClientCache -ErrorAction SilentlyContinue
}

function Get-OwnNrpt {
 @(Get-DnsClientNrptRule -ErrorAction SilentlyContinue | Where-Object { $tags -contains $_.Comment })
}

function Remove-OwnNrpt {
 Get-OwnNrpt | ForEach-Object { Remove-DnsClientNrptRule -Name $_.Name -Force -ErrorAction SilentlyContinue }
 Reload-Dns
}

function Get-RegDns($guid, $family) {
 $key = if ($family -eq 6) { "HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces\$guid" } else { "HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\$guid" }
 $raw = (Get-ItemProperty -Path $key -Name NameServer -ErrorAction SilentlyContinue).NameServer
 if (!$raw) { return @() }
 return @($raw -split '[,;\s]+' | Where-Object { $_ })
}

function Restore-AdapterDns {
 if (!(Test-Path -LiteralPath $backupPath)) { return }
 $items = @(Get-Content -LiteralPath $backupPath -Raw -Encoding UTF8 | ConvertFrom-Json)
 foreach ($item in $items) {
  $idx = [int]$item.index
  try {
   Set-DnsClientServerAddress -InterfaceIndex $idx -ResetServerAddresses -ErrorAction Stop
   $v4 = @($item.v4 | Where-Object { $_ })
   $v6 = @($item.v6 | Where-Object { $_ })
   if ($v4.Count -gt 0) {
    Set-DnsClientServerAddress -InterfaceIndex $idx -ServerAddresses $v4 -ErrorAction SilentlyContinue
   }
   if ($v6.Count -gt 0) {
    Set-DnsClientServerAddress -InterfaceIndex $idx -ServerAddresses $v6 -ErrorAction SilentlyContinue
   }
  } catch {}
 }
 Remove-Item -LiteralPath $backupPath -Force -ErrorAction SilentlyContinue
 Clear-DnsClientCache -ErrorAction SilentlyContinue
}

function Undo-All {
 Remove-OwnNrpt
 Restore-AdapterDns
}

function Test-Store {
 try {
  $ips = @((Resolve-DnsName -Name 'store.steampowered.com' -ErrorAction Stop | Where-Object { $_.IPAddress }).IPAddress)
  if ($ips.Count -eq 0) { return @{ ok = $false; detail = 'DNS không trả IP cho store.steampowered.com' } }
  $bad = @($ips | Where-Object { $_ -eq '127.0.0.1' -or $_ -eq '::1' -or $_ -eq '0.0.0.0' -or $_ -eq '::' })
  if ($bad.Count -gt 0) { return @{ ok = $false; detail = ('DNS vẫn trả IP chặn: ' + ($ips -join ', ')) } }
 } catch {
  return @{ ok = $false; detail = ('Lỗi phân giải DNS: ' + $_.Exception.Message) }
 }
 $body = & "$env:SystemRoot\System32\curl.exe" -q -L --max-redirs 3 -fsS --noproxy "*" --connect-timeout 3 --max-time 5 https://store.steampowered.com/ 2>$null
 if ($LASTEXITCODE -eq 0 -and ($body -match 'store\.steampowered\.com') -and ($body -match 'store_nav|game_area|store_header|store_capsule')) {
  return @{ ok = $true; detail = 'OK' }
 }
 return @{ ok = $false; detail = ("curl thất bại (mã $LASTEXITCODE)") }
}

function Get-ActiveInterfaces {
 $indices = @()
 $indices += @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric, InterfaceMetric | Select-Object -ExpandProperty InterfaceIndex)
 $indices += @(Get-NetRoute -DestinationPrefix '::/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric, InterfaceMetric | Select-Object -ExpandProperty InterfaceIndex)
 $indices = @($indices | Select-Object -Unique)
 if ($indices.Count -eq 0) {
  $indices = @(Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' -and $_.InterfaceDescription -notmatch 'Loopback|VirtualBox|VMware|Hyper-V|WSL|Tailscale|WireGuard|ZeroTier' } | Select-Object -ExpandProperty ifIndex -Unique)
 }
 $active = @()
 foreach ($idx in $indices) {
  $ad = Get-NetAdapter -InterfaceIndex $idx -ErrorAction SilentlyContinue
  if ($ad -and $ad.Status -eq 'Up') { $active += $ad }
 }
 return @($active)
}

try {
 if (!$ip) {
  Undo-All
  Write-Result 'OK|undo|Đã khôi phục DNS về trạng thái ban đầu.'
  exit 0
 }

 Undo-All

 $nrptBlocked = @(Get-DnsClientNrptPolicy -Effective -ErrorAction SilentlyContinue | Where-Object { $_.Namespace -match 'steampowered|steamcommunity|^\.$' }).Count -gt 0
 $nrptCheck = @{ ok = $false; detail = 'Bỏ qua NRPT do máy đang có chính sách NRPT khác' }

 if (!$nrptBlocked) {
  try {
   foreach ($ns in $namespaces) {
    Add-DnsClientNrptRule -Namespace $ns -NameServers $ip -Comment $tag -ErrorAction Stop | Out-Null
   }
   Reload-Dns
   Start-Sleep -Milliseconds 350
   $nrptCheck = Test-Store
   if ($nrptCheck.ok) {
    Write-Result ("OK|nrpt|Đã áp dụng DNS $ip qua quy tắc Windows (NRPT) cho Steam.")
    exit 0
   }
  } catch {
   $nrptCheck = @{ ok = $false; detail = $_.Exception.Message }
  }
  Remove-OwnNrpt
 }

 $adapters = @(Get-ActiveInterfaces)
 if ($adapters.Count -eq 0) {
  Write-Result ('ERR|Không tìm thấy card mạng đang kết nối. ' + $nrptCheck.detail)
  exit 8
 }

 $backup = @()
 foreach ($ad in $adapters) {
  $backup += [PSCustomObject]@{
   index = [int]$ad.ifIndex
   guid  = [string]$ad.InterfaceGuid
   v4    = @(Get-RegDns $ad.InterfaceGuid 4)
   v6    = @(Get-RegDns $ad.InterfaceGuid 6)
  }
 }
 if (!(Test-Path -LiteralPath $backupDir)) {
  [void][IO.Directory]::CreateDirectory($backupDir)
 }
 [IO.File]::WriteAllText($backupPath, (ConvertTo-Json -InputObject @($backup) -Depth 4), (New-Object Text.UTF8Encoding($false)))

 $v4Servers = @($ip)
 if ($ip2) { $v4Servers += $ip2 }
 $v6Servers = @($ip6 -split ',' | Where-Object { $_ })
 $applied = 0
 foreach ($ad in $adapters) {
  $idx = [int]$ad.ifIndex
  try {
   Set-DnsClientServerAddress -InterfaceIndex $idx -ServerAddresses $v4Servers -ErrorAction Stop
   $applied++
  } catch {}
  $hasV6 = $null -ne (Get-NetIPInterface -InterfaceIndex $idx -AddressFamily IPv6 -ErrorAction SilentlyContinue)
  if ($hasV6) {
   $targetV6 = if ($v6Servers.Count -gt 0) { $v6Servers } else { @('2001:4860:4860::8888','2001:4860:4860::8844') }
   try {
    Set-DnsClientServerAddress -InterfaceIndex $idx -ServerAddresses $targetV6 -ErrorAction SilentlyContinue
   } catch {}
  }
 }

 if ($applied -eq 0) {
  Restore-AdapterDns
  Write-Result ('ERR|Không thể đặt DNS cho card mạng. ' + $nrptCheck.detail)
  exit 8
 }

 Clear-DnsClientCache -ErrorAction SilentlyContinue
 Start-Sleep -Milliseconds 400
 $adapterCheck = Test-Store
 if ($adapterCheck.ok) {
  Write-Result ("OK|adapter|Đã áp dụng DNS $ip (IPv4/IPv6) cho card mạng đang dùng.")
  exit 0
 }

 Restore-AdapterDns
 Write-Result ('ERR|Store vẫn chưa kết nối được sau khi đổi DNS (' + $adapterCheck.detail + '). Đã tự khôi phục DNS.')
 exit 9
} catch {
 $msg = $_.Exception.Message
 try { Undo-All } catch {}
 Write-Result ('ERR|' + $msg)
 exit 1
}
