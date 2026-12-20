$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
$d=ConvertFrom-Json -InputObject ([Console]::In.ReadToEnd())
$q=[Uri]::EscapeDataString($d.q)
$uri='https://youtube.googleapis.com/youtube/v3/search?part=snippet&type=video&maxResults=12&q='+$q
$r=Invoke-WebRequest -UseBasicParsing -MaximumRedirection 0 -Uri $uri -TimeoutSec 18 -Headers @{'X-Goog-Api-Key'=$d.key}
[Console]::Write([Text.Encoding]::UTF8.GetString($r.RawContentStream.ToArray()))
