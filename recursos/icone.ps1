# Desenha recursos/casa-pill.ico. Só é preciso rodar de novo se o desenho mudar.
Add-Type -AssemblyName System.Drawing
$casa = @(10,20, 10,14, 14,14, 14,20, 19,20, 19,12, 22,12, 12,3, 2,12, 5,12, 5,20)
$fotos = foreach ($n in 16, 24, 32, 48, 64, 256) {
    $b = New-Object Drawing.Bitmap $n, $n
    $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'
    $r = $n * 0.30; $f = New-Object Drawing.Drawing2D.GraphicsPath
    $m = $n - 1
    $f.AddArc(0, 0, 2*$r, 2*$r, 180, 90); $f.AddArc($m - 2*$r, 0, 2*$r, 2*$r, 270, 90)
    $f.AddArc($m - 2*$r, $m - 2*$r, 2*$r, 2*$r, 0, 90); $f.AddArc(0, $m - 2*$r, 2*$r, 2*$r, 90, 90); $f.CloseFigure()
    $g.FillPath((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 32, 34, 42))), $f)
    $k = $n * 0.70 / 24; $o = $n * 0.15
    $p = for ($i = 0; $i -lt $casa.Count; $i += 2) { New-Object Drawing.PointF ($o + $casa[$i] * $k), ($o + ($casa[$i+1] + 0.4) * $k) }
    $g.FillPolygon((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 242, 180, 92))), [Drawing.PointF[]]$p)
    $s = New-Object IO.MemoryStream; $b.Save($s, 'Png'); , @($n, $s.ToArray())
}
$s = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $s
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$fotos.Count)
$onde = 6 + 16 * $fotos.Count
foreach ($x in $fotos) {
    $w.Write([byte]($x[0] % 256)); $w.Write([byte]($x[0] % 256)); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$x[1].Length); $w.Write([uint32]$onde); $onde += $x[1].Length
}
foreach ($x in $fotos) { $w.Write([byte[]]$x[1]) }
[IO.File]::WriteAllBytes("$PSScriptRoot\casa-pill.ico", $s.ToArray())
