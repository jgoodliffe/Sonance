using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;

namespace Sonance;

/// <summary>
/// Everything the window shows, and every action it can take. A port of
/// app/Sources/Sonance/Model.swift: the engine holds the project; this class
/// holds view state (zoom, scroll, heights) and turns UI actions into commands.
/// </summary>
public sealed partial class AppModel
{
    public static AppModel Shared { get; } = new();

    public Engine Engine { get; } = new();
    public ProjectState State { get; private set; } = new();
    public List<EffectSpec> Catalog { get; }

    /// <summary>Engine state changed (tracks, selection, undo...).</summary>
    public event Action? StateChanged;
    /// <summary>Zoom, scroll, playhead or meters changed.</summary>
    public event Action? ViewChanged;
    /// <summary>Ask the window to show a message.</summary>
    public event Action<string, string>? AlertRequested;

    public const double DefaultTrackHeight = 150;
    public const double LabelTrackHeight = 64;
    public const double CollapsedHeight = 44;
    public const double TcpWidth = 176;
    public const double VRulerWidth = 36;

    // View state
    private double _pxPerSec = 86, _hOffset;
    public double PxPerSec { get => _pxPerSec; set { _pxPerSec = value; ViewChanged?.Invoke(); } }
    public double HOffset { get => _hOffset; set { _hOffset = Math.Max(0, value); ViewChanged?.Invoke(); } }
    public double LaneWidth { get; set; } = 800;
    public Dictionary<ulong, double> Heights { get; } = new();
    public HashSet<ulong> Collapsed { get; } = new();

    // Transport
    public double Playhead { get; private set; }
    public bool Playing { get; private set; }
    public bool Paused { get; private set; }
    public bool Recording { get; private set; }
    public double RecordStart { get; private set; }
    public double RecordedSecs { get; private set; }
    public float[] Meters { get; } = new float[4];
    public float[] MeterHold { get; } = new float[4];
    private bool _loop;
    public bool Loop { get => _loop; set { _loop = value; StateChanged?.Invoke(); } }

    // Document
    public string? FilePath { get; set; }
    public (EffectSpec Spec, Dictionary<string, double> Values)? LastEffect { get; private set; }
    public LabelRef? EditingLabel { get; set; }
    public LabelRef? ActiveLabel { get; set; }

    private readonly DispatcherQueueTimer? _timer;

    private AppModel()
    {
        ApplyAudioSettings(AudioSettings.Load());
        Refresh();
        Catalog = SafeQuery<List<EffectSpec>>("catalog") ?? [];
        var dq = DispatcherQueue.GetForCurrentThread();
        if (dq is not null)
        {
            _timer = dq.CreateTimer();
            _timer.Interval = TimeSpan.FromMilliseconds(33);
            _timer.Tick += (_, _) => Tick();
            _timer.Start();
        }
    }

    // MARK: Engine plumbing

    public void Refresh()
    {
        var s = SafeQuery<ProjectState>("state");
        if (s is not null) State = s;
        StateChanged?.Invoke();
    }

    /// <summary>Sends the audio preferences to the engine.</summary>
    public void ApplyAudioSettings(AudioSettings s)
    {
        try { Engine.Command("audio_settings", s.EngineArgs()); } catch (Exception) { }
    }

    /// <summary>Edit ▸ Preferences…</summary>
    public async Task PreferencesAsync()
    {
        var devices = SafeQuery<AudioDevices>("audio_devices") ?? new AudioDevices();
        var s = await Dialogs.PreferencesAsync(AudioSettings.Load(), devices);
        if (s is null) return;
        s.Save();
        ApplyAudioSettings(s);
        Refresh();
    }

    public T? SafeQuery<T>(string name, object? args = null)
    {
        try { return Engine.Query<T>(name, args); }
        catch (Exception) { return default; }
    }

    public bool Run(string name, object? args = null)
    {
        try
        {
            Engine.Command(name, args);
            return true;
        }
        catch (EngineException e)
        {
            Alert("Sonance", e.Message);
            return false;
        }
        finally { Refresh(); }
    }

    /// <summary>Runs a command and returns its JSON result (null on error, after alerting).</summary>
    public JsonNode? RunObject(string name, object? args = null, bool alertOnError = true)
    {
        try { return Engine.Command(name, args); }
        catch (EngineException e)
        {
            if (alertOnError) Alert("Sonance", e.Message);
            return null;
        }
        finally { Refresh(); }
    }

    public void Alert(string title, string message) => AlertRequested?.Invoke(title, message);

    /// <summary>View-only state changed (heights, collapse, active label): redraw.</summary>
    public void NotifyChanged() => StateChanged?.Invoke();

    // MARK: Geometry

    public double X(double t) => (t - HOffset) * PxPerSec;
    public double Time(double x) => Math.Max(0, HOffset + x / PxPerSec);
    public double VisibleSeconds => LaneWidth / PxPerSec;

    public double HeightOf(TrackState t)
    {
        if (Heights.TryGetValue(t.Id, out var h)) return Collapsed.Contains(t.Id) ? CollapsedHeight : h;
        if (t.IsLabel) return LabelTrackHeight;
        return Collapsed.Contains(t.Id) ? CollapsedHeight : DefaultTrackHeight;
    }

    public double TotalHeight => State.Tracks.Sum(HeightOf) + (Recording ? DefaultTrackHeight : 0);

    public double TrackTop(int index) => State.Tracks.Take(index).Sum(HeightOf);

    public int TrackIndexAt(double y)
    {
        double acc = 0;
        for (int i = 0; i < State.Tracks.Count; i++)
        {
            acc += HeightOf(State.Tracks[i]);
            if (y < acc) return i;
        }
        return Math.Max(0, State.Tracks.Count - 1);
    }

    // MARK: Transport

    private void Tick()
    {
        var t = Engine.Transport();
        bool wasActive = Playing || Recording;
        bool changed = t.Playing != Playing || t.Paused != Paused || t.Recording != Recording;
        Playing = t.Playing; Paused = t.Paused; Recording = t.Recording;
        bool view = changed;
        if (Playing || Recording)
        {
            Playhead = t.Position;
            RecordedSecs = t.RecordedSeconds;
            view = true;
            // Page-scroll to follow the playhead.
            if (Playhead > HOffset + VisibleSeconds * 0.98 || Playhead < HOffset)
                _hOffset = Math.Max(0, Playhead - VisibleSeconds * 0.02);
        }
        for (int i = 0; i < 4; i++)
        {
            float v = t.Meters[i];
            float decayed = Meters[i] * 0.86f;
            float nv = Math.Max(v, decayed < 0.001f ? 0 : decayed);
            if (nv != Meters[i]) { Meters[i] = nv; view = true; }
            float hold = Math.Max(MeterHold[i] * 0.995f, v);
            if (Math.Abs(hold - MeterHold[i]) > 0.0005f) { MeterHold[i] = hold < 0.001f ? 0 : hold; view = true; }
        }
        if (wasActive && !(Playing || Recording)) Refresh();
        else if (changed) StateChanged?.Invoke();
        if (view) ViewChanged?.Invoke();
    }

    public void TogglePlay(bool? loopOverride = null)
    {
        if (Playing || Recording) { Stop(); return; }
        var s = State;
        bool shouldLoop = (loopOverride ?? Loop) && s.HasSelection;
        Run("play", new { t0 = s.Sel0, t1 = s.HasSelection ? s.Sel1 : 0, loop = shouldLoop });
        Playhead = s.Sel0;
    }

    public void PlayFrom(double t)
    {
        if (Playing) Run("stop");
        Run("play", new { t0 = t, t1 = 0, loop = false });
        Playhead = t;
    }

    public void Stop()
    {
        Run("stop");
        Playing = Paused = Recording = false;
        StateChanged?.Invoke();
    }

    public void Pause() => Run("pause");

    public void Record()
    {
        if (Recording) { Stop(); return; }
        if (Playing) Run("stop");
        RecordStart = State.Sel0;
        RecordedSecs = 0;
        if (Run("record", new { t0 = RecordStart }))
        {
            Recording = true;
            Playhead = RecordStart;
        }
    }

    public void SkipToStart()
    {
        Run("set_selection", new { t0 = 0, t1 = 0 });
        HOffset = 0;
    }

    public void SkipToEnd()
    {
        var d = State.Duration;
        Run("set_selection", new { t0 = d, t1 = d });
        if (d > HOffset + VisibleSeconds) HOffset = Math.Max(0, d - VisibleSeconds * 0.8);
    }

    public void SetSelection(double t0, double t1) => Run("set_selection", new { t0, t1 });

    public void MoveCursor(double seconds, bool extend)
    {
        var s = State;
        if (extend) SetSelection(s.Sel0, Math.Max(s.Sel0, s.Sel1 + seconds));
        else
        {
            var t = Math.Max(0, (seconds < 0 ? s.Sel0 : s.Sel1) + (s.HasSelection ? 0 : seconds));
            SetSelection(t, t);
        }
    }

    // MARK: Zoom

    private double ClampZoom(double z) => Math.Min(State.Rate * 40.0, Math.Max(0.0005, z));

    public void Zoom(double factor, double? anchorX = null)
    {
        var s = State;
        double ax = anchorX ?? (s.Sel0 >= HOffset && s.Sel0 <= HOffset + VisibleSeconds ? X(s.Sel0) : LaneWidth / 2);
        double t = Time(ax);
        _pxPerSec = ClampZoom(PxPerSec * factor);
        HOffset = t - ax / _pxPerSec;
    }

    public void ZoomIn() => Zoom(2);
    public void ZoomOut() => Zoom(0.5);
    public void ZoomNormal() { _pxPerSec = 86; HOffset = Math.Min(HOffset, State.Duration); }

    public void ZoomFit()
    {
        var d = Math.Max(State.Duration, 1);
        _pxPerSec = ClampZoom(LaneWidth * 0.97 / d);
        HOffset = 0;
    }

    public void ZoomSelection()
    {
        if (!State.HasSelection) return;
        var d = State.Sel1 - State.Sel0;
        _pxPerSec = ClampZoom(LaneWidth * 0.94 / d);
        HOffset = State.Sel0 - d * 0.03;
    }

    public void CollapseAll() { foreach (var t in State.Tracks) Collapsed.Add(t.Id); Refresh(); }
    public void ExpandAll() { Collapsed.Clear(); Refresh(); }

    // MARK: Editing

    public void Edit(string cmd) => Run(cmd);
    public void Undo() => Run("undo");
    public void Redo() => Run("redo");

    public void SelectTrack(ulong id, bool extend, bool toggle) =>
        Run("select_tracks", new { ids = new[] { id }, exclusive = !extend, toggle });

    public void SetTrack(ulong id, JsonObject values)
    {
        values["id"] = id;
        Run("set_track", values);
    }

    public void DeleteKey()
    {
        if (ActiveLabel is { } l && Label(l) is not null) DeleteLabel(l);
        else Edit("delete");
    }

    // MARK: Effects

    public IEnumerable<(string Group, List<EffectSpec> Items)> EffectGroups(string category) =>
        Catalog.Where(e => e.Category == category)
               .GroupBy(e => e.Group)
               .Select(g => (g.Key, g.ToList()));

    /// <summary>Invoked from the Generate / Effect / Analyze menus.</summary>
    public async Task InvokeAsync(EffectSpec spec)
    {
        switch (spec.Id)
        {
            case "plot_spectrum": await Dialogs.SpectrumAsync(); return;
            case "measure": Measure(); return;
            case "find_clipping": FindClipping(); return;
            case "analyze_chords": AnalyzeMusic(true, false); return;
            case "beat_finder": AnalyzeMusic(false, true); return;
        }
        if (spec.Category == "effect" && !(State.HasSelection && State.AnyTrackSelected))
        {
            Alert("No Audio Selected", $"Select the audio for {spec.PlainName} to use (for example, Ctrl+A to select all), then try again.");
            return;
        }
        if (spec.Params.Count == 0) { ApplyEffect(spec, new()); return; }
        var values = spec.Params.ToDictionary(p => p.Key, p => p.Default);
        if (spec.Id == "amplify")
        {
            var peak = SafeQuery<JsonObject>("selection_peak")?["peak"]?.GetValue<double>() ?? 0;
            if (peak > 0) values["gain_db"] = Math.Round(-20 * Math.Log10(peak) * 1000) / 1000;
        }
        if (spec.Category == "generate" && State.HasSelection && values.ContainsKey("duration"))
            values["duration"] = State.Sel1 - State.Sel0;
        await Dialogs.EffectAsync(spec, values);
    }

    public void ApplyEffect(EffectSpec spec, Dictionary<string, double> values)
    {
        if (Run("effect", new { id = spec.Id, args = values }))
        {
            LastEffect = (spec, new Dictionary<string, double>(values));
            StateChanged?.Invoke();
        }
    }

    public void RepeatLastEffect()
    {
        if (LastEffect is not { } le) return;
        if (le.Spec.Category == "effect" && !(State.HasSelection && State.AnyTrackSelected)) return;
        ApplyEffect(le.Spec, le.Values);
    }

    public void PreviewEffect(EffectSpec spec, Dictionary<string, double> values) =>
        Run("preview", new { id = spec.Id, args = values });

    private void Measure()
    {
        var rows = SafeQuery<JsonArray>("measure");
        if (rows is null || rows.Count == 0) { Alert("Measure", "Select some audio first."); return; }
        var text = string.Join("\n\n", rows.Select(r =>
            $"{r?["track"]}\n  Peak: {D(r, "peak_db"):0.00} dBFS   RMS: {D(r, "rms_db"):0.00} dBFS   DC offset: {D(r, "dc"):0.00000}"));
        Alert("Selection Measurements", text);
    }

    /// <summary>Detects chords, key, tempo and/or beats; results go on new label tracks.</summary>
    private void AnalyzeMusic(bool chords, bool beats)
    {
        var r = RunObject("analyze_music", new { chords, beats });
        if (r is null) return;
        var lines = new List<string>();
        var key = r["key"]?.GetValueKind() == System.Text.Json.JsonValueKind.String ? (string?)r["key"] : null;
        double conf = r["key_confidence"]?.GetValue<double>() ?? 0;
        lines.Add(key is null ? "Key: not found" : $"Key: {key}" + (conf < 0.25 ? " (uncertain)" : ""));
        double tempo = r["tempo"]?.GetValue<double>() ?? 0;
        lines.Add(tempo > 0 ? $"Tempo: {tempo:0} BPM" : "Tempo: no steady beat found");
        if (chords)
        {
            int n = r["chords"]?.GetValue<int>() ?? 0;
            lines.Add(n > 0 ? $"{n} chord changes added to a new \"Chords\" label track." : "No chords found.");
        }
        if (beats)
        {
            int n = r["beats"]?.GetValue<int>() ?? 0;
            lines.Add(n > 0 ? $"{n} beats added to a new \"Beats\" label track." : "No beats found.");
        }
        lines.Add(chords
            ? "\nAnalysis is automatic and can be wrong, especially for busy mixes or chords beyond major, minor and 7ths. Edit the labels to fix it."
            : "\nBeat finding is automatic and works best on music with a steady beat. Edit the labels to fix it.");
        Alert(chords ? "Chords, Key and Tempo" : "Beat Finder", string.Join("\n", lines));
    }

    private void FindClipping()
    {
        var rows = SafeQuery<JsonArray>("find_clipping");
        if (rows is null) return;
        if (rows.Count == 0) { Alert("Find Clipping", "No clipping found in the selection."); return; }
        var list = rows.Take(40).Select(r => $"{r?["track"]}: {Fmt.Time(D(r, "time"))}");
        Alert("Find Clipping", $"{rows.Count} clipped region(s):\n" + string.Join("\n", list) + (rows.Count > 40 ? "\n…" : ""));
    }

    internal static double D(JsonNode? n, string key) => n?[key]?.GetValue<double>() ?? 0;

    // MARK: Keyboard (plain keys without Ctrl/Alt; see MainWindow for menu shortcuts)

    public bool HandlePlainKey(Windows.System.VirtualKey key, bool shift)
    {
        var s = State;
        double step = Math.Max(1 / PxPerSec * 5, 0.0001);
        switch (key)
        {
            case Windows.System.VirtualKey.Space: TogglePlay(shift ? true : null); return true;
            case Windows.System.VirtualKey.Back:
            case Windows.System.VirtualKey.Delete: DeleteKey(); return true;
            case Windows.System.VirtualKey.Home: SkipToStart(); return true;
            case Windows.System.VirtualKey.End: SkipToEnd(); return true;
            case Windows.System.VirtualKey.Left: MoveCursor(-step, false); return true;
            case Windows.System.VirtualKey.Right: MoveCursor(step, shift); return true;
            case Windows.System.VirtualKey.Escape:
                if (Playing || Recording) Stop(); else SetSelection(s.Sel0, s.Sel0);
                return true;
            case Windows.System.VirtualKey.R: Record(); return true;
            case Windows.System.VirtualKey.P: Pause(); return true;
            case Windows.System.VirtualKey.X: TogglePlay(); return true;
            case Windows.System.VirtualKey.L: Loop = !Loop; return true;
            case Windows.System.VirtualKey.J: SetSelection(0, shift ? s.Sel1 : 0); return true;
            case Windows.System.VirtualKey.K: SetSelection(shift ? s.Sel0 : s.Duration, s.Duration); return true;
        }
        return false;
    }

    public string WindowTitle =>
        (FilePath is null ? "Untitled" : Path.GetFileNameWithoutExtension(FilePath))
        + (State.Dirty && State.Tracks.Count > 0 ? " — Edited" : "") + " — Sonance";
}
