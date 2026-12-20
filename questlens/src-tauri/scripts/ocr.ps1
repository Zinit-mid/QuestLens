using namespace Windows.Graphics.Imaging
using namespace Windows.Media.Ocr
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
try{
$x=[Console]::In.ReadToEnd()
if($x -eq 'LENS:'){Start-Process 'https://lens.google.com/';[Console]::Write('OK');exit}
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null=[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
$null=[Windows.Media.Ocr.OcrResult,Windows.Foundation,ContentType=WindowsRuntime]
$null=[Windows.Graphics.Imaging.BitmapDecoder,Windows.Foundation,ContentType=WindowsRuntime]
$null=[Windows.Graphics.Imaging.SoftwareBitmap,Windows.Foundation,ContentType=WindowsRuntime]
$m=[System.WindowsRuntimeSystemExtensions].GetMethods().Where({$_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})[0]
function AwaitOp($a,[type]$t){
$b=$m.MakeGenericMethod($t).Invoke($null,@($a))
if(!$b.Wait(15000)){throw 'OCR timeout'}
$b.Result
}
$e=[OcrEngine]::TryCreateFromUserProfileLanguages()
if(!$e){$e=[OcrEngine]::TryCreateFromLanguage([OcrEngine]::AvailableRecognizerLanguages[0])}
$s=[IO.MemoryStream]::new([Convert]::FromBase64String($x))
$r=[System.IO.WindowsRuntimeStreamExtensions]::AsRandomAccessStream($s)
$d=AwaitOp ([BitmapDecoder]::CreateAsync($r)) ([BitmapDecoder])
$b=AwaitOp ($d.GetSoftwareBitmapAsync()) ([SoftwareBitmap])
$o=AwaitOp ($e.RecognizeAsync($b)) ([OcrResult])
foreach($l in $o.Lines){[Console]::WriteLine($l.Text)}
}catch{[Console]::Error.WriteLine($_.Exception.Message);exit 1}
