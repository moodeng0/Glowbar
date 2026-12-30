using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;

namespace Glowbar;

/// <summary>
/// Your desktop background, for the pictures in the window. It never leaves this PC.
/// Shrinking and blurring it is slow, so that's done once for every size and then kept.
/// </summary>
public static class Wallpaper
{
    /// <summary>The bottom of the desktop at one size, sharp and as seen through frosted glass.</summary>
    public sealed record Piece(ImageSource Sharp, ImageSource Soft);

    // Shown if you use a plain color, or your picture can't be read.
    private const string Waves = "pack://application:,,,/Assets/waves.jpg";
    private const int MostPieces = 8;
    private const double Zoom = 1.25; // a little closer than your real desktop, so the taskbar stands out

    private static readonly Dictionary<(int, int), Piece> Pieces = [];
    private static BitmapSource? _picture;
    private static string? _path;
    private static DateTime _changed;

    /// <summary>Checks for a new wallpaper. Returns true if there's something new to draw.</summary>
    public static bool Refresh()
    {
        string path = FindPicture();
        try
        {
            var changed = path.Length > 0 ? File.GetLastWriteTimeUtc(path) : default;
            if (path == _path && changed == _changed) return false;
            (_path, _changed) = (path, changed);
            _picture = Load(path.Length > 0 ? path : Waves);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException or ArgumentException or COMException)
        {
            _picture = Load(Waves);
        }
        Pieces.Clear();
        return true;
    }

    public static Piece Fit(int width, int height)
    {
        if (Pieces.TryGetValue((width, height), out var known)) return known;
        if (_picture is null) Refresh();
        if (Pieces.Count >= MostPieces) Pieces.Clear();

        double scale = Math.Max((double)width / _picture!.PixelWidth, (double)height / _picture.PixelHeight) * Zoom;
        double w = _picture.PixelWidth * scale, h = _picture.PixelHeight * scale;
        var place = new Rect((width - w) / 2, height - h, w, h);
        // A bigger picture is behind more glass, so blur it more.
        var piece = new Piece(Paint(width, height, place, 0), Paint(width, height, place, Math.Max(10, height / 9.0)));
        return Pieces[(width, height)] = piece;
    }

    private static BitmapSource Paint(int width, int height, Rect place, double blur)
    {
        var visual = new DrawingVisual();
        RenderOptions.SetBitmapScalingMode(visual, BitmapScalingMode.HighQuality);
        if (blur > 0) visual.Effect = new BlurEffect { Radius = blur, RenderingBias = RenderingBias.Performance };
        using (var dc = visual.RenderOpen())
        {
            // Mirror a little below the edge, or the blur mixes in nothing there and turns dark.
            if (blur > 0)
            {
                dc.PushTransform(new ScaleTransform(1, -1, 0, height));
                dc.DrawImage(_picture, place);
                dc.Pop();
            }
            dc.DrawImage(_picture, place);
        }
        var target = new RenderTargetBitmap(width, height, 96, 96, PixelFormats.Pbgra32);
        target.Render(visual);
        target.Freeze();
        return target;
    }

    /// <summary>Empty if you use a plain color.</summary>
    private static string FindPicture()
    {
        var text = new StringBuilder(1024);
        SystemParametersInfo(GetWallpaper, text.Capacity, text, 0);
        string path = text.ToString();
        if (path.Length == 0 || File.Exists(path)) return path;

        // The original was moved or deleted. Windows keeps its own copy.
        string copy = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Windows\Themes\TranscodedWallpaper");
        return File.Exists(copy) ? copy : "";
    }

    private static BitmapImage Load(string path)
    {
        var picture = new BitmapImage();
        picture.BeginInit();
        picture.CacheOption = BitmapCacheOption.OnLoad; // read it now, so the file isn't kept open
        picture.CreateOptions = BitmapCreateOptions.IgnoreImageCache;
        picture.DecodePixelWidth = 1600;
        picture.UriSource = new Uri(path);
        picture.EndInit();
        picture.Freeze();
        return picture;
    }

    private const int GetWallpaper = 0x73;

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern bool SystemParametersInfo(int action, int size, StringBuilder text, int options);
}
