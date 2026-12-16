# Đóng gói bản phát hành: docsift.exe + pdfium.dll + giấy phép -> một file zip, rồi chạy thử chính gói đó.
param(
    [Parameter(Mandatory)][string]$Pdfium,   # thư mục đã giải nén pdfium-win-x64.tgz
    [Parameter(Mandatory)][string]$Version,  # ví dụ v0.1.0
    [string]$Exe = "target\release\docsift.exe",
    [string]$Out = "target\dist"
)
$ErrorActionPreference = 'Stop'

$name = "docsift-$Version-windows-x64"
$stage = Join-Path $Out $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force "$stage\pdfium-licenses" | Out-Null

Copy-Item $Exe, "$Pdfium\bin\pdfium.dll", LICENSE, README.md $stage
Copy-Item "$Pdfium\LICENSE" "$stage\pdfium-licenses\"
if (Test-Path "$Pdfium\licenses") { Copy-Item -Recurse "$Pdfium\licenses\*" "$stage\pdfium-licenses\" }

# Chạy thử: một PDF tối giản, gọi `info` để chắc pdfium.dll trong gói nạp được.
$pdf = Join-Path ([IO.Path]::GetTempPath()) "docsift-smoke.pdf"
"%PDF-1.4`n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj`n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj`n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]>>endobj`ntrailer<</Root 1 0 R>>`n%%EOF" |
    Set-Content -Encoding ascii $pdf
$request = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = 'info'; arguments = @{ path = $pdf } } } | ConvertTo-Json -Depth 5 -Compress
$reply = $request | & "$stage\docsift.exe"
Remove-Item $pdf
if ($reply -notmatch '1 pages') { throw "Smoke test failed: $reply" }

Compress-Archive -Path "$stage\*" -DestinationPath "$Out\$name.zip" -Force
Write-Output "$Out\$name.zip"
