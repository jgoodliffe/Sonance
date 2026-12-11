using Microsoft.UI;
using Microsoft.UI.Xaml;
using Windows.UI;

namespace Sonance;

/// <summary>Colours shared with the macOS app (MainView.swift Theme).</summary>
public static class Theme
{
    private static Color C(double r, double g, double b, double a = 1) =>
        Color.FromArgb((byte)(a * 255), (byte)(r * 255), (byte)(g * 255), (byte)(b * 255));

    public static Color WithAlpha(Color c, byte a) => Color.FromArgb(a, c.R, c.G, c.B);

    public static readonly Color LaneEmpty = C(0.74, 0.74, 0.77);
    public static readonly Color LaneEmptySelected = C(0.82, 0.82, 0.86);
    public static readonly Color ClipBg = C(0.90, 0.90, 0.94);
    public static readonly Color ClipBgSelected = Colors.White;
    public static readonly Color ClipHeader = C(0.62, 0.66, 0.86);
    public static readonly Color ClipHeaderSelected = C(0.42, 0.48, 0.82);
    public static readonly Color Wave = C(0.20, 0.22, 0.80);
    public static readonly Color WaveRms = C(0.42, 0.46, 0.95);
    public static readonly Color Playhead = C(0.10, 0.62, 0.24);
    public static readonly Color Cursor = Colors.Black;
    public static readonly Color LabelLane = C(0.80, 0.80, 0.83);
    public static readonly Color LabelLaneSelected = C(0.86, 0.86, 0.90);
    public static readonly Color LabelLine = C(0.25, 0.25, 0.30);
    public static readonly Color LabelTag = C(1.0, 1.0, 0.86);
    public static readonly Color LabelTagSelected = C(1.0, 0.92, 0.55);
    public static readonly Color Accent = C(0.36, 0.30, 0.85);

    public static bool IsDark(FrameworkElement e) => e.ActualTheme == ElementTheme.Dark;

    /// <summary>Track-panel background.</summary>
    public static Color Panel(FrameworkElement e) => IsDark(e) ? C(0.17, 0.17, 0.19) : C(0.95, 0.95, 0.96);
    public static Color PanelSelected(FrameworkElement e) => IsDark(e) ? C(0.22, 0.22, 0.32) : C(0.86, 0.87, 0.97);
    public static Color Text(FrameworkElement e) => IsDark(e) ? C(0.92, 0.92, 0.94) : C(0.10, 0.10, 0.12);
    public static Color Secondary(FrameworkElement e) => IsDark(e) ? C(0.62, 0.62, 0.66) : C(0.42, 0.42, 0.46);
    public static Color Separator => C(0, 0, 0, 0.35);

    /// <summary>A system theme brush by key. Some WinUI brushes live only in theme
    /// dictionaries and can't be fetched with the indexer, so fall back to a neutral tint.</summary>
    public static Microsoft.UI.Xaml.Media.Brush Brush(string key)
    {
        try
        {
            if (Application.Current.Resources.TryGetValue(key, out var v) && v is Microsoft.UI.Xaml.Media.Brush b) return b;
        }
        catch (Exception) { }
        return new Microsoft.UI.Xaml.Media.SolidColorBrush(Color.FromArgb(0x14, 0x80, 0x80, 0x80));
    }
}
