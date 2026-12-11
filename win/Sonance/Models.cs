namespace Sonance;

// Shapes of the engine's JSON (see docs/ARCHITECTURE.md). Property names map
// to snake_case through Engine.Json.

public sealed class ClipState
{
    public double Start { get; set; }
    public double End { get; set; }
}

public sealed class LabelState
{
    public double T0 { get; set; }
    public double T1 { get; set; }
    public string Text { get; set; } = "";
}

public sealed class TrackState
{
    public ulong Id { get; set; }
    public string Name { get; set; } = "";
    public int Channels { get; set; }
    public double GainDb { get; set; }
    public double Pan { get; set; }
    public bool Mute { get; set; }
    public bool Solo { get; set; }
    public bool Selected { get; set; }
    public string View { get; set; } = "waveform";
    public string Kind { get; set; } = "audio";
    public List<ClipState> Clips { get; set; } = [];
    public List<LabelState> Labels { get; set; } = [];
    public bool IsLabel => Kind == "label";
}

public sealed class ProjectState
{
    public int Rate { get; set; } = 44100;
    public double Sel0 { get; set; }
    public double Sel1 { get; set; }
    public double Duration { get; set; }
    public ulong Version { get; set; }
    public bool CanUndo { get; set; }
    public bool CanRedo { get; set; }
    public string UndoDesc { get; set; } = "";
    public string RedoDesc { get; set; } = "";
    public bool Dirty { get; set; }
    public bool Playing { get; set; }
    public bool Paused { get; set; }
    public bool Recording { get; set; }
    public bool Clipboard { get; set; }
    public List<TrackState> Tracks { get; set; } = [];
    public bool HasSelection => Sel1 > Sel0;
    public bool AnyTrackSelected => Tracks.Any(t => t.Selected);
}

public sealed class ParamSpec
{
    public string Key { get; set; } = "";
    public string Label { get; set; } = "";
    public string Kind { get; set; } = "float";
    public double Min { get; set; }
    public double Max { get; set; }
    public double Default { get; set; }
    public string Unit { get; set; } = "";
    public List<string> Choices { get; set; } = [];
}

public sealed class EffectSpec
{
    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string Category { get; set; } = "";
    public string Group { get; set; } = "";
    public List<ParamSpec> Params { get; set; } = [];
    public string PlainName => Name.Replace("…", "");
}

public sealed class HistoryData
{
    public int Index { get; set; }
    public List<string> Entries { get; set; } = [];
}

public sealed class SpectrumData
{
    public int Rate { get; set; }
    public int Size { get; set; }
    public List<float> Db { get; set; } = [];
}

public readonly record struct LabelRef(ulong Track, int Index);

public static class Fmt
{
    public static string Time(double t)
    {
        t = Math.Max(0, t);
        int h = (int)(t / 3600), m = (int)(t % 3600 / 60);
        return $"{h:00} h {m:00} m {t % 60:00.000} s";
    }

    public static string Short(double t)
    {
        t = Math.Max(0, t);
        return $"{(int)(t / 60)}:{t % 60:00.000}";
    }

    /// <summary>Parses "1:02.5", "00 h 01 m 02.500 s", "62.5" etc. into seconds.</summary>
    public static double? Parse(string s)
    {
        var cleaned = s.Replace("h", ":").Replace("m", ":").Replace("s", "").Replace(" ", "");
        var parts = cleaned.Split(':', StringSplitOptions.RemoveEmptyEntries);
        if (parts.Length == 0) return null;
        double total = 0;
        foreach (var p in parts)
        {
            if (!double.TryParse(p, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v)) return null;
            total = total * 60 + v;
        }
        return total;
    }
}

// MARK: Export (from the engine's export_formats query)

public sealed class ExportChoice
{
    public string Value { get; set; } = "";
    public string Label { get; set; } = "";
    public override string ToString() => Label;
}

public sealed class ExportOption
{
    public string Key { get; set; } = "";
    public string Label { get; set; } = "";
    public string Default { get; set; } = "";
    public List<ExportChoice> Choices { get; set; } = [];
}

public sealed class ExportFormat
{
    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string Ext { get; set; } = "";
    public List<ExportOption> Options { get; set; } = [];
    public override string ToString() => Name;
}

public enum ExportRange { Project, Multiple, Selection }

/// <summary>What the Export dialog remembers, in %LOCALAPPDATA%\Sonance\export.json.</summary>
public sealed class ExportSettings
{
    public string Format { get; set; } = "wav";
    /// <summary>Option values by "format.key", e.g. "mp3.mp3" = "cbr320".</summary>
    public Dictionary<string, string> Values { get; set; } = [];
    public bool Stereo { get; set; } = true;
    /// <summary>0 = the project rate.</summary>
    public int Rate { get; set; }
    public bool Trim { get; set; }
    public string? Folder { get; set; }

    private static string FilePath => Path.Combine(App.DataDir, "export.json");

    public static ExportSettings Load()
    {
        try { return System.Text.Json.JsonSerializer.Deserialize<ExportSettings>(File.ReadAllText(FilePath)) ?? new(); }
        catch { return new(); }
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(App.DataDir);
            File.WriteAllText(FilePath, System.Text.Json.JsonSerializer.Serialize(this));
        }
        catch { }
    }
}

// MARK: Preferences

public sealed class AudioDevices
{
    public List<string> Outputs { get; set; } = [];
    public List<string> Inputs { get; set; } = [];
    public string? DefaultOutput { get; set; }
    public string? DefaultInput { get; set; }
}

/// <summary>Edit ▸ Preferences, in %LOCALAPPDATA%\Sonance\settings.json.</summary>
public sealed class AudioSettings
{
    /// <summary>Device names; "" = the system default.</summary>
    public string Output { get; set; } = "";
    public string Input { get; set; } = "";
    /// <summary>Frames per buffer; 0 = automatic.</summary>
    public int Buffer { get; set; }
    /// <summary>0 = as the device records, 1 = mono, 2 = stereo.</summary>
    public int RecordChannels { get; set; }
    public double LatencyMs { get; set; }
    public bool Overdub { get; set; } = true;
    public int DefaultRate { get; set; } = 44100;

    private static string FilePath => Path.Combine(App.DataDir, "settings.json");

    public static AudioSettings Load()
    {
        try { return System.Text.Json.JsonSerializer.Deserialize<AudioSettings>(File.ReadAllText(FilePath)) ?? new(); }
        catch { return new(); }
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(App.DataDir);
            File.WriteAllText(FilePath, System.Text.Json.JsonSerializer.Serialize(this));
        }
        catch { }
    }

    /// <summary>The arguments of the engine's audio_settings command.</summary>
    public object EngineArgs() => new
    {
        output = Output, input = Input, buffer = Buffer, record_channels = RecordChannels,
        latency_ms = LatencyMs, overdub = Overdub, default_rate = DefaultRate,
    };
}
