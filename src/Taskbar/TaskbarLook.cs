using System.Windows.Media;

namespace Glowbar;

public enum TaskbarStyle
{
    /// <summary>The way Windows draws it.</summary>
    Windows,
    Clear,
    Blur,
    Solid,
}

/// <summary>How the taskbar should look.</summary>
/// <param name="Tint">How much of the color to mix in, from 0 to 1. Solid always uses all of it.</param>
/// <param name="IsFloating">True for a bar with space around it and round corners.</param>
/// <param name="Gap">The space around a floating bar.</param>
/// <param name="Corner">How round a floating bar is.</param>
public sealed record TaskbarLook(TaskbarStyle Style, Color Color, double Tint, bool IsFloating = false, double Gap = 6, double Corner = 14)
{
    public const double LeastGap = 2, MostGap = 8, MostCorner = 20;

    public static readonly TaskbarLook Normal = new(TaskbarStyle.Windows, Color.FromRgb(0x1F, 0xD4, 0x9A), .3);

    /// <summary>How much of the color you see, with the style taken into account.</summary>
    public double Strength => Style == TaskbarStyle.Solid ? 1 : Tint;

    /// <summary>True if both give the same taskbar. Settings that don't matter for the style are ignored.</summary>
    public bool LooksLike(TaskbarLook other)
    {
        if (Style != other.Style) return false;
        if (Style == TaskbarStyle.Windows) return true;
        bool sameColor = ColorMath.ToByte(Strength) == ColorMath.ToByte(other.Strength) && (Color == other.Color || ColorMath.ToByte(Strength) == 0);
        bool sameShape = IsFloating == other.IsFloating
            && (!IsFloating || (Math.Round(Gap) == Math.Round(other.Gap) && Math.Round(Corner) == Math.Round(other.Corner)));
        return sameColor && sameShape;
    }
}

/// <summary>A finished look you can pick with one click. To add one, copy a line and change it.</summary>
public sealed record ReadyLook(string Name, TaskbarLook Look)
{
    public static readonly ReadyLook[] All =
    [
        Make("Crystal", TaskbarStyle.Clear, "#FFFFFF", 0),
        Make("Frost", TaskbarStyle.Blur, "#FFFFFF", .14, gap: 6, corner: 14),
        Make("Smoke", TaskbarStyle.Blur, "#000000", .55, gap: 6, corner: 14),
        Make("Ocean", TaskbarStyle.Blur, "#0060FF", .4, gap: 8, corner: 20),
        Make("Sunset", TaskbarStyle.Blur, "#FF4A1F", .4, gap: 8, corner: 20),
        Make("Mint", TaskbarStyle.Clear, "#1FD49A", .35, gap: 4, corner: 10),
    ];

    private static ReadyLook Make(string name, TaskbarStyle style, string color, double tint, double gap = 0, double corner = 0) =>
        new(name, gap > 0
            ? new TaskbarLook(style, (Color)ColorConverter.ConvertFromString(color), tint, true, gap, corner)
            : new TaskbarLook(style, (Color)ColorConverter.ConvertFromString(color), tint));
}

public static class ColorMath
{
    public static byte ToByte(double value) => (byte)Math.Round(Math.Clamp(value, 0, 1) * 255);

    /// <summary>Hue is 0 to 360. Strength and brightness are 0 to 1.</summary>
    public static Color FromHsv(double hue, double strength, double brightness)
    {
        hue = (hue % 360 + 360) % 360;
        byte Channel(double offset)
        {
            double k = (offset + hue / 60) % 6;
            return ToByte(brightness - brightness * strength * Math.Clamp(Math.Min(k, 4 - k), 0, 1));
        }
        return Color.FromRgb(Channel(5), Channel(3), Channel(1));
    }

    public static (double Hue, double Strength, double Brightness) ToHsv(Color c)
    {
        double max = Math.Max(c.R, Math.Max(c.G, c.B)), range = max - Math.Min(c.R, Math.Min(c.G, c.B));
        double hue = 0;
        if (range > 0)
        {
            hue = max == c.R ? (c.G - c.B) / range
                : max == c.G ? (c.B - c.R) / range + 2
                : (c.R - c.G) / range + 4;
            hue = (hue * 60 + 360) % 360;
        }
        return (hue, max == 0 ? 0 : range / max, max / 255);
    }
}
