# Draws the Glowbar logo and saves it as logo.png and logo.ico next to this script.
# Run it again after changing a color or shape below.
param([string[]]$Light = @('#D4F542', '#1FD49A', '#0B8FEA'), [string]$Folder = $PSScriptRoot)
Add-Type -AssemblyName PresentationCore, PresentationFramework, WindowsBase, System.Xaml

# A glowing square (your desktop) behind a glass bar with three apps on it. Everything is drawn on a 256 x 256 grid.
function New-LogoDrawing([double]$pixels) {
    $small = $pixels -le 32
    $tiny = $pixels -le 24
    $edge = if ($small) { 16 } else { 7 }      # thicker outline so tiny sizes stay readable
    $haze = if ($small) { 0 } else { .7 }      # skip the outer glow at tiny sizes
    $apps = if ($tiny) { 0 } else { 1 }        # at 24 pixels and below the apps would only be noise
    [xml]$x = @"
<Canvas xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Width="256" Height="256" ClipToBounds="True">
  <Canvas.Resources>
    <LinearGradientBrush x:Key="Light" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" StartPoint="0,0" EndPoint="1,1">
      <GradientStop Color="$($Light[0])" Offset="0"/>
      <GradientStop Color="$($Light[1])" Offset=".5"/>
      <GradientStop Color="$($Light[2])" Offset="1"/>
    </LinearGradientBrush>
  </Canvas.Resources>

  <Rectangle Canvas.Left="28" Canvas.Top="28" Width="164" Height="164" RadiusX="49" RadiusY="49" Fill="{StaticResource Light}" Opacity="$haze">
    <Rectangle.Effect><BlurEffect Radius="44" RenderingBias="Quality"/></Rectangle.Effect>
  </Rectangle>
  <Rectangle Canvas.Left="28" Canvas.Top="28" Width="164" Height="164" RadiusX="49" RadiusY="49" Fill="{StaticResource Light}"/>

  <Canvas Width="256" Height="256">
    <Canvas.Clip><RectangleGeometry Rect="67,133,170,82" RadiusX="33" RadiusY="33"/></Canvas.Clip>
    <Rectangle Width="256" Height="256" Fill="#FF20262C"/>
    <Rectangle Canvas.Left="24" Canvas.Top="24" Width="172" Height="172" RadiusX="53" RadiusY="53" Fill="{StaticResource Light}">
      <Rectangle.Effect><BlurEffect Radius="40" RenderingBias="Quality"/></Rectangle.Effect>
    </Rectangle>
    <Rectangle Canvas.Left="64" Canvas.Top="130" Width="176" Height="88">
      <Rectangle.Fill>
        <LinearGradientBrush StartPoint=".35,0" EndPoint=".65,1">
          <GradientStop Color="#4DFFFFFF" Offset="0"/>
          <GradientStop Color="#1AFFFFFF" Offset="1"/>
        </LinearGradientBrush>
      </Rectangle.Fill>
    </Rectangle>
  </Canvas>
  <Rectangle Canvas.Left="64" Canvas.Top="130" Width="176" Height="88" RadiusX="36" RadiusY="36" StrokeThickness="$edge">
    <Rectangle.Stroke>
      <LinearGradientBrush StartPoint="0,0" EndPoint="1,1">
        <GradientStop Color="#FFFFFFFF" Offset="0"/>
        <GradientStop Color="#C8FFFFFF" Offset="1"/>
      </LinearGradientBrush>
    </Rectangle.Stroke>
  </Rectangle>
  <Canvas Opacity="$apps">
    <Rectangle Canvas.Left="86" Canvas.Top="160" Width="52" Height="28" RadiusX="10" RadiusY="10" Fill="White"/>
    <Rectangle Canvas.Left="150" Canvas.Top="160" Width="28" Height="28" RadiusX="10" RadiusY="10" Fill="White"/>
    <Rectangle Canvas.Left="190" Canvas.Top="160" Width="28" Height="28" RadiusX="10" RadiusY="10" Fill="White"/>
  </Canvas>
</Canvas>
"@
    [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $x))
}

function New-LogoBitmap([int]$pixels) {
    $box = New-Object Windows.Controls.Viewbox
    $box.Child = New-LogoDrawing $pixels
    $size = New-Object Windows.Size $pixels, $pixels
    $box.Measure($size); $box.Arrange((New-Object Windows.Rect $size)); $box.UpdateLayout()
    $bitmap = New-Object Windows.Media.Imaging.RenderTargetBitmap $pixels, $pixels, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($box)
    $bitmap
}

function New-LogoPng([int]$pixels) {
    $encoder = New-Object Windows.Media.Imaging.PngBitmapEncoder
    $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create((New-LogoBitmap $pixels)))
    $memory = New-Object IO.MemoryStream
    $encoder.Save($memory)
    , $memory.ToArray()
}

# Icon sizes below 256 are stored as plain pixels, bottom row first, which every program can read.
function New-LogoIconImage([int]$pixels) {
    $flat = New-Object Windows.Media.Imaging.FormatConvertedBitmap (New-LogoBitmap $pixels), ([Windows.Media.PixelFormats]::Bgra32), $null, 0
    $stride = $pixels * 4
    $data = New-Object byte[] ($stride * $pixels)
    $flat.CopyPixels($data, $stride, 0)
    $maskSize = [int]([math]::Ceiling($pixels / 32) * 4 * $pixels)
    $memory = New-Object IO.MemoryStream
    $writer = New-Object IO.BinaryWriter $memory
    $writer.Write([int]40); $writer.Write([int]$pixels); $writer.Write([int]($pixels * 2))
    $writer.Write([uint16]1); $writer.Write([uint16]32); $writer.Write([int]0)
    $writer.Write([int]($data.Length + $maskSize))
    foreach ($unused in 1..4) { $writer.Write([int]0) }
    for ($row = $pixels - 1; $row -ge 0; $row--) { $writer.Write($data, $row * $stride, $stride) }
    $writer.Write((New-Object byte[] $maskSize))
    , $memory.ToArray()
}

[IO.File]::WriteAllBytes("$Folder\logo.png", (New-LogoPng 1024))

# An .ico file is a small list followed by one picture per size.
$sizes = 16, 20, 24, 32, 48, 64, 128, 256
$pictures = foreach ($s in $sizes) { if ($s -lt 256) { , (New-LogoIconImage $s) } else { , (New-LogoPng $s) } }
$out = New-Object IO.MemoryStream
$w = New-Object IO.BinaryWriter $out
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $side = [byte]($sizes[$i] % 256)
    $w.Write($side); $w.Write($side); $w.Write([uint16]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$pictures[$i].Length); $w.Write([uint32]$offset)
    $offset += $pictures[$i].Length
}
foreach ($p in $pictures) { $w.Write([byte[]]$p) }
[IO.File]::WriteAllBytes("$Folder\logo.ico", $out.ToArray())
"Saved logo.png and logo.ico"
