using Microsoft.Graphics.Canvas.Brushes;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;
using Windows.UI;
using Windows.UI.Core;

namespace Sonance;

/// <summary>
/// The Sonance main window, built in code (port of MainView.swift, Toolbars.swift
/// and the menus in SonanceApp.swift).
/// </summary>
public sealed partial class MainWindow : Window
{
    private static AppModel M => AppModel.Shared;

    private readonly Grid _root = new();
    private readonly MenuBar _menu = new();
    private readonly Ruler _ruler = new();
    private readonly TracksView _tracks;
    private readonly ScrollViewer _scroll;
    private readonly ScrollBar _hscroll = new()
    {
        Orientation = Orientation.Horizontal, IndicatorMode = ScrollingIndicatorMode.MouseIndicator, Height = 14,
    };
    private readonly StackPanel _empty = new() { Spacing = 10, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, IsHitTestVisible = false };
    private readonly CanvasControl _meters = new() { Width = 300, Height = 30 };
    private readonly TextBlock _status = new() { FontSize = 12, Opacity = 0.75 };
    private readonly TextBlock _actualRate = new() { FontSize = 12, Opacity = 0.75 };
    private readonly TextBlock _position = new() { FontFamily = new FontFamily("Segoe UI Variable Display"), FontSize = 26, FontWeight = Microsoft.UI.Text.FontWeights.SemiLight, HorizontalAlignment = HorizontalAlignment.Center };
    private readonly TextBlock _positionCaption = new() { FontSize = 10, Opacity = 0.65, CharacterSpacing = 60, HorizontalAlignment = HorizontalAlignment.Center };
    private readonly TextBlock _selInfo = new() { FontSize = 11, FontFamily = new FontFamily("Segoe UI Variable Text"), VerticalAlignment = VerticalAlignment.Center, Opacity = 0.85 };
    private bool _countdown;
    private readonly ComboBox _rate = new() { MinWidth = 110 };
    private readonly ComboBox _selMode = new() { MinWidth = 230, FontSize = 12 };
    private readonly TextBox _selStart = TimeBox("Selection start");
    private readonly TextBox _selEnd = TimeBox("Selection end or length");

    private readonly Dictionary<(VirtualKey, VirtualKeyModifiers), (MenuFlyoutItem Item, Action Action)> _shortcuts = new();
    private readonly List<int> _rateItems = new(Rates);
    private MenuFlyoutItem _undo = null!, _redo = null!, _repeat = null!, _deleteLabel = null!, _playItem = null!, _recordItem = null!;
    private ToggleMenuFlyoutItem _loopItem = null!;
    private ToggleButton _loopButton = null!;
    private Button _undoButton = null!, _redoButton = null!;
    private bool _syncing, _closing;

    private static readonly int[] Rates = [8000, 11025, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 176400, 192000];

    public MainWindow()
    {
        Title = "Sonance";
        _tracks = new TracksView();
        _scroll = new ScrollViewer
        {
            Content = _tracks,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            HorizontalScrollMode = ScrollMode.Disabled,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
        };

        BuildMenus();
        BuildLayout();

        AppWindow.SetIcon(System.IO.Path.Combine(AppContext.BaseDirectory, "Assets", "Sonance.ico"));
        // 1280×800, or less on small screens, centred in the work area.
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        int w = Math.Min(1280, area.Width), h = Math.Min(800, area.Height);
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(area.X + (area.Width - w) / 2, area.Y + (area.Height - h) / 2, w, h));
        if (AppWindow.Presenter is OverlappedPresenter op)
        {
            op.PreferredMinimumWidth = 900;
            op.PreferredMinimumHeight = 520;
        }
        AppWindow.Closing += OnClosing;

        M.StateChanged += Sync;
        M.ViewChanged += OnView;
        M.AlertRequested += (t, m) => _ = Dialogs.AlertAsync(t, m);
        Sync();
    }

    // MARK: Layout

    private void BuildLayout()
    {
        foreach (var h in new[] { GridLength.Auto, GridLength.Auto, GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto, GridLength.Auto, GridLength.Auto })
            _root.RowDefinitions.Add(new RowDefinition { Height = h });
        _root.Background = Theme.Brush("ApplicationPageBackgroundThemeBrush");
        _root.AllowDrop = true;
        _root.DragOver += (_, e) => { if (e.DataView.Contains(StandardDataFormats.StorageItems)) e.AcceptedOperation = DataPackageOperation.Copy; };
        _root.Drop += async (_, e) =>
        {
            if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
            var items = await e.DataView.GetStorageItemsAsync();
            await M.OpenPathsAsync(items.Select(i => i.Path).Where(p => !string.IsNullOrEmpty(p)).ToList());
        };
        _root.PreviewKeyDown += OnKey;

        Add(_menu, 0);
        Add(BuildToolbar(), 1);

        // Ruler row
        var rulerRow = new Grid();
        rulerRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(AppModel.TcpWidth + AppModel.VRulerWidth) });
        rulerRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var corner = new Border { Child = new TextBlock { Text = "Timeline", FontSize = 11, Opacity = 0.65, Margin = new Thickness(8, 6, 0, 0) } };
        corner.Background = Theme.Brush("LayerFillColorDefaultBrush");
        rulerRow.Children.Add(corner);
        Grid.SetColumn(_ruler, 1);
        rulerRow.Children.Add(_ruler);
        Add(rulerRow, 2);

        // Tracks + empty state
        var tracksCell = new Grid();
        tracksCell.Children.Add(_scroll);
        _empty.Children.Add(new Image
        {
            Source = new BitmapImage(new Uri(System.IO.Path.Combine(AppContext.BaseDirectory, "Assets", "Sonance.png"))),
            Width = 72, Height = 72, Opacity = 0.9,
        });
        _empty.Children.Add(new TextBlock { Text = "Drop audio files here, choose File ▸ Import Audio…, or press R to record.", Opacity = 0.7 });
        tracksCell.Children.Add(_empty);
        Add(tracksCell, 3);
        _tracks.PointerWheelChanged += OnWheel;

        _hscroll.Margin = new Thickness(AppModel.TcpWidth + AppModel.VRulerWidth, 0, 0, 0);
        _hscroll.Scroll += (_, e) => { if (!_syncing) M.HOffset = e.NewValue; };
        Add(_hscroll, 4);

        Add(BuildSelectionBar(), 5);

        var status = new Grid { Padding = new Thickness(10, 3, 10, 4) };
        status.Background = Theme.Brush("LayerFillColorDefaultBrush");
        status.Children.Add(_status);
        _actualRate.HorizontalAlignment = HorizontalAlignment.Right;
        status.Children.Add(_actualRate);
        Add(status, 6);

        Content = _root;
    }

    private void Add(FrameworkElement e, int row)
    {
        Grid.SetRow(e, row);
        _root.Children.Add(e);
    }

    private static FontIcon Icon(string glyph, double size = 14) => new() { Glyph = glyph, FontSize = size };

    private FrameworkElement BuildToolbar()
    {
        var bar = new Grid { Padding = new Thickness(10, 6, 10, 6), ColumnSpacing = 14 };
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var left = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 14 };

        Button Tb(UIElement content, string tip, Action a, double w = 38)
        {
            var b = new Button { Content = content, Width = w, Height = 34, Padding = new Thickness(0) };
            b.Click += (_, _) => a();
            ToolTipService.SetToolTip(b, tip);
            AutomationProperties.SetName(b, tip.Split(" (")[0]);
            return b;
        }
        StackPanel Group(params UIElement[] items)
        {
            var g = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 3 };
            foreach (var i in items) g.Children.Add(i);
            return g;
        }

        var playIcon = Icon("");
        playIcon.Foreground = new SolidColorBrush(Color.FromArgb(255, 30, 160, 70));
        _loopButton = new ToggleButton { Content = Icon(""), Width = 38, Height = 34, Padding = new Thickness(0) };
        _loopButton.Click += (_, _) => M.Loop = _loopButton.IsChecked == true;
        ToolTipService.SetToolTip(_loopButton, "Enable Looping (L)");
        AutomationProperties.SetName(_loopButton, "Enable Looping");
        left.Children.Add(Group(
            Tb(Icon(""), "Pause (P)", M.Pause),
            Tb(playIcon, "Play (Space) / Loop Play (Shift+Space)", () => M.TogglePlay()),
            Tb(Icon(""), "Stop", M.Stop),
            Tb(Icon(""), "Skip to Start (Home)", M.SkipToStart),
            Tb(Icon(""), "Skip to End (End)", M.SkipToEnd),
            Tb(new Ellipse { Width = 13, Height = 13, Fill = new SolidColorBrush(Color.FromArgb(255, 220, 40, 40)) }, "Record (R)", M.Record),
            _loopButton));
        var editGroup = Group(
            Tb(Icon(""), "Cut (Ctrl+X)", () => M.Edit("cut"), 34),
            Tb(Icon(""), "Copy (Ctrl+C)", () => M.Edit("copy"), 34),
            Tb(Icon(""), "Paste (Ctrl+V)", () => M.Edit("paste"), 34),
            Tb(Icon(""), "Trim audio outside selection (Ctrl+T)", () => M.Edit("trim"), 34),
            Tb(Icon(""), "Silence audio selection (Ctrl+L)", () => M.Edit("silence"), 34));
        left.Children.Add(editGroup);
        _undoButton = Tb(Icon(""), "Undo (Ctrl+Z)", M.Undo, 34);
        _redoButton = Tb(Icon(""), "Redo (Ctrl+Shift+Z)", M.Redo, 34);
        left.Children.Add(Group(_undoButton, _redoButton));
        var zoomGroup = Group(
            Tb(Icon(""), "Zoom In (Ctrl+1)", M.ZoomIn, 34),
            Tb(Icon(""), "Zoom Out (Ctrl+3)", M.ZoomOut, 34),
            Tb(Icon(""), "Fit selection to width (Ctrl+E)", M.ZoomSelection, 34),
            Tb(Icon(""), "Fit project to width (Ctrl+F)", M.ZoomFit, 34));
        left.Children.Add(zoomGroup);
        // On small screens, drop the groups that have menu and keyboard equivalents
        // so the time display never covers buttons.
        bar.SizeChanged += (_, e) =>
        {
            bool wide = e.NewSize.Width >= 1420;
            zoomGroup.Visibility = wide ? Visibility.Visible : Visibility.Collapsed;
            editGroup.Visibility = e.NewSize.Width >= 1150 ? Visibility.Visible : Visibility.Collapsed;
            _meters.Width = wide ? 300 : 180;
        };
        bar.Children.Add(left);

        // Large time display: click to switch between position and time remaining.
        var lcd = new StackPanel { Spacing = -2 };
        lcd.Children.Add(_position);
        lcd.Children.Add(_positionCaption);
        var lcdRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 14 };
        lcdRow.Children.Add(lcd);
        lcdRow.Children.Add(new Border { Width = 1, Height = 30, Background = Theme.Brush("DividerStrokeColorDefaultBrush") });
        lcdRow.Children.Add(_selInfo);
        var lcdButton = new Button
        {
            Content = lcdRow, Padding = new Thickness(14, 2, 14, 4), CornerRadius = new CornerRadius(8),
            VerticalAlignment = VerticalAlignment.Center,
        };
        lcdButton.Click += (_, _) => { _countdown = !_countdown; Sync(); };
        ToolTipService.SetToolTip(lcdButton, "Click to switch between position and time remaining");
        AutomationProperties.SetName(lcdButton, "Time display");
        Grid.SetColumn(lcdButton, 1);
        bar.Children.Add(lcdButton);

        _meters.Draw += DrawMeters;
        _meters.VerticalAlignment = VerticalAlignment.Center;
        AutomationProperties.SetName(_meters, "Recording and playback meters");
        Grid.SetColumn(_meters, 2);
        bar.Children.Add(_meters);
        return bar;
    }

    private static float Frac(float v) => v <= 0 ? 0 : Math.Clamp((float)((20 * Math.Log10(v) + 60) / 60), 0, 1);

    private void DrawMeters(CanvasControl s, CanvasDrawEventArgs a)
    {
        var ds = a.DrawingSession;
        float W = (float)s.ActualWidth;
        var fg = Theme.Secondary(s);
        string[] names = ["Rec", "Play"];
        int[][] chans = [[2, 3], [0, 1]];
        float left = 30, w = W - left;
        using var grad = new CanvasLinearGradientBrush(ds,
        [
            new Microsoft.Graphics.Canvas.Brushes.CanvasGradientStop { Position = 0, Color = Color.FromArgb(255, 40, 190, 70) },
            new Microsoft.Graphics.Canvas.Brushes.CanvasGradientStop { Position = 0.8f, Color = Color.FromArgb(255, 235, 205, 40) },
            new Microsoft.Graphics.Canvas.Brushes.CanvasGradientStop { Position = 1, Color = Color.FromArgb(255, 225, 40, 40) },
        ])
        { StartPoint = new(left, 0), EndPoint = new(W, 0) };
        for (int row = 0; row < 2; row++)
        {
            float y = row * 15 + 1;
            ds.DrawText(names[row], 0, y - 1, fg, Fonts.Small);
            for (int c = 0; c < 2; c++)
            {
                float yy = y + c * 6.5f, hh = 5.5f;
                int i = chans[row][c];
                ds.FillRectangle(left, yy, w, hh, Color.FromArgb(36, 128, 128, 128));
                ds.FillRectangle(left, yy, w * Frac(M.Meters[i]), hh, grad);
                float hx = w * Frac(M.MeterHold[i]);
                if (hx > 1) ds.FillRectangle(left + hx - 1, yy, 2, hh, M.MeterHold[i] >= 0.999f ? Colors.Red : fg);
            }
        }
    }

    private static TextBox TimeBox(string name)
    {
        var t = new TextBox { FontFamily = new FontFamily("Consolas"), Width = 175, FontSize = 13 };
        AutomationProperties.SetName(t, name);
        return t;
    }

    private FrameworkElement BuildSelectionBar()
    {
        var bar = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 18, Padding = new Thickness(10, 6, 10, 6) };
        StackPanel Labeled(string label, FrameworkElement child)
        {
            var p = new StackPanel { Spacing = 2 };
            p.Children.Add(new TextBlock { Text = label, FontSize = 11, Opacity = 0.65 });
            p.Children.Add(child);
            return p;
        }

        _rate.ItemsSource = _rateItems.Select(r => r.ToString()).ToList();
        _rate.SelectionChanged += (_, _) =>
        {
            if (_syncing || _rate.SelectedIndex < 0) return;
            int r = _rateItems[_rate.SelectedIndex];
            if (r == M.State.Rate) return;
            M.Run("set_rate", new { rate = r });
        };
        AutomationProperties.SetName(_rate, "Project rate");
        bar.Children.Add(Labeled("Project Rate (Hz)", _rate));

        _selMode.Items.Add("Start and End of Selection");
        _selMode.Items.Add("Start and Length of Selection");
        _selMode.SelectedIndex = 0;
        _selMode.SelectionChanged += (_, _) => Sync();
        var times = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        times.Children.Add(_selStart);
        times.Children.Add(_selEnd);
        var selPanel = new StackPanel { Spacing = 3 };
        selPanel.Children.Add(_selMode);
        selPanel.Children.Add(times);
        bar.Children.Add(selPanel);
        WireTime(_selStart, v =>
        {
            var s = M.State;
            var len = s.Sel1 - s.Sel0;
            M.SetSelection(v, ShowLength ? v + len : Math.Max(v, s.Sel1));
        });
        WireTime(_selEnd, v =>
        {
            var s = M.State;
            M.SetSelection(s.Sel0, ShowLength ? s.Sel0 + v : v);
        });

        return bar;
    }

    private bool ShowLength => _selMode.SelectedIndex == 1;

    private static string Lcd(double t)
    {
        long ms = (long)Math.Round(Math.Max(0, t) * 1000);
        return $"{ms / 3_600_000:00}:{ms / 60_000 % 60:00}:{ms / 1000 % 60:00}.{ms % 1000:000}";
    }

    private void WireTime(TextBox box, Action<double> commit)
    {
        void Commit()
        {
            if (Fmt.Parse(box.Text) is double v) commit(v);
            Sync();
        }
        box.KeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Enter) { Commit(); _tracks.Focus(FocusState.Programmatic); e.Handled = true; }
            else if (e.Key == VirtualKey.Escape) { Sync(); _tracks.Focus(FocusState.Programmatic); e.Handled = true; }
        };
        box.LostFocus += (_, _) => Commit();
    }

    // MARK: Menus

    private MenuFlyoutItem Item(IList<MenuFlyoutItemBase> into, string text, Action action, VirtualKey key = VirtualKey.None,
        VirtualKeyModifiers mods = VirtualKeyModifiers.None, string? keyText = null)
    {
        var i = new MenuFlyoutItem { Text = text };
        i.Click += (_, _) => action();
        if (key != VirtualKey.None)
        {
            _shortcuts[(key, mods)] = (i, action);
            i.KeyboardAcceleratorTextOverride = keyText ?? KeyText(key, mods);
        }
        else if (keyText is not null) i.KeyboardAcceleratorTextOverride = keyText;
        into.Add(i);
        return i;
    }

    private static string KeyText(VirtualKey key, VirtualKeyModifiers mods)
    {
        var parts = new List<string>();
        if (mods.HasFlag(VirtualKeyModifiers.Control)) parts.Add("Ctrl");
        if (mods.HasFlag(VirtualKeyModifiers.Menu)) parts.Add("Alt");
        if (mods.HasFlag(VirtualKeyModifiers.Shift)) parts.Add("Shift");
        parts.Add(key switch
        {
            VirtualKey.Left => "Left",
            VirtualKey.Right => "Right",
            (VirtualKey)190 => ".",
            >= VirtualKey.Number0 and <= VirtualKey.Number9 => ((int)key - (int)VirtualKey.Number0).ToString(),
            _ => key.ToString(),
        });
        return string.Join("+", parts);
    }

    private static MenuFlyoutSubItem Sub(IList<MenuFlyoutItemBase> into, string text)
    {
        var s = new MenuFlyoutSubItem { Text = text };
        into.Add(s);
        return s;
    }

    private static void Sep(IList<MenuFlyoutItemBase> into) => into.Add(new MenuFlyoutSeparator());

    private MenuBarItem Top(string title)
    {
        var m = new MenuBarItem { Title = title };
        _menu.Items.Add(m);
        return m;
    }

    private const VirtualKeyModifiers Ctrl = VirtualKeyModifiers.Control;
    private const VirtualKeyModifiers CtrlShift = VirtualKeyModifiers.Control | VirtualKeyModifiers.Shift;
    private const VirtualKeyModifiers CtrlAlt = VirtualKeyModifiers.Control | VirtualKeyModifiers.Menu;
    private const VirtualKeyModifiers Alt = VirtualKeyModifiers.Menu;

    private void BuildMenus()
    {
        // File
        var f = Top("File").Items;
        Item(f, "New", () => _ = M.NewProjectAsync(), VirtualKey.N, Ctrl);
        Item(f, "Open…", () => _ = M.OpenDialogAsync(), VirtualKey.O, Ctrl);
        Sep(f);
        Item(f, "Save Project", () => _ = M.SaveAsync(), VirtualKey.S, Ctrl);
        Item(f, "Save Project As…", () => _ = M.SaveAsAsync(), VirtualKey.S, CtrlShift);
        Sep(f);
        Item(f, "Export Audio…", () => _ = M.ExportAsync(ExportRange.Project), VirtualKey.E, CtrlShift);
        Item(f, "Export Selected Audio…", () => _ = M.ExportAsync(ExportRange.Selection));
        Item(f, "Export Multiple…", () => _ = M.ExportAsync(ExportRange.Multiple), VirtualKey.L, CtrlShift);
        Item(f, "Export Labels…", () => _ = M.ExportLabelsDialogAsync());
        Item(f, "Export Chord Sheet…", () => _ = M.ExportChordSheetAsync());
        Item(f, "Copy Chord Sheet", M.CopyChordSheet);
        Sep(f);
        Item(f, "Import Audio…", () => _ = M.ImportDialogAsync(), VirtualKey.I, CtrlShift);
        Item(f, "Import Labels…", () => _ = M.ImportLabelsDialogAsync());
        Sep(f);
        Item(f, "Exit", Close, keyText: "Alt+F4");

        // Edit
        var e = Top("Edit").Items;
        _undo = Item(e, "Undo", M.Undo, VirtualKey.Z, Ctrl);
        _redo = Item(e, "Redo", M.Redo, VirtualKey.Z, CtrlShift);
        _shortcuts[(VirtualKey.Y, Ctrl)] = (_redo, M.Redo);
        Sep(e);
        Item(e, "Cut", () => M.Edit("cut"), VirtualKey.X, Ctrl);
        Item(e, "Delete", () => M.Edit("delete"), VirtualKey.K, Ctrl);
        Item(e, "Copy", () => M.Edit("copy"), VirtualKey.C, Ctrl);
        Item(e, "Paste", () => M.Edit("paste"), VirtualKey.V, Ctrl);
        Item(e, "Duplicate", () => M.Edit("duplicate"), VirtualKey.D, Ctrl);
        var rs = Sub(e, "Remove Special").Items;
        Item(rs, "Split Cut", () => M.Edit("split_cut"), VirtualKey.X, CtrlAlt);
        Item(rs, "Split Delete", () => M.Edit("split_delete"), VirtualKey.K, CtrlAlt);
        Sep(rs);
        Item(rs, "Silence Audio", () => M.Edit("silence"), VirtualKey.L, Ctrl);
        Item(rs, "Trim Audio", () => M.Edit("trim"), VirtualKey.T, Ctrl);
        var ac = Sub(e, "Audio Clips").Items;
        Item(ac, "Split", () => M.Edit("split"), VirtualKey.I, Ctrl);
        Item(ac, "Split New", () => M.Edit("split_new"), VirtualKey.I, CtrlAlt);
        Item(ac, "Join", () => M.Edit("join"), VirtualKey.J, Ctrl);
        var lb = Sub(e, "Labels").Items;
        Item(lb, "Add Label at Selection", M.AddLabelAtSelection, VirtualKey.B, Ctrl);
        Item(lb, "Add Label at Playback Position", M.AddLabelAtPlayhead, (VirtualKey)190, Ctrl);
        _deleteLabel = Item(lb, "Delete Label", () => { if (M.ActiveLabel is { } l) M.DeleteLabel(l); });
        Sep(lb);
        Item(lb, "Previous Label", () => M.JumpToLabel(false), VirtualKey.Left, Alt);
        Item(lb, "Next Label", () => M.JumpToLabel(true), VirtualKey.Right, Alt);
        Sep(e);
        Item(e, "Select All", () => M.Edit("select_all"), VirtualKey.A, Ctrl);
        Item(e, "Select None", () => M.Edit("select_none"), VirtualKey.A, CtrlShift);
        Sep(e);
        Item(e, "Undo History…", () => _ = Dialogs.HistoryAsync(), VirtualKey.H, CtrlShift);
        Sep(e);
        Item(e, "Preferences…", () => _ = M.PreferencesAsync(), VirtualKey.P, Ctrl);

        // View
        var v = Top("View").Items;
        Item(v, "Zoom In", M.ZoomIn, VirtualKey.Number1, Ctrl);
        Item(v, "Zoom Normal", M.ZoomNormal, VirtualKey.Number2, Ctrl);
        Item(v, "Zoom Out", M.ZoomOut, VirtualKey.Number3, Ctrl);
        Item(v, "Zoom to Selection", M.ZoomSelection, VirtualKey.E, Ctrl);
        Item(v, "Fit to Width", M.ZoomFit, VirtualKey.F, Ctrl);
        Sep(v);
        Item(v, "Collapse All Tracks", M.CollapseAll, VirtualKey.C, CtrlShift);
        Item(v, "Expand Collapsed Tracks", M.ExpandAll, VirtualKey.X, CtrlShift);

        // Transport
        var t = Top("Transport").Items;
        _playItem = Item(t, "Play", () => M.TogglePlay(), keyText: "Space");
        Item(t, "Pause", M.Pause, keyText: "P");
        _recordItem = Item(t, "Record", M.Record, keyText: "R");
        Sep(t);
        Item(t, "Skip to Start", M.SkipToStart, keyText: "Home");
        Item(t, "Skip to End", M.SkipToEnd, keyText: "End");
        Sep(t);
        _loopItem = new ToggleMenuFlyoutItem { Text = "Loop Play", KeyboardAcceleratorTextOverride = "L" };
        _loopItem.Click += (_, _) => M.Loop = _loopItem.IsChecked;
        t.Add(_loopItem);

        // Tracks
        var tr = Top("Tracks").Items;
        var an = Sub(tr, "Add New").Items;
        Item(an, "Mono Track", () => M.Run("add_track", new { channels = 1 }), VirtualKey.N, CtrlShift);
        Item(an, "Stereo Track", () => M.Run("add_track", new { channels = 2 }));
        Item(an, "Label Track", () => M.Run("add_track", new { kind = "label" }));
        Sep(tr);
        Item(tr, "Mix and Render to New Track", () => M.Run("mix_and_render"));
        Item(tr, "Stereo to Mono", () => M.Run("stereo_to_mono"));
        Item(tr, "Mono to Stereo", () => M.Run("make_stereo"));
        Sep(tr);
        Item(tr, "Remove Tracks", () => M.Run("remove_tracks"));
        Sep(tr);
        Item(tr, "Mute All Tracks", () => SetAll(true), VirtualKey.U, Ctrl);
        Item(tr, "Unmute All Tracks", () => SetAll(false), VirtualKey.U, CtrlShift);

        // Generate / Effect / Analyze (from the engine's catalog)
        var g = Top("Generate").Items;
        foreach (var (_, items) in M.EffectGroups("generate"))
            foreach (var spec in items) Item(g, spec.Name, () => _ = M.InvokeAsync(spec));
        var fx = Top("Effect").Items;
        _repeat = Item(fx, "Repeat Last Effect", M.RepeatLastEffect, VirtualKey.R, Ctrl);
        Sep(fx);
        foreach (var (group, items) in M.EffectGroups("effect"))
        {
            var sub = Sub(fx, group).Items;
            foreach (var spec in items) Item(sub, spec.Name, () => _ = M.InvokeAsync(spec));
        }
        var an2 = Top("Analyze").Items;
        foreach (var (_, items) in M.EffectGroups("analyze"))
        {
            if (an2.Count > 0) Sep(an2);
            foreach (var spec in items) Item(an2, spec.Name, () => _ = M.InvokeAsync(spec));
        }

        // Help
        var h = Top("Help").Items;
        Item(h, "Sonance Manual", () => HelpWindow.Show(null), VirtualKey.F1, VirtualKeyModifiers.None);
        Item(h, "Keyboard Shortcuts", () => HelpWindow.Show("keyboard-shortcuts"));
        Item(h, "Getting Started", () => HelpWindow.Show("getting-started"));
        Sep(h);
        Item(h, "Sonance on GitHub", () => Links.Open(Links.Repo));
        Item(h, "Check for Updates…", () => Links.Open(Links.Releases));
        Item(h, "Report a Problem…", () => Links.Open(Links.Issues));
        Sep(h);
        Item(h, "About Sonance", () => _ = Dialogs.AboutAsync());
    }

    private static void SetAll(bool mute)
    {
        foreach (var tr in M.State.Tracks.Where(t => !t.IsLabel).ToList())
            M.SetTrack(tr.Id, new() { ["mute"] = mute });
    }

    // MARK: State → UI

    private void Sync()
    {
        _syncing = true;
        var s = M.State;
        Title = M.WindowTitle;
        _undo.Text = s.CanUndo ? $"Undo {s.UndoDesc}" : "Undo";
        _undo.IsEnabled = _undoButton.IsEnabled = s.CanUndo;
        _redo.Text = s.CanRedo ? $"Redo {s.RedoDesc}" : "Redo";
        _redo.IsEnabled = _redoButton.IsEnabled = s.CanRedo;
        _repeat.Text = M.LastEffect is { } le ? $"Repeat {le.Spec.PlainName}" : "Repeat Last Effect";
        _repeat.IsEnabled = M.LastEffect is not null;
        _deleteLabel.IsEnabled = M.ActiveLabel is not null;
        _playItem.Text = M.Playing ? "Stop" : "Play";
        _recordItem.Text = M.Recording ? "Stop Recording" : "Record";
        _loopItem.IsChecked = M.Loop;
        _loopButton.IsChecked = M.Loop;

        if (!_rateItems.Contains(s.Rate))
        {
            _rateItems.Add(s.Rate);
            _rateItems.Sort();
            _rate.ItemsSource = _rateItems.Select(r => r.ToString()).ToList();
        }
        _rate.SelectedIndex = _rateItems.IndexOf(s.Rate);
        if (_selStart.FocusState == FocusState.Unfocused) _selStart.Text = Fmt.Time(s.Sel0);
        if (_selEnd.FocusState == FocusState.Unfocused) _selEnd.Text = Fmt.Time(ShowLength ? s.Sel1 - s.Sel0 : s.Sel1);
        _status.Text = M.Recording ? "Recording." : M.Paused ? "Paused." : M.Playing ? "Playing." : "Stopped.";
        _actualRate.Text = $"Actual Rate: {s.Rate}";
        _empty.Visibility = s.Tracks.Count == 0 && !M.Recording ? Visibility.Visible : Visibility.Collapsed;
        _syncing = false;
        OnView();
    }

    private void OnView()
    {
        _syncing = true;
        var s = M.State;
        double visible = M.VisibleSeconds;
        double total = Math.Max(Math.Max(s.Duration * 1.1, M.HOffset + visible), visible);
        _hscroll.Minimum = 0;
        _hscroll.Maximum = Math.Max(0, total - visible);
        _hscroll.ViewportSize = visible;
        _hscroll.LargeChange = visible * 0.9;
        _hscroll.SmallChange = visible / 10;
        _hscroll.Value = M.HOffset;
        {
            double pos = M.Recording ? M.RecordedSecs : M.Playing ? M.Playhead : s.Sel0;
            double end = s.HasSelection && pos <= s.Sel1 ? s.Sel1 : s.Duration;
            bool cd = _countdown && !M.Recording;
            _position.Text = (cd ? "−" : "") + Lcd(cd ? Math.Max(0, end - pos) : pos);
            if (M.Recording) _position.Foreground = new SolidColorBrush(Color.FromArgb(255, 220, 40, 40));
            else _position.ClearValue(TextBlock.ForegroundProperty);
            _positionCaption.Text = (M.Recording ? "RECORDING" : M.Paused ? "PAUSED" : M.Playing ? "PLAYING" : "STOPPED") + " · " + (cd ? "REMAINING" : "POSITION");
            _selInfo.Text = $"START   {Lcd(s.Sel0)}\nLENGTH  {Lcd(s.Sel1 - s.Sel0)}";
        }
        _ruler.Invalidate();
        _meters.Invalidate();
        _syncing = false;
    }

    // MARK: Input

    private static bool Down(VirtualKey k) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(k).HasFlag(CoreVirtualKeyStates.Down);

    private void OnKey(object sender, KeyRoutedEventArgs e)
    {
        if (Dialogs.IsOpen) return;
        var mods = VirtualKeyModifiers.None;
        if (Down(VirtualKey.Control)) mods |= VirtualKeyModifiers.Control;
        if (Down(VirtualKey.Menu)) mods |= VirtualKeyModifiers.Menu;
        if (Down(VirtualKey.Shift)) mods |= VirtualKeyModifiers.Shift;
        var focused = FocusManager.GetFocusedElement(Content.XamlRoot);
        bool textFocus = focused is TextBox or NumberBox or AutoSuggestBox or PasswordBox or RichEditBox;

        if (_shortcuts.TryGetValue((e.Key, mods), out var sc))
        {
            // Let text fields keep their own editing keys.
            if (textFocus && mods == Ctrl && e.Key is VirtualKey.A or VirtualKey.C or VirtualKey.V or VirtualKey.X or VirtualKey.Z or VirtualKey.Y)
                return;
            if (textFocus && mods == CtrlShift && e.Key == VirtualKey.Z) return;
            e.Handled = true;
            if (sc.Item.IsEnabled) sc.Action();
            return;
        }
        if ((mods & (VirtualKeyModifiers.Control | VirtualKeyModifiers.Menu)) != 0 || textFocus) return;
        // Arrow keys belong to a focused slider, list or combo box.
        if (focused is Slider or ComboBox or ListViewBase && e.Key is VirtualKey.Left or VirtualKey.Right or VirtualKey.Up or VirtualKey.Down or VirtualKey.Home or VirtualKey.End)
            return;
        if (M.HandlePlainKey(e.Key, mods.HasFlag(VirtualKeyModifiers.Shift))) e.Handled = true;
    }

    private void OnWheel(object sender, PointerRoutedEventArgs e)
    {
        var pt = e.GetCurrentPoint(_tracks);
        double laneX = pt.Position.X - AppModel.TcpWidth - AppModel.VRulerWidth;
        if (laneX < 0) return;
        int delta = pt.Properties.MouseWheelDelta;
        if (e.KeyModifiers.HasFlag(VirtualKeyModifiers.Control))
        {
            M.Zoom(Math.Pow(1.15, delta / 120.0), laneX);
            e.Handled = true;
        }
        else if (pt.Properties.IsHorizontalMouseWheel || e.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift))
        {
            double px = (pt.Properties.IsHorizontalMouseWheel ? delta : -delta) * 0.6;
            M.HOffset += px / M.PxPerSec;
            e.Handled = true;
        }
    }

    private async void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_closing) return;
        args.Cancel = true;
        if (!await M.ConfirmDiscardAsync()) return;
        _closing = true;
        if (M.Playing || M.Recording) M.Stop();
        HelpWindow.CloseIfOpen();
        Close();
        Application.Current.Exit();
    }
}
