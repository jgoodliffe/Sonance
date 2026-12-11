using System.Numerics;
using System.Reflection;
using Microsoft.Graphics.Canvas.Text;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.UI;

namespace Sonance;

public enum SaveChoice { Save, DontSave, Cancel }

/// <summary>All dialogs (port of Dialogs.swift, the alerts and the About panel).</summary>
public static class Dialogs
{
    private static readonly SemaphoreSlim Gate = new(1, 1);
    public static bool IsOpen => Gate.CurrentCount == 0;

    private static AppModel Model => AppModel.Shared;

    /// <summary>Shows one dialog at a time (WinUI allows only one open ContentDialog).</summary>
    private static async Task<ContentDialogResult> ShowAsync(ContentDialog d, double maxWidth = 0)
    {
        await Gate.WaitAsync();
        try
        {
            d.XamlRoot = App.Main!.Content.XamlRoot;
            d.RequestedTheme = (App.Main.Content as FrameworkElement)?.ActualTheme ?? ElementTheme.Default;
            if (d.Style is null && Application.Current.Resources.TryGetValue("DefaultContentDialogStyle", out var style)) d.Style = style as Style;
            if (maxWidth > 0) d.Resources["ContentDialogMaxWidth"] = maxWidth;
            return await d.ShowAsync();
        }
        finally { Gate.Release(); }
    }

    public static async Task AlertAsync(string title, string message)
    {
        await ShowAsync(new ContentDialog
        {
            Title = title,
            Content = new ScrollViewer
            {
                Content = new TextBlock { Text = message, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true },
                MaxHeight = 420,
            },
            CloseButtonText = "OK",
            DefaultButton = ContentDialogButton.Close,
        });
    }

    public static async Task<SaveChoice> SaveChangesAsync()
    {
        var r = await ShowAsync(new ContentDialog
        {
            Title = "Save changes before closing?",
            Content = "If you don't save, your changes will be lost.",
            PrimaryButtonText = "Save",
            SecondaryButtonText = "Don't Save",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        });
        return r switch
        {
            ContentDialogResult.Primary => SaveChoice.Save,
            ContentDialogResult.Secondary => SaveChoice.DontSave,
            _ => SaveChoice.Cancel,
        };
    }

    /// <summary>Asks for the WAV encoding. Returns bits (16, 24, 32) or null if cancelled.</summary>
    public static async Task<int?> ExportOptionsAsync(string title, string? note)
    {
        int[] bits = [16, 24, 32];
        var combo = new ComboBox
        {
            Header = "Encoding",
            ItemsSource = new[] { "Signed 16-bit PCM", "Signed 24-bit PCM", "32-bit float" },
            SelectedIndex = Math.Max(0, Array.IndexOf(bits, Model.ExportBits)),
            MinWidth = 260,
        };
        var panel = new StackPanel { Spacing = 12 };
        panel.Children.Add(combo);
        if (note is not null) panel.Children.Add(new TextBlock { Text = note, TextWrapping = TextWrapping.Wrap, Opacity = 0.75 });
        var r = await ShowAsync(new ContentDialog
        {
            Title = title,
            Content = panel,
            PrimaryButtonText = "Continue…",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        });
        return r == ContentDialogResult.Primary ? bits[Math.Max(0, combo.SelectedIndex)] : null;
    }

    // MARK: Effect parameters (built from the engine's catalog)

    public static async Task EffectAsync(EffectSpec spec, Dictionary<string, double> values)
    {
        var rows = new StackPanel { Spacing = 14, MinWidth = 420 };
        var setters = new List<Action>(); // refresh controls after "Defaults"
        foreach (var p in spec.Params) rows.Children.Add(Row(p, values, setters));

        var defaults = new HyperlinkButton { Content = "Reset to defaults", Padding = new Thickness(0) };
        defaults.Click += (_, _) =>
        {
            foreach (var p in spec.Params) values[p.Key] = p.Default;
            setters.ForEach(s => s());
        };
        rows.Children.Add(defaults);

        var d = new ContentDialog
        {
            Title = spec.PlainName,
            Content = new ScrollViewer { Content = rows, MaxHeight = 520 },
            PrimaryButtonText = "Apply",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        };
        if (spec.Category == "effect")
        {
            d.SecondaryButtonText = "Preview";
            d.SecondaryButtonClick += (_, a) =>
            {
                a.Cancel = true; // keep the dialog open
                Model.PreviewEffect(spec, values);
            };
        }
        var r = await ShowAsync(d);
        if (Model.Playing) Model.Stop();
        if (r == ContentDialogResult.Primary) Model.ApplyEffect(spec, values);
    }

    private static FrameworkElement Row(ParamSpec p, Dictionary<string, double> values, List<Action> setters)
    {
        double V() => values.TryGetValue(p.Key, out var v) ? v : p.Default;
        switch (p.Kind)
        {
            case "choice":
            {
                var c = new ComboBox { Header = p.Label, ItemsSource = p.Choices, MinWidth = 220 };
                c.SelectedIndex = (int)V();
                c.SelectionChanged += (_, _) => values[p.Key] = Math.Max(0, c.SelectedIndex);
                setters.Add(() => c.SelectedIndex = (int)V());
                return c;
            }
            case "bool":
            {
                var t = new ToggleSwitch { Header = p.Label, IsOn = V() != 0 };
                t.Toggled += (_, _) => values[p.Key] = t.IsOn ? 1 : 0;
                setters.Add(() => t.IsOn = V() != 0);
                return t;
            }
            case "int":
            {
                var n = new NumberBox
                {
                    Header = p.Label, Minimum = p.Min, Maximum = p.Max, SmallChange = 1, LargeChange = 10,
                    Value = V(), SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline, MinWidth = 160,
                    ValidationMode = NumberBoxValidationMode.InvalidInputOverwritten,
                };
                n.ValueChanged += (_, e) => { if (!double.IsNaN(e.NewValue)) values[p.Key] = Math.Round(e.NewValue); };
                setters.Add(() => n.Value = V());
                return n;
            }
        }
        if (p.Key == "duration")
        {
            var tb = new TextBox { Header = p.Label, Text = Fmt.Time(V()), FontFamily = new FontFamily("Consolas"), MinWidth = 200 };
            void Commit()
            {
                if (Fmt.Parse(tb.Text) is double v) values[p.Key] = Math.Clamp(v, p.Min, p.Max);
                tb.Text = Fmt.Time(V());
            }
            tb.LostFocus += (_, _) => Commit();
            tb.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Enter) Commit(); };
            setters.Add(() => tb.Text = Fmt.Time(V()));
            return tb;
        }
        // Continuous value: slider + number box + unit.
        var grid = new Grid { ColumnSpacing = 8 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(110) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(36) });
        var slider = new Slider
        {
            Minimum = p.Min, Maximum = p.Max, Value = V(), StepFrequency = Math.Max(1e-6, (p.Max - p.Min) / 1000),
            VerticalAlignment = VerticalAlignment.Center, IsThumbToolTipEnabled = false,
        };
        var box = new NumberBox { Minimum = p.Min, Maximum = p.Max, Value = Math.Round(V(), 3), ValidationMode = NumberBoxValidationMode.InvalidInputOverwritten };
        var unit = new TextBlock { Text = p.Unit, VerticalAlignment = VerticalAlignment.Center, Opacity = 0.7 };
        bool syncing = false;
        slider.ValueChanged += (_, e) =>
        {
            if (syncing) return;
            syncing = true;
            values[p.Key] = e.NewValue;
            box.Value = Math.Round(e.NewValue, 3);
            syncing = false;
        };
        box.ValueChanged += (_, e) =>
        {
            if (syncing || double.IsNaN(e.NewValue)) return;
            syncing = true;
            values[p.Key] = e.NewValue;
            slider.Value = e.NewValue;
            syncing = false;
        };
        setters.Add(() => { syncing = true; slider.Value = V(); box.Value = Math.Round(V(), 3); syncing = false; });
        Grid.SetColumn(box, 1);
        Grid.SetColumn(unit, 2);
        grid.Children.Add(slider);
        grid.Children.Add(box);
        grid.Children.Add(unit);
        var outer = new StackPanel { Spacing = 4 };
        outer.Children.Add(new TextBlock { Text = p.Label });
        outer.Children.Add(grid);
        return outer;
    }

    // MARK: Plot Spectrum

    public static async Task SpectrumAsync()
    {
        SpectrumData? data = null;
        string? error = null;
        int size = 4096;
        Vector2? hover = null;
        var canvas = new CanvasControl { Width = 680, Height = 320 };

        void Load()
        {
            try { data = Model.Engine.Query<SpectrumData>("spectrum", new { size }); error = null; }
            catch (EngineException e) { data = null; error = e.Message; }
            canvas.Invalidate();
        }

        canvas.PointerMoved += (_, e) => { var p = e.GetCurrentPoint(canvas).Position; hover = new((float)p.X, (float)p.Y); canvas.Invalidate(); };
        canvas.PointerExited += (_, _) => { hover = null; canvas.Invalidate(); };
        canvas.Draw += (s, a) =>
        {
            var ds = a.DrawingSession;
            float W = (float)s.ActualWidth, H = (float)s.ActualHeight;
            var fg = Theme.Text(s);
            if (data is null)
            {
                ds.DrawText(error ?? "Analyzing…", W / 2, H / 2, fg, new CanvasTextFormat
                {
                    FontSize = 13, HorizontalAlignment = CanvasHorizontalAlignment.Center, VerticalAlignment = CanvasVerticalAlignment.Center,
                });
                return;
            }
            var d = data;
            double fMin = 20, fMax = d.Rate / 2.0;
            float dbMin = -100, dbMax = 0;
            float left = 44, bottom = 22, w = W - left - 6, h = H - bottom - 6;
            ds.FillRectangle(left, 6, w, h, Colors.White);
            float Xf(double f) => left + w * (float)(Math.Log10(f / fMin) / Math.Log10(fMax / fMin));
            float Yd(float db) => 6 + h * (dbMax - db) / (dbMax - dbMin);
            var grid = Color.FromArgb(70, 128, 128, 128);
            var right = new CanvasTextFormat { FontSize = 10, HorizontalAlignment = CanvasHorizontalAlignment.Right, VerticalAlignment = CanvasVerticalAlignment.Center };
            var center = new CanvasTextFormat { FontSize = 10, HorizontalAlignment = CanvasHorizontalAlignment.Center };
            for (float db = dbMin; db <= dbMax; db += 10)
            {
                ds.FillRectangle(left, Yd(db), w, 0.5f, grid);
                ds.DrawText($"{(int)db} dB", left - 4, Yd(db), fg, right);
            }
            foreach (var f in new double[] { 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000 })
            {
                if (f > fMax) continue;
                ds.FillRectangle(Xf(f), 6, 0.5f, h, grid);
                ds.DrawText(f >= 1000 ? $"{(int)(f / 1000)}k" : $"{(int)f}", Xf(f), H - 18, fg, center);
            }
            var pts = new List<Vector2>();
            for (int k = 1; k < d.Db.Count; k++)
            {
                double f = (double)k * d.Rate / d.Size;
                if (f < fMin) continue;
                pts.Add(new Vector2(Xf(f), Yd(Math.Clamp(d.Db[k], dbMin, dbMax))));
            }
            if (pts.Count > 1)
            {
                using var pb = new Microsoft.Graphics.Canvas.Geometry.CanvasPathBuilder(ds);
                pb.BeginFigure(pts[0].X, 6 + h);
                foreach (var pt in pts) pb.AddLine(pt);
                pb.AddLine(left + w, 6 + h);
                pb.EndFigure(Microsoft.Graphics.Canvas.Geometry.CanvasFigureLoop.Closed);
                using var geo = Microsoft.Graphics.Canvas.Geometry.CanvasGeometry.CreatePath(pb);
                ds.FillGeometry(geo, Theme.WithAlpha(Theme.WaveRms, 90));
                for (int i = 1; i < pts.Count; i++) ds.DrawLine(pts[i - 1], pts[i], Theme.Wave, 1);
            }
            if (hover is { } hp && hp.X > left && hp.X < left + w)
            {
                double f = fMin * Math.Pow(fMax / fMin, (hp.X - left) / w);
                int k = Math.Clamp((int)Math.Round(f / d.Rate * d.Size), 0, d.Db.Count - 1);
                ds.FillRectangle(hp.X, 6, 1, h, Color.FromArgb(150, 220, 0, 0));
                ds.DrawText($"{f:0} Hz   {d.Db[k]:0.0} dB", left + 8, 10, Colors.Black, new CanvasTextFormat { FontSize = 12, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold });
            }
        };

        int[] sizes = [256, 512, 1024, 2048, 4096, 8192, 16384, 32768, 65536];
        var sizeBox = new ComboBox { Header = "Size", ItemsSource = sizes, SelectedIndex = Array.IndexOf(sizes, size), MinWidth = 140 };
        sizeBox.SelectionChanged += (_, _) => { if (sizeBox.SelectedItem is int v) { size = v; Load(); } };
        var footer = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 16 };
        footer.Children.Add(sizeBox);
        footer.Children.Add(new TextBlock { Text = "Hann window, log frequency", VerticalAlignment = VerticalAlignment.Bottom, Opacity = 0.7, Margin = new Thickness(0, 0, 0, 6) });
        var panel = new StackPanel { Spacing = 12 };
        panel.Children.Add(canvas);
        panel.Children.Add(footer);
        Load();
        await ShowAsync(new ContentDialog
        {
            Title = "Frequency Analysis",
            Content = panel,
            CloseButtonText = "Close",
            DefaultButton = ContentDialogButton.Close,
        }, maxWidth: 800);
    }

    // MARK: Undo History

    public static async Task HistoryAsync()
    {
        var list = new ListView { Height = 320, MinWidth = 380, SelectionMode = ListViewSelectionMode.Single };
        bool loading = false;
        void Load()
        {
            loading = true;
            var h = Model.SafeQuery<HistoryData>("history");
            list.Items.Clear();
            if (h is not null)
            {
                for (int i = 0; i < h.Entries.Count; i++)
                    list.Items.Add(new TextBlock { Text = (i == h.Index ? "▶  " : "     ") + h.Entries[i], Opacity = i <= h.Index ? 1 : 0.5 });
                list.SelectedIndex = h.Index;
            }
            loading = false;
        }
        list.SelectionChanged += (_, _) =>
        {
            if (loading || list.SelectedIndex < 0) return;
            Model.Run("goto_history", new { index = list.SelectedIndex });
            Load();
        };
        Load();
        await ShowAsync(new ContentDialog
        {
            Title = "Undo History",
            Content = list,
            CloseButtonText = "OK",
            DefaultButton = ContentDialogButton.Close,
        });
    }

    // MARK: Rename track

    public static async Task RenameAsync(ulong id, string name)
    {
        var tb = new TextBox { Text = name, MinWidth = 300 };
        tb.Loaded += (_, _) => { tb.Focus(FocusState.Programmatic); tb.SelectAll(); };
        var r = await ShowAsync(new ContentDialog
        {
            Title = "Set Track Name",
            Content = tb,
            PrimaryButtonText = "OK",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        });
        if (r == ContentDialogResult.Primary) Model.SetTrack(id, new() { ["name"] = tb.Text });
    }

    // MARK: About

    public static string Version
    {
        get
        {
            var v = typeof(App).Assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion ?? "0.0.0";
            var plus = v.IndexOf('+');
            return plus > 0 ? v[..plus] : v;
        }
    }

    public static async Task AboutAsync()
    {
        var panel = new StackPanel { Spacing = 6, HorizontalAlignment = HorizontalAlignment.Center, MinWidth = 340 };
        panel.Children.Add(new Image
        {
            Source = new BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "Assets", "Sonance.png"))),
            Width = 96, Height = 96, Margin = new Thickness(0, 0, 0, 6),
        });
        panel.Children.Add(Centered(new TextBlock { Text = "Sonance", FontSize = 22, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold }));
        panel.Children.Add(Centered(new TextBlock { Text = $"Version {Version}", Opacity = 0.7 }));
        panel.Children.Add(Centered(new TextBlock
        {
            Text = "A free, open-source audio editor.\nWinUI 3 front end over the portable Rust engine, sonance-core.",
            TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 8, 0, 4),
        }));
        var links = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        links.Children.Add(new HyperlinkButton { Content = "Sonance on GitHub", NavigateUri = Links.Repo });
        links.Children.Add(new HyperlinkButton { Content = "GPL-3.0 licence", NavigateUri = Links.Licence });
        panel.Children.Add(links);
        panel.Children.Add(Centered(new TextBlock
        {
            Text = "© 2026 Sonance contributors. Free software under the GNU GPL v3 or later.\nNot affiliated with or endorsed by the makers of any other audio editor.",
            FontSize = 11, Opacity = 0.6, TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap,
        }));
        await ShowAsync(new ContentDialog { Title = "About Sonance", Content = panel, CloseButtonText = "OK", DefaultButton = ContentDialogButton.Close });
    }

    private static FrameworkElement Centered(FrameworkElement e)
    {
        e.HorizontalAlignment = HorizontalAlignment.Center;
        return e;
    }
}

public static class Links
{
    public static readonly Uri Repo = new("https://github.com/jgoodliffe/Sonance");
    public static readonly Uri Issues = new("https://github.com/jgoodliffe/Sonance/issues/new");
    public static readonly Uri Licence = new("https://www.gnu.org/licenses/gpl-3.0.html");
    public static readonly Uri Releases = new("https://github.com/jgoodliffe/Sonance/releases");

    public static void Open(Uri u) =>
        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(u.ToString()) { UseShellExecute = true });
}
