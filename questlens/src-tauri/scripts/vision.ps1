$ErrorActionPreference='Stop'
try {
 [Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
 [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
 [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
 Add-Type -AssemblyName System.Net.Http
 $req=ConvertFrom-Json -InputObject ([Console]::In.ReadToEnd())
 $handler=[Net.Http.HttpClientHandler]::new()
 $handler.AllowAutoRedirect=$false
 if ($req.provider -eq 'ollama'){$handler.UseProxy=$false}
 $client=[Net.Http.HttpClient]::new($handler)
 $client.Timeout=[TimeSpan]::FromSeconds(100)
 $client.MaxResponseContentBufferSize=8388608
 $h=$client.DefaultRequestHeaders
 switch ($req.provider){
 'claude' {$h.Add('x-api-key',[string]$req.key);$h.Add('anthropic-version','2023-06-01')}
 'gemini' {$h.Add('x-goog-api-key',[string]$req.key);$h.Add('Api-Revision','2026-05-20')}
 'ollama' {}
 default {$h.Authorization=[Net.Http.Headers.AuthenticationHeaderValue]::new('Bearer',[string]$req.key)}
 }
 $body=[Net.Http.StringContent]::new([string]$req.body,[Text.Encoding]::UTF8,'application/json')
 $res=$client.PostAsync([string]$req.url,$body).GetAwaiter().GetResult()
 if (!$res.IsSuccessStatusCode){
  $secs=60
  $retry=$res.Headers.RetryAfter
  if ($retry.Delta){$secs=[Math]::Ceiling($retry.Delta.TotalSeconds)}
  elseif ($retry.Date){$secs=[Math]::Ceiling(($retry.Date-[DateTimeOffset]::UtcNow).TotalSeconds)}
  [Console]::Error.Write(('{0}:{1}' -f ([int]$res.StatusCode),$secs));exit 1
 }
 [Console]::Write($res.Content.ReadAsStringAsync().GetAwaiter().GetResult())
} catch {[Console]::Error.Write('network');exit 1}
finally {if ($client){$client.Dispose()}}
