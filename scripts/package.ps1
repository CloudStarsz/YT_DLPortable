param([switch]$RefreshDependencies)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$projectRoot = Split-Path -Parent $PSScriptRoot
$cacheRoot = Join-Path $projectRoot '.portable-cache'
$packageRoot = Join-Path $projectRoot 'dist\YT_DLPortable'
$binaryRoot = Join-Path $packageRoot 'bin'
New-Item -ItemType Directory -Force -Path $cacheRoot, $binaryRoot | Out-Null

function Get-DependencyFile([string]$Uri, [string]$Destination) {
    if ($RefreshDependencies -or !(Test-Path -LiteralPath $Destination)) {
        Write-Host "Baixando $Uri"
        $partial = "$Destination.partial"
        & curl.exe --fail --location --retry 3 --connect-timeout 30 --output $partial $Uri
        if ($LASTEXITCODE -ne 0) { throw "Falha ao baixar $Uri" }
        Move-Item -LiteralPath $partial -Destination $Destination -Force
    }
}

Get-DependencyFile 'https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe' (Join-Path $cacheRoot 'yt-dlp.exe')
Get-DependencyFile 'https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS' (Join-Path $cacheRoot 'yt-dlp.sha256')
$checksumLine = Get-Content -LiteralPath (Join-Path $cacheRoot 'yt-dlp.sha256') | Where-Object { $_ -match '\s+\*?yt-dlp\.exe$' } | Select-Object -First 1
if (!$checksumLine) { throw 'Checksum do yt-dlp nao encontrado.' }
$expectedHash = ($checksumLine -split '\s+')[0]
$actualHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $cacheRoot 'yt-dlp.exe')).Hash
if ($actualHash -ne $expectedHash) { throw 'Checksum do yt-dlp divergente. Execute novamente com -RefreshDependencies.' }

Get-DependencyFile 'https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip' (Join-Path $cacheRoot 'deno.zip')
Get-DependencyFile 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip' (Join-Path $cacheRoot 'ffmpeg.zip')
Expand-Archive -LiteralPath (Join-Path $cacheRoot 'deno.zip') -DestinationPath (Join-Path $cacheRoot 'deno') -Force
Expand-Archive -LiteralPath (Join-Path $cacheRoot 'ffmpeg.zip') -DestinationPath (Join-Path $cacheRoot 'ffmpeg') -Force
Copy-Item -LiteralPath (Join-Path $cacheRoot 'yt-dlp.exe') -Destination $binaryRoot -Force
Copy-Item -LiteralPath (Join-Path $cacheRoot 'deno\deno.exe') -Destination $binaryRoot -Force
foreach ($binary in @('ffmpeg.exe', 'ffprobe.exe')) {
    $source = Get-ChildItem -LiteralPath (Join-Path $cacheRoot 'ffmpeg') -Recurse -Filter $binary | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (!$source) { throw "$binary nao encontrado no pacote FFmpeg." }
    Copy-Item -LiteralPath $source.FullName -Destination $binaryRoot -Force
}

$licenseRoot = Join-Path $packageRoot 'licenses'
New-Item -ItemType Directory -Force -Path $licenseRoot | Out-Null
Get-DependencyFile 'https://raw.githubusercontent.com/yt-dlp/yt-dlp/master/LICENSE' (Join-Path $licenseRoot 'yt-dlp-LICENSE.txt')
Get-DependencyFile 'https://raw.githubusercontent.com/denoland/deno/main/LICENSE.md' (Join-Path $licenseRoot 'deno-LICENSE.md')
Get-ChildItem -LiteralPath (Join-Path $cacheRoot 'ffmpeg') -Recurse -File | Where-Object { $_.Name -match '^(LICENSE|COPYING|README)' } | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $licenseRoot "ffmpeg-$($_.Name)") -Force
}

Push-Location $projectRoot
try {
    & cargo --config net.offline=false build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Falha na compilacao Rust.' }
} finally { Pop-Location }
Copy-Item -LiteralPath (Join-Path $projectRoot 'target\release\yt-dl-portable.exe') -Destination (Join-Path $packageRoot 'YT_DLPortable.exe') -Force
Copy-Item -LiteralPath (Join-Path $projectRoot 'README.md') -Destination $packageRoot -Force
$manifest = foreach ($binary in Get-ChildItem -LiteralPath $binaryRoot -Filter '*.exe') {
    '{0}  bin/{1}' -f (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash, $binary.Name
}
$manifest | Set-Content -LiteralPath (Join-Path $packageRoot 'SHA256SUMS.txt') -Encoding UTF8
$zipPath = Join-Path $projectRoot 'dist\YT_DLPortable-windows-x64.zip'
# Include only distributable files; existing user downloads and cache stay out of the ZIP.
$distributionFiles = @('bin', 'licenses', 'YT_DLPortable.exe', 'README.md', 'SHA256SUMS.txt') | ForEach-Object { Join-Path $packageRoot $_ }
Compress-Archive -LiteralPath $distributionFiles -DestinationPath $zipPath -Force
Write-Host "Portable pronto: $packageRoot"
Write-Host "ZIP: $zipPath"
