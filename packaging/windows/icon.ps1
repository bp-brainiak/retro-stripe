<#
.SYNOPSIS
  Draws assets/retro-stripe.ico: a little program group window. Run it only to change the icon.
#>
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing.Common
$Out = Join-Path $PSScriptRoot '..\..\assets\retro-stripe.ico'
$Images = foreach ($n in 16, 20, 24, 32, 48, 64, 256) {
  $bmp = [Drawing.Bitmap]::new($n, $n)
  $g = [Drawing.Graphics]::FromImage($bmp)
  $fill = { param($color, $x, $y, $w, $h)
    $b = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($color))
    $g.FillRectangle($b, [int]$x, [int]$y, [int]$w, [int]$h); $b.Dispose() }
  $line = [Math]::Max(1, [Math]::Floor($n / 32))
  $title = [Math]::Round($n * 0.22)
  & $fill '#000000' 0 0 $n $n
  & $fill '#FFFFFF' $line $line ($n - 2 * $line) ($n - 2 * $line)
  & $fill '#000080' $line $line ($n - 2 * $line) $title
  # Four programs, evenly spaced below the title.
  $top = $line + $title
  $cell = [Math]::Floor(($n - $top - $line) * 0.34)
  $gapX = ($n - 2 * $line - 2 * $cell) / 3
  $gapY = ($n - $top - $line - 2 * $cell) / 3
  $colors = '#D83B2A', '#F2B010', '#1E8E3E', '#1A6FD4'
  for ($i = 0; $i -lt 4; $i++) {
    $x = $line + $gapX + ($i % 2) * ($cell + $gapX)
    $y = $top + $gapY + [Math]::Floor($i / 2) * ($cell + $gapY)
    & $fill $colors[$i] ([Math]::Round($x)) ([Math]::Round($y)) $cell $cell
  }
  $g.Dispose()
  $s = [IO.MemoryStream]::new(); $bmp.Save($s, [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  @{ Size = $n; Png = $s.ToArray() }
}
# ICO with PNG entries, which Windows reads since Vista. Size 256 is written as 0.
$w = [IO.BinaryWriter]::new([IO.File]::Create($Out))
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$Images.Count)
$offset = 6 + 16 * $Images.Count
foreach ($i in $Images) {
  $dim = [byte]($i.Size % 256)
  $w.Write($dim); $w.Write($dim); $w.Write([uint16]0)
  $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$i.Png.Length); $w.Write([uint32]$offset)
  $offset += $i.Png.Length
}
foreach ($i in $Images) { $w.Write([byte[]]$i.Png) }
$w.Close()
