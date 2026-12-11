using System.Numerics;
using System.Text.Json.Nodes;
using Microsoft.Graphics.Canvas;
using Microsoft.Graphics.Canvas.Text;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.Graphics.DirectX;
using Windows.System;
using Windows.UI;

namespace Sonance;

/// <summary>A Grid that can set its own mouse cursor.</summary>
public sealed partial class CursorGrid : Grid
{
    private InputSystemCursorShape _shape = InputSystemCursorShape.Arrow;
    public void SetCursor(InputSystemCursorShape s)
    {
        if (s == _shape) return;
        _shape = s;
        ProtectedCursor = InputSystemCursor.Create(s);
    }
}

internal static class Fonts
{
    public static readonly CanvasTextFormat Small = new() { FontSize = 10, FontFamily = "Segoe UI", WordWrapping = CanvasWordWrapping.NoWrap };
    public static readonly CanvasTextFormat Tiny = new()
    {
        FontSize = 9, FontFamily = "Segoe UI", WordWrapping = CanvasWordWrapping.NoWrap,
        HorizontalAlignment = CanvasHorizontalAlignment.Right, VerticalAlignment = CanvasVerticalAlignment.Center,
    };
    public static readonly CanvasTextFormat ClipName = new()
    {
        FontSize = 10, FontFamily = "Segoe UI", FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, WordWrapping = CanvasWordWrapping.NoWrap,
    };
    public static readonly CanvasTextFormat Label = new()
    {
        FontSize = 12, FontFamily = "Segoe UI", WordWrapping = CanvasWordWrapping.NoWrap, VerticalAlignment = CanvasVerticalAlignment.Center,
    };

    private static readonly Dictionary<string, float> Widths = new();

    public static float LabelWidth(string text)
    {
        if (Widths.TryGetValue(text, out var w)) return w;
        using var layout = new CanvasTextLayout(CanvasDevice.GetSharedDevice(), text, Label, 4000, 100);
        w = (float)layout.LayoutBounds.Width;
        if (Widths.Count > 4000) Widths.Clear();
        Widths[text] = w;
        return w;
    }
}

// MARK: - Ruler

public sealed partial class Ruler : Grid
{
    private static AppModel M => AppModel.Shared;
    private readonly CanvasControl _canvas = new();

    public Ruler()
    {
        Height = 28;
        Children.Add(_canvas);
        _canvas.Draw += OnDraw;
        ActualThemeChanged += (_, _) => Invalidate();
        Tapped += (_, e) => M.PlayFrom(M.Time(e.GetPosition(this).X));
        ToolTipService.SetToolTip(this, "Click to start playback here");
    }

    public void Invalidate() => _canvas.Invalidate();

    public static double TickInterval(double pxPerSec)
    {
        double[] steps = [0.0001, 0.0005, 0.001, 0.005, 0.01, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200];
        foreach (var s in steps) if (s * pxPerSec >= 72) return s;
        return 7200;
    }

    public static string TickLabel(double t, double interval)
    {
        if (interval >= 60)
        {
            int h = (int)t / 3600, m = (int)t % 3600 / 60, s = (int)t % 60;
            return h > 0 ? $"{h}:{m:00}:{s:00}" : $"{m}:{s:00}";
        }
        int dec = interval >= 1 ? 0 : interval >= 0.1 ? 1 : interval >= 0.01 ? 2 : interval >= 0.001 ? 3 : 4;
        if (t >= 60)
        {
            int m = (int)t / 60;
            var sec = (t - m * 60).ToString("F" + dec, System.Globalization.CultureInfo.InvariantCulture);
            if (t - m * 60 < 10) sec = "0" + sec;
            return $"{m}:{sec}";
        }
        return t.ToString("F" + dec, System.Globalization.CultureInfo.InvariantCulture);
    }

    private void OnDraw(CanvasControl s, CanvasDrawEventArgs a)
    {
        var ds = a.DrawingSession;
        float W = (float)ActualWidth, H = (float)ActualHeight;
        ds.Clear(Theme.Panel(this));
        var st = M.State;
        double h0 = M.HOffset, pps = M.PxPerSec;
        if (st.Sel1 > st.Sel0)
        {
            float x0 = (float)((st.Sel0 - h0) * pps), x1 = (float)((st.Sel1 - h0) * pps);
            ds.FillRectangle(x0, 0, x1 - x0, H, Theme.WithAlpha(Theme.Accent, 46));
        }
        double iv = TickInterval(pps), minor = iv / (iv >= 60 ? 6 : 5);
        double tEnd = h0 + W / pps;
        var sec = Theme.Secondary(this);
        var fg = Theme.Text(this);
        for (double t = Math.Floor(h0 / minor) * minor; t <= tEnd; t += minor)
        {
            float x = (float)((t - h0) * pps);
            bool major = Math.Abs(Math.Round(t / iv) * iv - t) < minor * 0.01;
            float th = major ? 10 : 5;
            ds.FillRectangle(x, H - th, 1, th, sec);
            if (major) ds.DrawText(TickLabel(Math.Max(0, t), iv), x + 3, 2, fg, Fonts.Small);
        }
        if (M.Playing || M.Recording)
        {
            float x = (float)((M.Playhead - h0) * pps);
            using var pb = new Microsoft.Graphics.Canvas.Geometry.CanvasPathBuilder(ds);
            pb.BeginFigure(x - 6, H - 12);
            pb.AddLine(x + 6, H - 12);
            pb.AddLine(x, H);
            pb.EndFigure(Microsoft.Graphics.Canvas.Geometry.CanvasFigureLoop.Closed);
            using var g = Microsoft.Graphics.Canvas.Geometry.CanvasGeometry.CreatePath(pb);
            ds.FillGeometry(g, Theme.Playhead);
        }
        ds.FillRectangle(0, H - 1, W, 1, Theme.WithAlpha(Colors.Black, 50));
    }
}

// MARK: - Tracks area (panels, vertical ruler, lanes)

public sealed partial class TracksView : Grid
{
    private static AppModel M => AppModel.Shared;

    private readonly StackPanel _panels = new();
    private readonly CanvasControl _vruler = new() { Width = AppModel.VRulerWidth };
    private readonly CursorGrid _host = new() { Background = new SolidColorBrush(Colors.Transparent) };
    private readonly CanvasControl _lanes = new() { IsHitTestVisible = false };
    private readonly CanvasControl _overlay = new() { IsHitTestVisible = false };
    private readonly Canvas _editorLayer = new();
    private readonly TextBox _editor = new()
    {
        FontSize = 12, MinHeight = 0, Height = 26, Padding = new Thickness(6, 2, 6, 2), Visibility = Visibility.Collapsed,
    };
    private readonly Dictionary<ulong, TrackPanel> _panelById = new();

    private double _drawnOffset = double.NaN, _drawnPps = double.NaN;

    public TracksView()
    {
        ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(AppModel.TcpWidth) });
        ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(AppModel.VRulerWidth) });
        ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        VerticalAlignment = VerticalAlignment.Top;

        Children.Add(_panels);
        SetColumn(_vruler, 1);
        Children.Add(_vruler);
        SetColumn(_host, 2);
        Children.Add(_host);
        _host.Children.Add(_lanes);
        _host.Children.Add(_overlay);
        _host.Children.Add(_editorLayer);
        _editorLayer.Children.Add(_editor);
        AutomationProperties.SetName(_host, "Tracks");

        _vruler.Draw += DrawVRuler;
        _lanes.Draw += DrawLanes;
        _overlay.Draw += DrawOverlay;
        _host.SizeChanged += (_, e) =>
        {
            M.LaneWidth = Math.Max(100, e.NewSize.Width);
            Invalidate();
        };
        _host.ContextFlyout = BuildLaneMenu();
        _host.PointerPressed += OnPressed;
        _host.PointerMoved += OnMoved;
        _host.PointerReleased += OnReleased;
        _host.PointerCaptureLost += (_, _) => FinishDrag(null);
        _host.DoubleTapped += OnDoubleTapped;
        _host.PointerExited += (_, _) => _host.SetCursor(InputSystemCursorShape.Arrow);

        _editor.KeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Enter) { CommitEditor(); e.Handled = true; }
            else if (e.Key == VirtualKey.Escape) { CancelEditor(); e.Handled = true; }
        };
        _editor.LostFocus += (_, _) => CommitEditor();

        M.StateChanged += Sync;
        M.ViewChanged += OnViewChanged;
        ActualThemeChanged += (_, _) => Invalidate();
        Sync();
    }

    public void Invalidate()
    {
        _drawnOffset = M.HOffset; _drawnPps = M.PxPerSec;
        _lanes.Invalidate();
        _overlay.Invalidate();
        _vruler.Invalidate();
        PositionEditor();
    }

    private void OnViewChanged()
    {
        if (M.HOffset != _drawnOffset || M.PxPerSec != _drawnPps || M.Recording) Invalidate();
        else _overlay.Invalidate();
    }

    /// <summary>Bring panels and sizes in line with the engine state.</summary>
    private void Sync()
    {
        var tracks = M.State.Tracks;
        // Reconcile panels, keeping existing ones (a slider mid-drag must survive).
        var keep = tracks.Select(t => t.Id).ToHashSet();
        foreach (var id in _panelById.Keys.Where(id => !keep.Contains(id)).ToList()) _panelById.Remove(id);
        for (int i = 0; i < tracks.Count; i++)
        {
            var t = tracks[i];
            if (!_panelById.TryGetValue(t.Id, out var p)) _panelById[t.Id] = p = new TrackPanel(t.Id);
            p.Update(t);
            p.Height = M.HeightOf(t);
            if (i < _panels.Children.Count)
            {
                if (_panels.Children[i] != p)
                {
                    _panels.Children.Remove(p);
                    _panels.Children.Insert(i, p);
                }
            }
            else
            {
                _panels.Children.Remove(p);
                _panels.Children.Add(p);
            }
        }
        while (_panels.Children.Count > tracks.Count) _panels.Children.RemoveAt(_panels.Children.Count - 1);

        double total = M.TotalHeight;
        Height = Math.Max(1, total);
        _lanes.Height = _overlay.Height = _vruler.Height = Math.Max(1, total);
        SyncEditor();
        Invalidate();
    }

    // MARK: Drawing

    private void DrawVRuler(CanvasControl s, CanvasDrawEventArgs a)
    {
        var ds = a.DrawingSession;
        float W = (float)s.ActualWidth;
        ds.Clear(Theme.Panel(this));
        var sec = Theme.Secondary(this);
        double top = 0;
        foreach (var t in M.State.Tracks)
        {
            double th = M.HeightOf(t);
            float y0 = (float)top;
            ds.FillRectangle(W - 1, y0, 1, (float)th, Theme.WithAlpha(Colors.Black, 50));
            if (!t.IsLabel && !M.Collapsed.Contains(t.Id) && t.Channels > 0)
            {
                float h = (float)th - 3, chH = (h - 14) / t.Channels;
                for (int ch = 0; ch < t.Channels; ch++)
                {
                    float ctop = y0 + 14 + ch * chH;
                    for (double v = 1; v >= -1; v -= 0.5)
                    {
                        float y = ctop + chH / 2 - (float)v * (chH / 2 - 1);
                        ds.FillRectangle(W - 6, y, 5, 1, sec);
                        if (chH > 60 || v == 0)
                            ds.DrawText(v == 0 ? "0.0" : v.ToString("0.0", System.Globalization.CultureInfo.InvariantCulture),
                                W - 8, Math.Clamp(y, ctop + 5, ctop + chH - 5), sec, Fonts.Tiny);
                    }
                }
            }
            ds.FillRectangle(0, y0 + (float)th - 3, W, 3, Theme.Separator);
            top += th;
        }
    }

    private void DrawLanes(CanvasControl s, CanvasDrawEventArgs a)
    {
        var ds = a.DrawingSession;
        float W = (float)s.ActualWidth;
        ds.Clear(Theme.IsDark(this) ? Color.FromArgb(255, 32, 32, 34) : Color.FromArgb(255, 200, 200, 204));
        double top = 0;
        foreach (var t in M.State.Tracks)
        {
            double th = M.HeightOf(t);
            using (ds.CreateLayer(1, new Rect(0, top, W, th)))
            {
                if (t.IsLabel) DrawLabelLane(ds, t, (float)top, (float)th, W);
                else DrawAudioLane(ds, t, (float)top, (float)th - 3, W);
            }
            ds.FillRectangle(0, (float)(top + th - 3), W, 3, Theme.Separator);
            top += th;
        }
        if (M.Recording)
        {
            float y = (float)top, h = (float)AppModel.DefaultTrackHeight;
            ds.FillRectangle(0, y, W, h, Theme.LaneEmpty);
            float x0 = (float)M.X(M.RecordStart), x1 = (float)M.X(M.RecordStart + M.RecordedSecs);
            ds.FillRectangle(x0, y, Math.Max(1, x1 - x0), h, Color.FromArgb(64, 255, 0, 0));
            ds.DrawText($"Recording… {Fmt.Short(M.RecordedSecs)}", Math.Max(0, x0) + 4, y + 4, Colors.Black, Fonts.Small);
        }
    }

    private void DrawAudioLane(CanvasDrawingSession ds, TrackState track, float top, float h, float width)
    {
        var s = M.State;
        bool collapsed = M.Collapsed.Contains(track.Id);
        int channels = Math.Max(1, track.Channels);
        double t0 = M.HOffset, pps = M.PxPerSec, spp = 1 / pps;
        int w = (int)Math.Ceiling(width);
        bool isSpectro = track.View == "spectrogram";
        bool sel = track.Selected && s.HasSelection;
        float selX0 = (float)((s.Sel0 - t0) * pps), selX1 = (float)((s.Sel1 - t0) * pps);
        float headerH = collapsed ? 0 : 14;
        float chH = (h - headerH) / channels;

        ds.FillRectangle(0, top, width, h, track.Selected ? Theme.LaneEmptySelected : Theme.LaneEmpty);
        if (sel) ds.FillRectangle(selX0, top, selX1 - selX0, h, Color.FromArgb(90, 255, 255, 255));

        foreach (var c in track.Clips)
        {
            float x0 = (float)((c.Start - t0) * pps), x1 = (float)((c.End - t0) * pps);
            if (x1 < 0 || x0 > width) continue;
            var r = new Rect(x0, top, x1 - x0, h);
            ds.FillRoundedRectangle(r, 3, 3, Theme.ClipBg);
            if (sel)
            {
                float a0 = Math.Max(x0, selX0), a1 = Math.Min(x1, selX1);
                if (a1 > a0) ds.FillRectangle(a0, top, a1 - a0, h, Theme.ClipBgSelected);
            }
            if (headerH > 0)
            {
                ds.FillRoundedRectangle(new Rect(x0, top, x1 - x0, headerH), 3, 3, track.Selected ? Theme.ClipHeaderSelected : Theme.ClipHeader);
                if (x1 - x0 > 50)
                {
                    using (ds.CreateLayer(1, new Rect(x0, top, x1 - x0, headerH)))
                        ds.DrawText(track.Name, Math.Max(x0, 0) + 4, top - 1, Colors.White, Fonts.ClipName);
                }
            }
            ds.DrawRoundedRectangle(r, 3, 3, Color.FromArgb(64, 0, 0, 0), 0.5f);
        }

        double samplesPerPixel = spp * s.Rate;
        if (collapsed)
        {
            DrawWave(ds, M.Engine.Waveform(track.Id, 0, t0, spp, w), top, h, samplesPerPixel);
            return;
        }
        for (int ch = 0; ch < channels; ch++)
        {
            float ctop = top + headerH + ch * chH;
            if (isSpectro)
            {
                int hh = Math.Max(1, (int)chH);
                var db = M.Engine.Spectrogram(track.Id, ch, t0, spp, w, hh);
                using var bmp = SpectrogramBitmap(ds, db, w, hh);
                if (bmp is not null)
                {
                    foreach (var c in track.Clips)
                    {
                        float x0 = (float)Math.Max(0, (c.Start - t0) * pps), x1 = (float)Math.Min(w, (c.End - t0) * pps);
                        if (x1 <= x0) continue;
                        ds.DrawImage(bmp, new Rect(x0, ctop, x1 - x0, chH), new Rect(x0, 0, x1 - x0, hh));
                    }
                }
                if (sel) ds.FillRectangle(selX0, ctop, selX1 - selX0, chH, Color.FromArgb(56, 255, 255, 255));
            }
            else
            {
                DrawWave(ds, M.Engine.Waveform(track.Id, ch, t0, spp, w), ctop, chH, samplesPerPixel);
            }
            if (ch > 0) ds.FillRectangle(0, ctop, width, 0.5f, Color.FromArgb(77, 0, 0, 0));
        }
    }

    private static void DrawWave(CanvasDrawingSession ds, Engine.Columns c, float top, float height, double spp)
    {
        float mid = top + height / 2, half = height / 2 - 1;
        if (spp < 1)
        {
            // Individual samples: connect them with lines.
            Vector2? prev = null;
            for (int x = 0; x < c.Min.Length; x++)
            {
                float v = c.Min[x];
                if (float.IsNaN(v)) { prev = null; continue; }
                var p = new Vector2(x, mid - v * half);
                if (prev is { } pp) ds.DrawLine(pp, p, Theme.Wave, 1);
                prev = p;
            }
            return;
        }
        for (int x = 0; x < c.Min.Length; x++)
        {
            float mn = c.Min[x], mx = c.Max[x];
            if (float.IsNaN(mn)) continue;
            float y0 = mid - Math.Min(1, mx) * half;
            float y1 = mid - Math.Max(-1, mn) * half;
            ds.FillRectangle(x, y0, 1, Math.Max(1, y1 - y0), Theme.Wave);
            float r = Math.Min(c.Rms[x], 1);
            float ry0 = Math.Max(y0, mid - r * half), ry1 = Math.Min(y1, mid + r * half);
            if (ry1 > ry0) ds.FillRectangle(x, ry0, 1, ry1 - ry0, Theme.WaveRms);
        }
    }

    private static readonly (float R, float G, float B)[] Stops =
        [(0.02f, 0f, 0.08f), (0.25f, 0.05f, 0.45f), (0.65f, 0.05f, 0.45f), (0.95f, 0.35f, 0.1f), (1f, 0.85f, 0.2f), (1f, 1f, 0.9f)];

    /// <summary>Map dB magnitudes (-100..0) to a heat palette (same as the Mac app).</summary>
    private static CanvasBitmap? SpectrogramBitmap(ICanvasResourceCreator rc, float[] db, int width, int height)
    {
        if (width <= 0 || height <= 0 || db.Length != width * height) return null;
        var px = new byte[width * height * 4];
        for (int i = 0; i < width * height; i++)
        {
            float v = Math.Clamp((db[i] + 100) / 100, 0, 1);
            float f = v * (Stops.Length - 1);
            int k = Math.Min(Stops.Length - 2, (int)f);
            float tt = f - k;
            var a = Stops[k]; var b = Stops[k + 1];
            px[i * 4 + 2] = (byte)(255 * (a.R + (b.R - a.R) * tt));
            px[i * 4 + 1] = (byte)(255 * (a.G + (b.G - a.G) * tt));
            px[i * 4] = (byte)(255 * (a.B + (b.B - a.B) * tt));
            px[i * 4 + 3] = 255;
        }
        return CanvasBitmap.CreateFromBytes(rc, px, width, height, DirectXPixelFormat.B8G8R8A8UIntNormalized);
    }

    public const float TagTop = 18, TagHeight = 22;
    public static float TagWidth(string text) => Math.Max(28, (float)Math.Ceiling(Fonts.LabelWidth(text)) + 14);

    public enum Part { Tag, LeftEdge, RightEdge }

    /// <summary>Hit-test a point in lane coordinates (y relative to the track top).</summary>
    public static (int Index, Part Part)? HitLabel(TrackState tr, double x, double y)
    {
        for (int i = tr.Labels.Count - 1; i >= 0; i--)
        {
            var l = tr.Labels[i];
            double x0 = M.X(l.T0), x1 = M.X(l.T1);
            var tag = new Rect(x0 - 2, TagTop - 2, TagWidth(l.Text) + 4, TagHeight + 4);
            if (tag.Contains(new Point(x, y))) return (i, Math.Abs(x - x0) < 5 ? Part.LeftEdge : Part.Tag);
            if (Math.Abs(x - x0) < 4) return (i, Part.LeftEdge);
            if (x1 > x0 + 1 && Math.Abs(x - x1) < 4) return (i, Part.RightEdge);
        }
        return null;
    }

    private void DrawLabelLane(CanvasDrawingSession ds, TrackState track, float top, float th, float width)
    {
        var s = M.State;
        float h = th - 3;
        ds.FillRectangle(0, top, width, h, track.Selected ? Theme.LabelLaneSelected : Theme.LabelLane);
        if (track.Selected && s.HasSelection)
        {
            float x0 = (float)M.X(s.Sel0), x1 = (float)M.X(s.Sel1);
            ds.FillRectangle(x0, top, x1 - x0, h, Color.FromArgb(115, 255, 255, 255));
        }
        for (int i = 0; i < track.Labels.Count; i++)
        {
            var l = track.Labels[i];
            float x0 = (float)M.X(l.T0), x1 = (float)M.X(l.T1), tw = TagWidth(l.Text);
            if ((x1 < -2 && x0 + tw < 0) || x0 > width) continue;
            var me = new LabelRef(track.Id, i);
            bool editing = M.EditingLabel == me, active = M.ActiveLabel == me;
            if (x1 > x0 + 1)
            {
                ds.FillRectangle(x0, top + TagTop + TagHeight / 2 - 1, x1 - x0, 2, Theme.LabelLine);
                ds.FillRectangle(x1 - 1, top + 4, 2, h - 8, Theme.LabelLine);
                ds.FillEllipse(x1, top + 6, 4, 4, Theme.LabelLine);
            }
            ds.FillRectangle(x0 - 1, top + 4, 2, h - 8, Theme.LabelLine);
            ds.FillEllipse(x0, top + 6, 4, 4, Theme.LabelLine);
            if (!editing)
            {
                var tag = new Rect(x0, top + TagTop, tw, TagHeight);
                ds.FillRoundedRectangle(tag, 4, 4, active ? Theme.LabelTagSelected : Theme.LabelTag);
                ds.DrawRoundedRectangle(tag, 4, 4, Theme.LabelLine, 1);
                ds.DrawText(l.Text, x0 + 7, top + TagTop + TagHeight / 2, Colors.Black, Fonts.Label);
            }
        }
    }

    private void DrawOverlay(CanvasControl s, CanvasDrawEventArgs a)
    {
        var ds = a.DrawingSession;
        float H = (float)s.ActualHeight;
        var st = M.State;
        if (st.Tracks.Count == 0) return;
        if (!st.HasSelection)
            ds.FillRectangle((float)M.X(st.Sel0), 0, 1, H, Theme.IsDark(this) ? Colors.White : Theme.Cursor);
        if (M.Playing || M.Recording)
            ds.FillRectangle((float)M.X(M.Playhead) - 0.5f, 0, 2, H, Theme.Playhead);
    }

    // MARK: Label editor

    private LabelRef? _editorRef;
    private string _editorInitial = "";

    private void SyncEditor()
    {
        if (M.EditingLabel is { } r && M.Label(r) is { } l)
        {
            if (_editorRef != r)
            {
                _editorRef = r;
                _editorInitial = l.Text;
                _editor.Text = l.Text;
                _editor.Visibility = Visibility.Visible;
                PositionEditor();
                DispatcherQueue.TryEnqueue(() => { _editor.Focus(FocusState.Programmatic); _editor.SelectAll(); });
            }
        }
        else if (_editorRef is not null)
        {
            _editorRef = null;
            _editor.Visibility = Visibility.Collapsed;
        }
    }

    private void PositionEditor()
    {
        if (_editorRef is not { } r || M.Label(r) is not { } l) return;
        int idx = M.State.Tracks.FindIndex(t => t.Id == r.Track);
        if (idx < 0) return;
        _editor.Width = Math.Max(140, TagWidth(l.Text) + 40);
        Canvas.SetLeft(_editor, M.X(l.T0));
        Canvas.SetTop(_editor, M.TrackTop(idx) + TagTop - 2);
    }

    private void CommitEditor()
    {
        if (_editorRef is not { } r) return;
        var text = _editor.Text;
        _editorRef = null;
        _editor.Visibility = Visibility.Collapsed;
        M.EditingLabel = null;
        if (text != _editorInitial) M.SetLabelText(r, text);
        else M.NotifyChanged();
        _host.Focus(FocusState.Programmatic);
    }

    private void CancelEditor()
    {
        _editorRef = null;
        _editor.Visibility = Visibility.Collapsed;
        M.EditingLabel = null;
        M.NotifyChanged();
    }

    // MARK: Mouse

    private abstract record Drag;
    private sealed record SelectDrag(double Anchor, int AnchorIdx) : Drag;
    private sealed record NoDrag : Drag;
    private sealed record ClipDrag(ulong Track, int Index, double Grab) : Drag;
    private sealed record LabelDrag(LabelRef Ref, Part Part, double Grab, double Length) : Drag;
    private sealed record ResizeDrag(ulong Track, double StartHeight) : Drag;

    private Drag? _drag;
    private Point _start;
    private (int, int)? _lastRange;
    private bool _labelWasActive;

    private static bool Shift(PointerRoutedEventArgs e) => e.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift);
    private static bool Ctrl(PointerRoutedEventArgs e) => e.KeyModifiers.HasFlag(VirtualKeyModifiers.Control);

    private (int Index, TrackState Track, double Y)? TrackAt(double y)
    {
        var ts = M.State.Tracks;
        if (ts.Count == 0) return null;
        int i = M.TrackIndexAt(y);
        return (i, ts[i], y - M.TrackTop(i));
    }

    private ulong? ResizeEdgeAt(double y)
    {
        double acc = 0;
        foreach (var t in M.State.Tracks)
        {
            acc += M.HeightOf(t);
            if (Math.Abs(y - (acc - 1.5)) <= 3) return t.Id;
        }
        return null;
    }

    private void OnPressed(object sender, PointerRoutedEventArgs e)
    {
        var pt = e.GetCurrentPoint(_host);
        if (!pt.Properties.IsLeftButtonPressed || TrackAt(pt.Position.Y) is not { } hit) return;
        if (_editorRef is not null) CommitEditor();
        _host.Focus(FocusState.Pointer);
        _host.CapturePointer(e.Pointer);
        _start = pt.Position;
        _drag = Begin(pt.Position, hit, e);
        Continue(pt.Position);
        e.Handled = true;
    }

    private Drag Begin(Point p, (int Index, TrackState Track, double Y) hit, PointerRoutedEventArgs e)
    {
        var (i, tr, y) = hit;
        double t = M.Time(p.X);
        var s = M.State;

        if (ResizeEdgeAt(p.Y) is ulong rid)
            return new ResizeDrag(rid, M.HeightOf(s.Tracks.First(x => x.Id == rid)));

        var previouslyActive = M.ActiveLabel;
        M.ActiveLabel = null;
        if (tr.IsLabel && !Shift(e) && !Ctrl(e) && HitLabel(tr, p.X, y) is { } lh)
        {
            var r = new LabelRef(tr.Id, lh.Index);
            var l = tr.Labels[lh.Index];
            M.SelectLabel(r);
            M.ActiveLabel = r;
            M.NotifyChanged();
            _labelWasActive = previouslyActive == r;
            if (lh.Part == Part.Tag) _host.SetCursor(InputSystemCursorShape.SizeAll);
            return new LabelDrag(r, lh.Part, t - l.T0, l.T1 - l.T0);
        }
        if (!tr.IsLabel && !M.Collapsed.Contains(tr.Id) && y < 14 && !Shift(e) && !Ctrl(e))
        {
            int ci = tr.Clips.FindIndex(c => c.Start <= t && t < c.End);
            if (ci >= 0)
            {
                _host.SetCursor(InputSystemCursorShape.SizeAll);
                if (!tr.Selected) M.SelectTrack(tr.Id, false, false);
                return new ClipDrag(tr.Id, ci, t - tr.Clips[ci].Start);
            }
        }
        if (Ctrl(e))
        {
            M.SelectTrack(tr.Id, true, true);
            return new NoDrag();
        }
        bool NearEdge(double et) => Math.Abs(M.X(et) - p.X) < 6;
        int firstSel = Math.Max(0, s.Tracks.FindIndex(x => x.Selected));
        _lastRange = null;
        if (Shift(e))
            return new SelectDrag(Math.Abs(t - s.Sel0) < Math.Abs(t - s.Sel1) ? s.Sel1 : s.Sel0, s.Tracks.Any(x => x.Selected) ? firstSel : i);
        if (s.HasSelection && tr.Selected && NearEdge(s.Sel0)) return new SelectDrag(s.Sel1, firstSel);
        if (s.HasSelection && tr.Selected && NearEdge(s.Sel1)) return new SelectDrag(s.Sel0, firstSel);
        return new SelectDrag(t, i);
    }

    private void OnMoved(object sender, PointerRoutedEventArgs e)
    {
        var p = e.GetCurrentPoint(_host).Position;
        if (_drag is null) { Hover(p); return; }
        Continue(p);
    }

    private void Continue(Point p)
    {
        var ts = M.State.Tracks;
        if (ts.Count == 0 || _drag is null) return;
        int idx = M.TrackIndexAt(p.Y);
        double t = M.Time(p.X);
        switch (_drag)
        {
            case ResizeDrag rd:
                M.Collapsed.Remove(rd.Track);
                M.Heights[rd.Track] = Math.Max(48, rd.StartHeight + (p.Y - _start.Y));
                M.NotifyChanged();
                return;
            case ClipDrag cd:
            {
                var target = ts[idx];
                ulong? to = target.Id != cd.Track && !target.IsLabel ? target.Id : null;
                var (nt, ni) = M.MoveClip(cd.Track, cd.Index, Math.Max(0, t - cd.Grab), to, commit: false);
                _drag = cd with { Track = nt, Index = ni };
                return;
            }
            case LabelDrag ld:
            {
                if (M.Label(ld.Ref) is not { } l) return;
                if (Math.Abs(p.X - _start.X) < 1 && Math.Abs(p.Y - _start.Y) < 1) return;
                var args = new JsonObject { ["track"] = ld.Ref.Track, ["index"] = ld.Ref.Index, ["commit"] = false };
                switch (ld.Part)
                {
                    case Part.Tag: args["t0"] = Math.Max(0, t - ld.Grab); args["t1"] = Math.Max(0, t - ld.Grab) + ld.Length; break;
                    case Part.LeftEdge: args["t0"] = t; args["t1"] = l.T1 < t && ld.Length == 0 ? t : l.T1; break;
                    case Part.RightEdge: args["t0"] = l.T0; args["t1"] = t; break;
                }
                var r = M.RunObject("set_label", args, alertOnError: false);
                if (r?["index"] is JsonNode ni)
                {
                    var nr = new LabelRef(ld.Ref.Track, ni.GetValue<int>());
                    _drag = ld with { Ref = nr };
                    M.ActiveLabel = nr;
                    if (M.Label(nr) is { } nl) M.SetSelection(nl.T0, nl.T1);
                }
                return;
            }
            case SelectDrag sd:
            {
                M.SetSelection(Math.Min(sd.Anchor, t), Math.Max(sd.Anchor, t));
                var range = (Math.Min(sd.AnchorIdx, idx), Math.Max(sd.AnchorIdx, idx));
                if (range != _lastRange)
                {
                    _lastRange = range;
                    var ids = M.State.Tracks.Skip(range.Item1).Take(range.Item2 - range.Item1 + 1).Select(x => x.Id).ToArray();
                    M.Run("select_tracks", new { ids, exclusive = true });
                }
                return;
            }
        }
    }

    private void OnReleased(object sender, PointerRoutedEventArgs e)
    {
        if (_drag is null) return;
        FinishDrag(e.GetCurrentPoint(_host).Position);
        _host.ReleasePointerCapture(e.Pointer);
        Hover(e.GetCurrentPoint(_host).Position);
    }

    private void FinishDrag(Point? end)
    {
        var d = _drag;
        _drag = null;
        _lastRange = null;
        switch (d)
        {
            case ClipDrag cd:
                // One undo step for the whole drag.
                var c = M.State.Tracks.FirstOrDefault(x => x.Id == cd.Track)?.Clips.ElementAtOrDefault(cd.Index);
                if (c is not null) M.MoveClip(cd.Track, cd.Index, c.Start, null, commit: true);
                break;
            case LabelDrag ld:
                bool moved = end is { } p && Math.Abs(p.X - _start.X) + Math.Abs(p.Y - _start.Y) > 2;
                if (moved && M.Label(ld.Ref) is { } l)
                    M.Run("set_label", new { track = ld.Ref.Track, index = ld.Ref.Index, t0 = l.T0, t1 = l.T1, commit = true });
                else if (end is not null && ld.Part == Part.Tag && _labelWasActive)
                {
                    M.EditingLabel = ld.Ref;
                    M.NotifyChanged();
                }
                break;
        }
    }

    private void Hover(Point p)
    {
        if (TrackAt(p.Y) is not { } hit) { _host.SetCursor(InputSystemCursorShape.Arrow); return; }
        var (_, tr, y) = hit;
        if (ResizeEdgeAt(p.Y) is not null) _host.SetCursor(InputSystemCursorShape.SizeNorthSouth);
        else if (tr.IsLabel && HitLabel(tr, p.X, y) is { } lh)
            _host.SetCursor(lh.Part == Part.Tag ? InputSystemCursorShape.Hand : InputSystemCursorShape.SizeWestEast);
        else if (!tr.IsLabel && !M.Collapsed.Contains(tr.Id) && y < 14 &&
                 tr.Clips.Any(c => M.X(c.Start) <= p.X && p.X < M.X(c.End)))
            _host.SetCursor(InputSystemCursorShape.Hand);
        else _host.SetCursor(InputSystemCursorShape.IBeam);
    }

    private void OnDoubleTapped(object sender, DoubleTappedRoutedEventArgs e)
    {
        var p = e.GetPosition(_host);
        if (TrackAt(p.Y) is not { } hit) return;
        var (_, tr, y) = hit;
        if (tr.IsLabel)
        {
            if (HitLabel(tr, p.X, y) is { } lh)
            {
                M.EditingLabel = new LabelRef(tr.Id, lh.Index);
                M.NotifyChanged();
            }
            return;
        }
        double t = M.Time(p.X);
        var c = tr.Clips.FirstOrDefault(c => c.Start <= t && t < c.End);
        if (c is not null)
        {
            M.SetSelection(c.Start, c.End);
            M.Run("select_tracks", new { ids = new[] { tr.Id }, exclusive = true });
        }
    }

    /// Right-click menu for the lanes: acts on the current selection.
    private static MenuFlyout BuildLaneMenu()
    {
        var m = new MenuFlyout();
        m.Opening += (_, _) =>
        {
            m.Items.Clear();
            var s = M.State;
            bool has = s.HasSelection && s.Tracks.Any(t => t.Selected);
            void Add(string text, Action a, bool enabled = true)
            {
                var i = new MenuFlyoutItem { Text = text, IsEnabled = enabled };
                i.Click += (_, _) => a();
                m.Items.Add(i);
            }
            void Sep() => m.Items.Add(new MenuFlyoutSeparator());
            Add("Cut", () => M.Edit("cut"), has);
            Add("Copy", () => M.Edit("copy"), has);
            Add("Paste", () => M.Edit("paste"), s.Clipboard);
            Add("Delete", () => M.Edit("delete"), has);
            Sep();
            Add("Split at Selection", () => M.Edit("split"));
            Add("Split New", () => M.Edit("split_new"), has);
            Add("Join", () => M.Edit("join"), has);
            Add("Duplicate", () => M.Edit("duplicate"), has);
            Sep();
            Add("Silence Audio", () => M.Edit("silence"), has);
            Add("Trim Audio", () => M.Edit("trim"), has);
            Sep();
            Add("Add Label at Selection", M.AddLabelAtSelection);
            Add("Zoom to Selection", M.ZoomSelection, s.HasSelection);
            Add("Play Selection", () => M.TogglePlay());
        };
        return m;
    }
}

// MARK: - Track control panel

public sealed partial class TrackPanel : Grid
{
    private static AppModel M => AppModel.Shared;
    public ulong Id { get; }
    private TrackState _track;
    private bool _syncing;

    private readonly TextBlock _name = new() { FontSize = 12, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly DropDownButton _nameButton;
    private readonly Button _collapse = SmallIconButton("", "Collapse");
    private readonly ToggleButton _mute = new() { Content = "Mute", FontSize = 11, Padding = new Thickness(0, 1, 0, 2), MinHeight = 0, HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly ToggleButton _solo = new() { Content = "Solo", FontSize = 11, Padding = new Thickness(0, 1, 0, 2), MinHeight = 0, HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly Slider _gain = new() { Minimum = -36, Maximum = 36, StepFrequency = 0.5, IsThumbToolTipEnabled = true, Margin = new Thickness(0, -6, 0, -6) };
    private readonly Slider _pan = new() { Minimum = -1, Maximum = 1, StepFrequency = 0.05, IsThumbToolTipEnabled = true, Margin = new Thickness(0, -6, 0, -6) };
    private readonly TextBlock _info = new() { FontSize = 10, Opacity = 0.65 };
    private readonly TextBlock _count = new() { FontSize = 10, Opacity = 0.65, VerticalAlignment = VerticalAlignment.Center };
    private readonly StackPanel _audio = new() { Spacing = 4 };
    private readonly StackPanel _audioDetails = new() { Spacing = 2 };
    private readonly StackPanel _label = new() { Spacing = 2 };
    private readonly Grid _root = new() { Padding = new Thickness(6, 4, 6, 6) };
    private readonly Border _frame = new();

    private static Button SmallIconButton(string glyph, string tip)
    {
        var b = new Button
        {
            Content = new FontIcon { Glyph = glyph, FontSize = 10 },
            Padding = new Thickness(4), MinWidth = 0, MinHeight = 0, Width = 22, Height = 22,
            Background = new SolidColorBrush(Colors.Transparent), BorderThickness = new Thickness(0),
        };
        ToolTipService.SetToolTip(b, tip);
        AutomationProperties.SetName(b, tip);
        return b;
    }

    public TrackPanel(ulong id)
    {
        Id = id;
        _track = new TrackState { Id = id };
        _frame.BorderBrush = new SolidColorBrush(Theme.Separator);
        _frame.BorderThickness = new Thickness(0, 0, 1, 3);
        _frame.Child = _root;
        Children.Add(_frame);

        var close = SmallIconButton("", "Close track");
        close.Click += (_, _) => M.Run("remove_tracks", new { id = Id });
        var menu = new MenuFlyout();
        menu.Opening += (_, _) => BuildMenu(menu, full: false);
        _nameButton = new DropDownButton
        {
            Content = _name, Flyout = menu, Padding = new Thickness(4, 1, 4, 2), MinHeight = 0,
            Background = new SolidColorBrush(Colors.Transparent), BorderThickness = new Thickness(0),
            HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left,
        };
        ToolTipService.SetToolTip(_nameButton, "Track menu");
        var context = new MenuFlyout();
        context.Opening += (_, _) => BuildMenu(context, full: true);
        ContextFlyout = context;
        _collapse.Click += (_, _) =>
        {
            if (!M.Collapsed.Remove(Id)) M.Collapsed.Add(Id);
            M.NotifyChanged();
        };

        var header = new Grid { ColumnSpacing = 2 };
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        header.Children.Add(close);
        Grid.SetColumn(_nameButton, 1);
        header.Children.Add(_nameButton);
        Grid.SetColumn(_collapse, 2);
        header.Children.Add(_collapse);

        // Audio controls
        var ms = new Grid { ColumnSpacing = 4 };
        ms.ColumnDefinitions.Add(new ColumnDefinition());
        ms.ColumnDefinitions.Add(new ColumnDefinition());
        Grid.SetColumn(_solo, 1);
        ms.Children.Add(_mute);
        ms.Children.Add(_solo);
        _mute.Click += (_, _) => M.SetTrack(Id, new() { ["mute"] = !_track.Mute });
        _solo.Click += (_, _) => M.SetTrack(Id, new() { ["solo"] = !_track.Solo });
        _gain.ValueChanged += (_, e) => { if (!_syncing) M.SetTrack(Id, new() { ["gain_db"] = e.NewValue }); };
        _pan.ValueChanged += (_, e) => { if (!_syncing) M.SetTrack(Id, new() { ["pan"] = Math.Round(e.NewValue * 20) / 20 }); };
        _gain.DoubleTapped += (_, _) => M.SetTrack(Id, new() { ["gain_db"] = 0.0 });
        _pan.DoubleTapped += (_, _) => M.SetTrack(Id, new() { ["pan"] = 0.0 });
        _gain.ThumbToolTipValueConverter = new FuncConverter(v => $"Gain {v:+0.0;-0.0;0.0} dB");
        _pan.ThumbToolTipValueConverter = new FuncConverter(v => v == 0 ? "Pan: Center" : $"Pan: {Math.Abs(v) * 100:0}% {(v < 0 ? "Left" : "Right")}");
        AutomationProperties.SetName(_gain, "Gain");
        AutomationProperties.SetName(_pan, "Pan");
        _audioDetails.Children.Add(SliderRow("", _gain, ""));
        _audioDetails.Children.Add(SliderRow("L", _pan, "R"));
        _audioDetails.Children.Add(_info);
        _audio.Children.Add(ms);
        _audio.Children.Add(_audioDetails);

        // Label controls
        var add = new HyperlinkButton { Content = "Add label", FontSize = 11, Padding = new Thickness(4, 0, 4, 0), MinHeight = 0 };
        ToolTipService.SetToolTip(add, "Add a label at the selection (Ctrl+B)");
        add.Click += (_, _) => { M.SelectTrack(Id, false, false); M.AddLabelAtSelection(); };
        var lrow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Margin = new Thickness(26, 0, 0, 0) };
        lrow.Children.Add(_count);
        lrow.Children.Add(add);
        _label.Children.Add(lrow);

        var stack = new StackPanel { Spacing = 4 };
        stack.Children.Add(header);
        stack.Children.Add(_audio);
        stack.Children.Add(_label);
        _root.Children.Add(stack);

        Tapped += OnTapped;
        ActualThemeChanged += (_, _) => Update(_track);
    }

    private static FrameworkElement SliderRow(string left, Slider s, string right)
    {
        var g = new Grid { ColumnSpacing = 4 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(14) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(14) });
        FrameworkElement Glyph(string t) => t.Length == 1 && t[0] > 0xE000
            ? new FontIcon { Glyph = t, FontSize = 10, Opacity = 0.6 }
            : new TextBlock { Text = t, FontSize = 10, Opacity = 0.6, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center };
        var l = Glyph(left); var r = Glyph(right);
        Grid.SetColumn(s, 1); Grid.SetColumn(r, 2);
        g.Children.Add(l); g.Children.Add(s); g.Children.Add(r);
        return g;
    }

    public void Update(TrackState t)
    {
        _track = t;
        _syncing = true;
        bool collapsed = M.Collapsed.Contains(t.Id);
        _name.Text = t.Name;
        _audio.Visibility = t.IsLabel ? Visibility.Collapsed : Visibility.Visible;
        _audioDetails.Visibility = collapsed ? Visibility.Collapsed : Visibility.Visible;
        _label.Visibility = t.IsLabel ? Visibility.Visible : Visibility.Collapsed;
        _collapse.Visibility = t.IsLabel ? Visibility.Collapsed : Visibility.Visible;
        ((FontIcon)_collapse.Content).Glyph = collapsed ? "" : "";
        ToolTipService.SetToolTip(_collapse, collapsed ? "Expand" : "Collapse");
        _mute.IsChecked = t.Mute;
        _solo.IsChecked = t.Solo;
        if (Math.Abs(_gain.Value - t.GainDb) > 0.01) _gain.Value = t.GainDb;
        if (Math.Abs(_pan.Value - t.Pan) > 0.01) _pan.Value = t.Pan;
        _info.Text = $"{(t.Channels == 2 ? "Stereo" : "Mono")}, {M.State.Rate} Hz, 32-bit float";
        _count.Text = $"{t.Labels.Count} label{(t.Labels.Count == 1 ? "" : "s")}";
        _frame.Background = new SolidColorBrush(t.Selected ? Theme.PanelSelected(this) : Theme.Panel(this));
        _syncing = false;
    }

    private void BuildMenu(MenuFlyout m, bool full)
    {
        m.Items.Clear();
        var t = _track;
        void Add(string text, Action a)
        {
            var i = new MenuFlyoutItem { Text = text };
            i.Click += (_, _) => a();
            m.Items.Add(i);
        }
        Add("Name…", () => _ = Dialogs.RenameAsync(Id, t.Name));
        if (full)
        {
            if (!t.IsLabel)
            {
                Add(t.Mute ? "Unmute" : "Mute", () => M.SetTrack(Id, new() { ["mute"] = !t.Mute }));
                Add(t.Solo ? "Unsolo" : "Solo", () => M.SetTrack(Id, new() { ["solo"] = !t.Solo }));
            }
            else Add("Add Label at Selection", () => { M.SelectTrack(Id, false, false); M.AddLabelAtSelection(); });
            Add(M.Collapsed.Contains(Id) ? "Expand" : "Collapse", () =>
            {
                if (!M.Collapsed.Remove(Id)) M.Collapsed.Add(Id);
                M.NotifyChanged();
            });
            Add("Delete Track", () => M.Run("remove_tracks", new { id = Id }));
        }
        m.Items.Add(new MenuFlyoutSeparator());
        Add("Move Track Up", () => M.Run("move_track", new { id = Id, to = "up" }));
        Add("Move Track Down", () => M.Run("move_track", new { id = Id, to = "down" }));
        Add("Move Track to Top", () => M.Run("move_track", new { id = Id, to = "top" }));
        Add("Move Track to Bottom", () => M.Run("move_track", new { id = Id, to = "bottom" }));
        if (t.IsLabel) return;
        m.Items.Add(new MenuFlyoutSeparator());
        foreach (var (view, title) in new[] { ("waveform", "Waveform"), ("spectrogram", "Spectrogram") })
        {
            var r = new RadioMenuFlyoutItem { Text = title, GroupName = "view" + Id, IsChecked = t.View == view };
            r.Click += (_, _) => M.SetTrack(Id, new() { ["view"] = view });
            m.Items.Add(r);
        }
        m.Items.Add(new MenuFlyoutSeparator());
        if (t.Channels == 2) Add("Make Mono", () => { M.SelectTrack(Id, false, false); M.Run("stereo_to_mono"); });
        else Add("Make Stereo", () => { M.SelectTrack(Id, false, false); M.Run("make_stereo"); });
    }

    private void OnTapped(object sender, TappedRoutedEventArgs e)
    {
        // Ignore taps that land on a control inside the panel.
        for (var d = e.OriginalSource as DependencyObject; d is not null && d != this; d = VisualTreeHelper.GetParent(d))
            if (d is Control) return;
        var ks = InputKeyboardSource.GetKeyStateForCurrentThread;
        bool ctrl = ks(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        bool shift = ks(VirtualKey.Shift).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (ctrl) M.SelectTrack(Id, true, true);
        else
        {
            M.SelectTrack(Id, shift, false);
            if (!M.State.HasSelection) M.SetSelection(0, M.State.Duration);
        }
    }
}

/// <summary>Formats a slider's thumb tooltip.</summary>
public sealed partial class FuncConverter(Func<double, string> f) : Microsoft.UI.Xaml.Data.IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) => f(value is double d ? d : 0);
    public object ConvertBack(object value, Type targetType, object parameter, string language) => throw new NotSupportedException();
}
