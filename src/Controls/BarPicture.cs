using System.Diagnostics;
using System.Globalization;
using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;

namespace Glowbar;

/// <summary>Draws the bottom of your desktop with a taskbar on it, in any look. The big one glides from look to look.</summary>
public sealed class BarPicture : FrameworkElement
{
    private const double BarHeight = 48, IconSpace = 40; // the real taskbar's sizes

    /// <summary>Everything about a look that can be halfway to another one.</summary>
    private readonly record struct Shape(double Red, double Green, double Blue, double Strength, double Blur, double Line, double Gap, double Corner)
    {
        public static Shape Of(TaskbarLook look)
        {
            bool isNormal = look.Style == TaskbarStyle.Windows;
            var color = isNormal ? Color.FromRgb(0x20, 0x20, 0x20) : look.Color;
            bool floats = look.IsFloating && !isNormal;
            return new Shape(color.R, color.G, color.B, isNormal ? .88 : look.Strength, look.Style is TaskbarStyle.Blur || isNormal ? 1 : 0,
                isNormal ? 1 : 0, floats ? look.Gap : 0, floats ? look.Corner : 0);
        }

        public Shape Toward(Shape to, double amount)
        {
            double Mix(double a, double b) => Math.Abs(b - a) < .002 ? b : a + (b - a) * amount;
            return new Shape(Mix(Red, to.Red), Mix(Green, to.Green), Mix(Blue, to.Blue), Mix(Strength, to.Strength),
                Mix(Blur, to.Blur), Mix(Line, to.Line), Mix(Gap, to.Gap), Mix(Corner, to.Corner));
        }
    }

    private readonly DispatcherTimer _settle;
    private readonly Stopwatch _clock = new();
    private TaskbarLook _look = TaskbarLook.Normal;
    private Shape _shown = Shape.Of(TaskbarLook.Normal);
    private Wallpaper.Piece? _desktop;
    private bool _isMoving;

    public BarPicture()
    {
        IsHitTestVisible = false;
        // While the window is being resized, stretch the picture we have. Make a new one when it stops.
        _settle = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(120) };
        _settle.Tick += (_, _) => { _settle.Stop(); NewWallpaper(); };
        SizeChanged += (_, _) => { if (_desktop is not null) { _settle.Stop(); _settle.Start(); } };
        Unloaded += (_, _) => Stop();
    }

    public TaskbarLook Look
    {
        get => _look;
        set
        {
            bool isSame = Shape.Of(_look) == Shape.Of(value);
            _look = value;
            if (isSame) return;
            if (IsBig && IsVisible && SystemParameters.ClientAreaAnimation) Start();
            else _shown = Shape.Of(value);
            InvalidateVisual();
        }
    }

    /// <summary>True for the big picture, with real icons and a clock. Buttons get a few dots.</summary>
    public bool IsBig { get; set; }

    public void NewWallpaper()
    {
        _desktop = null;
        InvalidateVisual();
    }

    // ---- Gliding. It only runs while something is moving. ----

    private void Start()
    {
        if (_isMoving) return;
        _isMoving = true;
        _clock.Restart();
        CompositionTarget.Rendering += Move;
    }

    private void Stop()
    {
        if (!_isMoving) return;
        _isMoving = false;
        CompositionTarget.Rendering -= Move;
    }

    private void Move(object? sender, EventArgs e)
    {
        double passed = _clock.Elapsed.TotalSeconds;
        if (passed < .006) return; // screens don't get smoother than this
        _clock.Restart();
        var goal = Shape.Of(_look);
        _shown = _shown.Toward(goal, 1 - Math.Exp(-passed * 16));
        if (_shown == goal) Stop();
        InvalidateVisual();
    }

    // ---- Drawing ----

    protected override void OnRender(DrawingContext dc)
    {
        var frame = new Rect(0, 0, ActualWidth, ActualHeight);
        if (frame.Width < 1 || frame.Height < 1) return;
        double dpi = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        _desktop ??= Wallpaper.Fit((int)Math.Ceiling(frame.Width * dpi), (int)Math.Ceiling(frame.Height * dpi));

        double round = IsBig ? 12 : 7;
        dc.PushClip(new RectangleGeometry(frame, round, round));
        dc.DrawImage(_desktop.Sharp, frame);

        // The buttons show the bar smaller, and higher up, so there's room for a name.
        double scale = IsBig ? 1 : .5;
        double top = IsBig ? frame.Height - BarHeight : 9;
        double gap = _shown.Gap * scale * (IsBig ? 1 : 1.6), inside = Math.Min(gap, (BarHeight - IconSpace) / 2 * scale);
        double lift = gap - inside;
        var bar = new Rect(gap, top + inside - lift, Math.Max(0, frame.Width - 2 * gap), BarHeight * scale - 2 * inside);
        DrawBar(dc, frame, bar, _shown.Corner * scale);

        var row = new Rect(0, top - lift, frame.Width, BarHeight * scale);
        if (IsBig) DrawApps(dc, row, dpi);
        else DrawDots(dc, row);

        if (!IsBig) dc.DrawRectangle(NameShade, null, frame);
        dc.Pop();
        dc.DrawRoundedRectangle(null, FrameLine, new Rect(.5, .5, frame.Width - 1, frame.Height - 1), round, round);
    }

    private void DrawBar(DrawingContext dc, Rect frame, Rect bar, double corner)
    {
        corner = Math.Min(corner, bar.Height / 2);
        if (_shown.Blur > 0)
        {
            dc.PushClip(new RectangleGeometry(bar, corner, corner));
            dc.PushOpacity(_shown.Blur);
            dc.DrawImage(_desktop!.Soft, frame);
            dc.Pop();
            dc.Pop();
        }
        var color = Color.FromArgb(ColorMath.ToByte(_shown.Strength), (byte)_shown.Red, (byte)_shown.Green, (byte)_shown.Blue);
        dc.DrawRoundedRectangle(new SolidColorBrush(color), null, bar, corner, corner);
        if (_shown.Line > 0)
            dc.DrawRectangle(new SolidColorBrush(Color.FromArgb((byte)(0x24 * _shown.Line), 255, 255, 255)), null, new Rect(bar.X, bar.Y, bar.Width, 1));

        // The light edge. The real one in helper.cpp has the same three steps.
        double edge = Math.Clamp(_shown.Gap / 2, 0, 1);
        if (edge <= 0 || bar.Width < 2) return;
        var light = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1), Opacity = edge };
        foreach (var (offset, alpha) in new[] { (0, .42), (.5, .12), (1, .20) })
            light.GradientStops.Add(new GradientStop(Color.FromArgb(ColorMath.ToByte(alpha), 255, 255, 255), offset));
        var line = bar;
        line.Inflate(-.5, -.5);
        dc.DrawRoundedRectangle(null, new Pen(light, 1), line, Math.Max(0, corner - .5), Math.Max(0, corner - .5));
    }

    private static void DrawDots(DrawingContext dc, Rect row)
    {
        const double size = 9, step = 15;
        const int count = 4;
        double x = row.X + (row.Width - (count - 1) * step - size) / 2, y = row.Y + (row.Height - size) / 2;
        for (int i = 0; i < count; i++)
            dc.DrawRoundedRectangle(Apps[i].Back, null, new Rect(x + i * step, y, size, size), 2.8, 2.8);
    }

    private static void DrawApps(DrawingContext dc, Rect row, double dpi)
    {
        const double size = 26, step = 44;
        double left = row.X + (row.Width - (Apps.Length - 1) * step - size) / 2, top = row.Y + 11;
        for (int i = 0; i < Apps.Length; i++)
        {
            var tile = new Rect(left + i * step, top, size, size);
            dc.DrawRoundedRectangle(Apps[i].Back, null, tile, 7, 7);
            dc.PushTransform(new MatrixTransform(16 / 24.0, 0, 0, 16 / 24.0, tile.X + 5, tile.Y + 5));
            dc.DrawGeometry(Brushes.White, null, Apps[i].Shape);
            dc.Pop();
            if (i == 2) dc.DrawRoundedRectangle(Brushes.White, null, new Rect(tile.X + 5, row.Y + 40, 16, 3), 1.5, 1.5);
        }

        if (row.Width < 480) return;
        var now = DateTime.Now;
        DrawText(dc, now.ToShortTimeString(), row.Right - 22, row.Y + 8, dpi);
        DrawText(dc, now.ToShortDateString(), row.Right - 22, row.Y + 24, dpi);
    }

    private static void DrawText(DrawingContext dc, string words, double right, double top, double dpi)
    {
        var text = new FormattedText(words, CultureInfo.CurrentCulture, FlowDirection.LeftToRight, Lettering, 12, Brushes.White, dpi);
        dc.DrawText(text, new Point(right - text.Width, top));
    }

    // ---- Made-up apps, no real brands ----

    private static readonly Typeface Lettering = new("Segoe UI Variable Text, Segoe UI");

    private static readonly (Brush Back, Geometry Shape)[] Apps =
    [
        App("#FFD75A", "#F59A16", "M2.5,6.6 A2,2 0 0 1 4.5,4.6 H8.8 L11,7 H19.5 A2,2 0 0 1 21.5,9 V17.6 A2,2 0 0 1 19.5,19.6 H4.5 A2,2 0 0 1 2.5,17.6 Z"),
        App("#7DF08A", "#17B26A", "M4.6,4 H19.4 A2.6,2.6 0 0 1 22,6.6 V14.4 A2.6,2.6 0 0 1 19.4,17 H12.4 L7,21.2 V17 H4.6 A2.6,2.6 0 0 1 2,14.4 V6.6 A2.6,2.6 0 0 1 4.6,4 Z"),
        App("#FF8A7A", "#EE2F6C", "M9,5.2 L20,3 V15.6 A3.3,3.3 0 1 1 17.6,12.43 V7.6 L11.4,8.9 V18 A3.3,3.3 0 1 1 9,14.83 Z"),
        App("#C79BFF", "#7A3CF0", "M4,3 L21,12 L4,21 Z"),
        App("#58E0C0", "#0F9F8C", "M1.8,19.4 L8.6,8.2 L13.6,16 L16,12.8 L22.2,19.6 Z M14.2,7 A2.6,2.6 0 1 1 19.4,7 A2.6,2.6 0 1 1 14.2,7 Z"),
        App("#7F9BFF", "#4A55E8", "M2.5,7.4 A2.2,2.2 0 0 1 4.7,5.2 H19.3 A2.2,2.2 0 0 1 21.5,7.4 L12,13.2 Z M2.5,9.8 L12,15.6 L21.5,9.8 V16.8 A2.2,2.2 0 0 1 19.3,19 H4.7 A2.2,2.2 0 0 1 2.5,16.8 Z"),
    ];

    private static (Brush, Geometry) App(string light, string dark, string shape)
    {
        var back = new LinearGradientBrush(Read(light), Read(dark), 70);
        back.Freeze();
        return (back, Geometry.Parse(shape));
    }

    // Darker at the bottom, so the name can be read on any wallpaper.
    private static readonly Brush NameShade = Freeze(new LinearGradientBrush(new GradientStopCollection
    {
        new(Color.FromArgb(0, 0, 0, 0), .5), new(Color.FromArgb(0xD0, 0, 0, 0), 1),
    }, 90));

    private static readonly Pen FrameLine = Freeze(new Pen(new SolidColorBrush(Color.FromArgb(0x30, 255, 255, 255)), 1));

    private static T Freeze<T>(T thing) where T : Freezable
    {
        thing.Freeze();
        return thing;
    }

    private static Color Read(string text) => (Color)ColorConverter.ConvertFromString(text);
}
