using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;

namespace Glowbar;

/// <summary>A slider you can grab anywhere, that also says when you've let go.</summary>
public sealed class SmoothSlider : Slider
{
    /// <summary>Runs once the mouse button or arrow key is released.</summary>
    public event Action? Settled;

    protected override void OnPreviewMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        Focus();
        CaptureMouse();
        MoveTo(e.GetPosition(this).X);
        e.Handled = true;
    }

    protected override void OnPreviewMouseMove(MouseEventArgs e)
    {
        if (IsMouseCaptured) MoveTo(e.GetPosition(this).X);
    }

    protected override void OnPreviewMouseLeftButtonUp(MouseButtonEventArgs e) => ReleaseMouseCapture();

    protected override void OnLostMouseCapture(MouseEventArgs e) => Settled?.Invoke();

    protected override void OnKeyUp(KeyEventArgs e)
    {
        base.OnKeyUp(e);
        if (e.Key is Key.Left or Key.Right or Key.Up or Key.Down or Key.Home or Key.End or Key.PageUp or Key.PageDown)
            Settled?.Invoke();
    }

    private void MoveTo(double x)
    {
        const double knob = 14;
        double amount = Math.Clamp((x - knob / 2) / Math.Max(1, ActualWidth - knob), 0, 1);
        Value = Minimum + amount * (Maximum - Minimum);
    }
}

/// <summary>
/// A soft shadow around a rounded box. Put it behind the box, in the same place. It leaves the middle empty,
/// so see-through boxes don't turn dark.
/// </summary>
public sealed class SoftShadow : FrameworkElement
{
    private const double Corner = 6, Lower = 2.5;
    private const int Reach = 8;

    public SoftShadow()
    {
        IsHitTestVisible = false;
        CacheMode = new BitmapCache { SnapsToDevicePixels = true }; // it never changes, so draw it once and keep the picture
    }

    protected override void OnRender(DrawingContext dc)
    {
        var box = new Rect(0, 0, ActualWidth, ActualHeight);
        var around = box;
        around.Inflate(Reach + Lower, Reach + Lower);
        dc.PushClip(new CombinedGeometry(GeometryCombineMode.Exclude, new RectangleGeometry(around), new RectangleGeometry(box, Corner, Corner)));

        // Rings that get fainter the further out they are, a little lower than the box.
        box.Offset(0, Lower);
        dc.DrawRoundedRectangle(Shade(1), null, box, Corner, Corner);
        for (int i = 0; i < Reach; i++)
        {
            var ring = box;
            ring.Inflate(i + .5, i + .5);
            double left = 1 - (i + .5) / Reach;
            dc.DrawRoundedRectangle(null, new Pen(Shade(left * left), 1), ring, Corner + i, Corner + i);
        }
        dc.Pop();
    }

    private static SolidColorBrush Shade(double strength) => new(Color.FromArgb((byte)(150 * strength), 0, 0, 0));
}
