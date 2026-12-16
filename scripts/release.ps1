# Phát hành bản mới: sửa version, test, commit, push, gắn tag. GitHub Actions lo phần build và tạo Release.
#   .\scripts\release.cmd "Mô tả thay đổi"                 -> số cuối của version tự cộng 1
#   .\scripts\release.cmd "Mô tả thay đổi" -Version 0.2.0  -> tự chọn số
param(
    [string]$Message,
    [string]$Version
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

function Invoke-Step {
    $rest = $args[1..($args.Count - 1)]
    & $args[0] $rest
    if ($LASTEXITCODE -ne 0) { throw "Lệnh lỗi: $($args -join ' ')" }
}

$toml = Join-Path (Get-Location) 'Cargo.toml'
if (-not $Version) {
    if ([IO.File]::ReadAllText($toml) -notmatch '(?m)^version = "(\d+)\.(\d+)\.(\d+)"') { throw 'Không đọc được version trong Cargo.toml.' }
    $Version = "$($Matches[1]).$($Matches[2]).$([int]$Matches[3] + 1)"
}
$Version = $Version -replace '^v', ''
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version phải dạng 0.1.1, nhận được: $Version" }
$tag = "v$Version"
if (-not $Message) { $Message = "Phát hành $tag" }

if ((git branch --show-current) -ne 'main') { throw 'Chỉ phát hành từ nhánh main.' }
Invoke-Step git fetch --quiet --tags origin
if ([int](git rev-list --count 'HEAD..origin/main') -gt 0) { throw 'GitHub có commit mới hơn máy này. Chạy: git pull' }
if (git tag -l $tag) { throw "Tag $tag đã có. Chọn số khác." }

Write-Host "Sẽ phát hành $tag CÔNG KHAI, gồm các file đang thay đổi sau:"
git status --short
if ((Read-Host 'Tiếp tục? (y/n)') -ne 'y') { Write-Host 'Đã hủy, chưa đổi gì.'; exit }

$old = [IO.File]::ReadAllText($toml)
$oldLock = [IO.File]::ReadAllText("$toml/../Cargo.lock")
[IO.File]::WriteAllText($toml, ([regex]'(?m)^version = "[^"]*"').Replace($old, "version = `"$Version`"", 1))
try {
    Invoke-Step cargo test
} catch {
    [IO.File]::WriteAllText($toml, $old)
    [IO.File]::WriteAllText((Join-Path (Get-Location) 'Cargo.lock'), $oldLock)
    throw
}

Invoke-Step git add -A
# Không có gì để commit khi version đã đúng sẵn và cây sạch: chỉ cần gắn tag.
if (git status --porcelain) { Invoke-Step git commit --quiet -m $Message }
Invoke-Step git push origin main
Invoke-Step git tag -a $tag -m "docsift $tag"
Invoke-Step git push origin $tag

Write-Host "Đã đẩy $tag. Vài phút nữa Release sẽ có ở:"
Write-Host "https://github.com/HCodi24/docsift_mcp/releases/tag/$tag"
Write-Host 'Theo dõi: https://github.com/HCodi24/docsift_mcp/actions'
