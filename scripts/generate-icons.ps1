$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assetRoot = Join-Path (Split-Path -Parent $PSScriptRoot) 'assets'
New-Item -ItemType Directory -Force -Path $assetRoot | Out-Null

function New-IconImage([int]$Size, [string]$Kind) {
    $canvas = New-Object System.Drawing.Bitmap 1024, 1024
    $graphics = [System.Drawing.Graphics]::FromImage($canvas)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.ScaleTransform(4, 4)
    $graphics.Clear([System.Drawing.Color]::Transparent)
    $light = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#E5EDF5'))
    $dark = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#182126'))
    $accent = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#63DBBC'))
    $line = New-Object System.Drawing.Pen ([System.Drawing.ColorTranslator]::FromHtml('#A6B9C8')), 3
    $arrow = New-Object System.Drawing.Pen ([System.Drawing.ColorTranslator]::FromHtml('#102A23')), 13
    $arrow.StartCap = $arrow.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $arrow.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    if ($Kind -eq 'disc') {
        $graphics.FillEllipse($light, 16, 16, 214, 214)
        $graphics.DrawEllipse($line, 29, 29, 188, 188)
        $graphics.DrawEllipse($line, 84, 84, 104, 104)
        $graphics.FillEllipse($dark, 105, 105, 36, 36)
        $graphics.FillEllipse($accent, 139, 139, 108, 108)
        $graphics.DrawLine($arrow, 193, 159, 193, 208)
        $graphics.DrawLines($arrow, [System.Drawing.PointF[]]@(
            [System.Drawing.PointF]::new(174, 191),
            [System.Drawing.PointF]::new(193, 210),
            [System.Drawing.PointF]::new(212, 191)))
        $graphics.DrawLine($arrow, 173, 225, 213, 225)
    } elseif ($Kind -eq 'download') {
        $arrow.Color = [System.Drawing.Color]::White
        $graphics.DrawLine($arrow, 128, 32, 128, 160)
        $graphics.DrawLines($arrow, [System.Drawing.PointF[]]@(
            [System.Drawing.PointF]::new(82, 116),
            [System.Drawing.PointF]::new(128, 162),
            [System.Drawing.PointF]::new(174, 116)))
        $graphics.DrawLines($arrow, [System.Drawing.PointF[]]@(
            [System.Drawing.PointF]::new(48, 166),
            [System.Drawing.PointF]::new(48, 216),
            [System.Drawing.PointF]::new(208, 216),
            [System.Drawing.PointF]::new(208, 166)))
    } else {
        $line.Color = [System.Drawing.ColorTranslator]::FromHtml('#C8D3DD')
        $line.Width = 13
        $line.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $graphics.DrawPolygon($line, [System.Drawing.PointF[]]@(
            [System.Drawing.PointF]::new(28, 68),
            [System.Drawing.PointF]::new(100, 68),
            [System.Drawing.PointF]::new(122, 94),
            [System.Drawing.PointF]::new(226, 94),
            [System.Drawing.PointF]::new(210, 208),
            [System.Drawing.PointF]::new(28, 208)))
    }
    $image = New-Object System.Drawing.Bitmap $Size, $Size
    $resizer = [System.Drawing.Graphics]::FromImage($image)
    $resizer.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $resizer.DrawImage($canvas, 0, 0, $Size, $Size)
    $resizer.Dispose()
    $graphics.Dispose()
    $canvas.Dispose()
    $light.Dispose()
    $dark.Dispose()
    $accent.Dispose()
    $line.Dispose()
    $arrow.Dispose()
    return $image
}

foreach ($entry in @(@('disc', 'app-icon'), @('download', 'download'), @('folder', 'folder'))) {
    $image = New-IconImage 256 $entry[0]
    try { $image.Save((Join-Path $assetRoot "$($entry[1]).png"), [System.Drawing.Imaging.ImageFormat]::Png) }
    finally { $image.Dispose() }
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$payloads = foreach ($size in $sizes) {
    $image = New-IconImage $size 'disc'
    $stream = New-Object System.IO.MemoryStream
    try {
        $image.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
        ,$stream.ToArray()
    } finally {
        $image.Dispose()
        $stream.Dispose()
    }
}
$file = [System.IO.File]::Create((Join-Path $assetRoot 'app-icon.ico'))
$writer = New-Object System.IO.BinaryWriter $file
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($index = 0; $index -lt $sizes.Count; $index++) {
        $dimension = if ($sizes[$index] -eq 256) { 0 } else { $sizes[$index] }
        $writer.Write([byte]$dimension)
        $writer.Write([byte]$dimension)
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$payloads[$index].Length)
        $writer.Write([uint32]$offset)
        $offset += $payloads[$index].Length
    }
    foreach ($payload in $payloads) { $writer.Write([byte[]]$payload) }
} finally { $writer.Dispose() }
