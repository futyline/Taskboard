$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$taskboardRoot = Split-Path -Parent $PSScriptRoot
[xml]$taskboardSvg = Get-Content -LiteralPath (Join-Path $taskboardRoot 'assets\taskboard.svg') -Raw
$taskboardSizes = @(16, 24, 32, 48, 64, 128, 256)
$taskboardImages = [Collections.Generic.List[byte[]]]::new()
$taskboardCulture = [Globalization.CultureInfo]::InvariantCulture
foreach ($taskboardSize in $taskboardSizes) {
    $taskboardBitmap = [Drawing.Bitmap]::new($taskboardSize, $taskboardSize, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $taskboardGraphics = [Drawing.Graphics]::FromImage($taskboardBitmap)
    try {
        $taskboardGraphics.Clear([Drawing.Color]::Transparent)
        $taskboardGraphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $taskboardGraphics.ScaleTransform($taskboardSize / 256.0, $taskboardSize / 256.0)
        foreach ($taskboardRect in $taskboardSvg.svg.rect) {
            $taskboardX = if ($taskboardRect.x) { [float]::Parse($taskboardRect.x, $taskboardCulture) } else { 0 }
            $taskboardY = if ($taskboardRect.y) { [float]::Parse($taskboardRect.y, $taskboardCulture) } else { 0 }
            $taskboardWidth = [float]::Parse($taskboardRect.width, $taskboardCulture)
            $taskboardHeight = [float]::Parse($taskboardRect.height, $taskboardCulture)
            $taskboardRadius = [float]::Parse($taskboardRect.rx, $taskboardCulture)
            $taskboardDiameter = 2 * $taskboardRadius
            $taskboardPath = [Drawing.Drawing2D.GraphicsPath]::new()
            $taskboardBrush = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($taskboardRect.fill))
            try {
                $taskboardPath.AddArc($taskboardX, $taskboardY, $taskboardDiameter, $taskboardDiameter, 180, 90)
                $taskboardPath.AddArc($taskboardX + $taskboardWidth - $taskboardDiameter, $taskboardY, $taskboardDiameter, $taskboardDiameter, 270, 90)
                $taskboardPath.AddArc($taskboardX + $taskboardWidth - $taskboardDiameter, $taskboardY + $taskboardHeight - $taskboardDiameter, $taskboardDiameter, $taskboardDiameter, 0, 90)
                $taskboardPath.AddArc($taskboardX, $taskboardY + $taskboardHeight - $taskboardDiameter, $taskboardDiameter, $taskboardDiameter, 90, 90)
                $taskboardPath.CloseFigure()
                $taskboardGraphics.FillPath($taskboardBrush, $taskboardPath)
            } finally { $taskboardPath.Dispose(); $taskboardBrush.Dispose() }
        }
        $taskboardStream = [IO.MemoryStream]::new()
        try {
            $taskboardBitmap.Save($taskboardStream, [Drawing.Imaging.ImageFormat]::Png)
            $taskboardImages.Add($taskboardStream.ToArray())
        } finally { $taskboardStream.Dispose() }
    } finally { $taskboardGraphics.Dispose(); $taskboardBitmap.Dispose() }
}
$taskboardOutput = [IO.File]::Create((Join-Path $taskboardRoot 'assets\taskboard.ico'))
$taskboardWriter = [IO.BinaryWriter]::new($taskboardOutput)
try {
    $taskboardWriter.Write([uint16]0); $taskboardWriter.Write([uint16]1); $taskboardWriter.Write([uint16]$taskboardSizes.Count)
    $taskboardOffset = 6 + 16 * $taskboardSizes.Count
    for ($taskboardIndex = 0; $taskboardIndex -lt $taskboardSizes.Count; $taskboardIndex++) {
        $taskboardEdge = if ($taskboardSizes[$taskboardIndex] -eq 256) { 0 } else { $taskboardSizes[$taskboardIndex] }
        $taskboardWriter.Write([byte]$taskboardEdge); $taskboardWriter.Write([byte]$taskboardEdge)
        $taskboardWriter.Write([byte]0); $taskboardWriter.Write([byte]0)
        $taskboardWriter.Write([uint16]1); $taskboardWriter.Write([uint16]32)
        $taskboardWriter.Write([uint32]$taskboardImages[$taskboardIndex].Length); $taskboardWriter.Write([uint32]$taskboardOffset)
        $taskboardOffset += $taskboardImages[$taskboardIndex].Length
    }
    foreach ($taskboardImage in $taskboardImages) { $taskboardWriter.Write($taskboardImage) }
} finally { $taskboardWriter.Dispose() }
