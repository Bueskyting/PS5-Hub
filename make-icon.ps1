# Draws icon.ico: the four controller shapes on console grey.
Add-Type -AssemblyName System.Drawing
$images = foreach ($size in 256, 64, 48, 32, 16) {
    $bitmap = [Drawing.Bitmap]::new($size, $size); $g = [Drawing.Graphics]::FromImage($bitmap); $g.SmoothingMode = 'AntiAlias'
    $s = $size / 32; $path = [Drawing.Drawing2D.GraphicsPath]::new(); $r = 14 * $s
    $path.AddArc(0, 0, $r, $r, 180, 90); $path.AddArc($size - $r, 0, $r, $r, 270, 90); $path.AddArc($size - $r, $size - $r, $r, $r, 0, 90); $path.AddArc(0, $size - $r, $r, $r, 90, 90); $path.CloseFigure()
    $g.FillPath([Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#2b2b31')), $path)
    function Pen($c) { $p = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml($c), 2.5 * $s); $p.LineJoin = 'Round'; $p.StartCap = 'Round'; $p.EndCap = 'Round'; $p }
    function P($x, $y) { [Drawing.PointF]::new($x * $s, $y * $s) }
    $g.DrawPolygon((Pen '#35c2a0'), [Drawing.PointF[]]((P 16 4), (P 20 11), (P 12 11)))
    $g.DrawEllipse((Pen '#f0616d'), 21.4 * $s, 12.4 * $s, 7.2 * $s, 7.2 * $s)
    $g.DrawLine((Pen '#7d9ff0'), (P 13 22), (P 19 28)); $g.DrawLine((Pen '#7d9ff0'), (P 19 22), (P 13 28))
    $g.DrawRectangle((Pen '#e58bbd'), 3.7 * $s, 12.7 * $s, 6.6 * $s, 6.6 * $s)
    $m = [IO.MemoryStream]::new(); $bitmap.Save($m, [Drawing.Imaging.ImageFormat]::Png); , @($size, $m.ToArray())
}
$out = [IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot\icon.ico"))
$out.Write([uint16]0); $out.Write([uint16]1); $out.Write([uint16]$images.Count); $at = 6 + 16 * $images.Count
foreach ($i in $images) { $d = [byte]($i[0] % 256); $out.Write($d); $out.Write($d); $out.Write([uint16]0); $out.Write([uint16]1); $out.Write([uint16]32); $out.Write([uint32]$i[1].Length); $out.Write([uint32]$at); $at += $i[1].Length }
foreach ($i in $images) { $out.Write([byte[]]$i[1]) }
$out.Close()
