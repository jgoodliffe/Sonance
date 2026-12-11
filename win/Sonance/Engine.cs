using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Sonance;

public sealed class EngineException(string message) : Exception(message);

/// <summary>Thin wrapper over the sonance-core C API (mirrors app/Sources/Sonance/Engine.swift).</summary>
public sealed class Engine : IDisposable
{
    private IntPtr _ptr = Native.sn_engine_new();

    public static readonly JsonSerializerOptions Json = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        PropertyNameCaseInsensitive = true,
    };

    public void Dispose()
    {
        if (_ptr != IntPtr.Zero) Native.sn_engine_free(_ptr);
        _ptr = IntPtr.Zero;
    }

    public JsonNode? Command(string name, object? args = null) => Call(name, args, Native.sn_command);
    public JsonNode? Query(string name, object? args = null) => Call(name, args, Native.sn_query);

    public T? Query<T>(string name, object? args = null)
    {
        var node = Query(name, args);
        return node is null ? default : node.Deserialize<T>(Json);
    }

    private delegate int Fn(IntPtr e, string name, string json, out IntPtr result);

    private JsonNode? Call(string name, object? args, Fn fn)
    {
        var json = args switch
        {
            null => "{}",
            string s => s,
            JsonNode n => n.ToJsonString(),
            _ => JsonSerializer.Serialize(args),
        };
        var rc = fn(_ptr, name, json, out var result);
        if (rc != 0)
        {
            var e = Native.sn_last_error(_ptr);
            var msg = e == IntPtr.Zero ? "Unknown error" : Marshal.PtrToStringUTF8(e) ?? "Unknown error";
            if (e != IntPtr.Zero) Native.sn_string_free(e);
            throw new EngineException(msg);
        }
        if (result == IntPtr.Zero) return null;
        try { return JsonNode.Parse(Marshal.PtrToStringUTF8(result) ?? "null"); }
        finally { Native.sn_string_free(result); }
    }

    public readonly record struct Columns(float[] Min, float[] Max, float[] Rms);

    public unsafe Columns Waveform(ulong track, int channel, double t0, double secondsPerPixel, int width)
    {
        width = Math.Max(0, width);
        var mn = new float[width]; var mx = new float[width]; var rm = new float[width];
        Array.Fill(mn, float.NaN); Array.Fill(mx, float.NaN); Array.Fill(rm, float.NaN);
        if (width > 0)
            fixed (float* a = mn, b = mx, c = rm)
                Native.sn_waveform(_ptr, track, channel, t0, secondsPerPixel, width, a, b, c);
        return new Columns(mn, mx, rm);
    }

    public unsafe float[] Spectrogram(ulong track, int channel, double t0, double secondsPerPixel, int width, int height)
    {
        var buf = new float[Math.Max(0, width * height)];
        if (buf.Length > 0)
            fixed (float* p = buf)
                Native.sn_spectrogram(_ptr, track, channel, t0, secondsPerPixel, width, height, p);
        return buf;
    }

    public readonly record struct TransportInfo(double Position, bool Playing, bool Paused, bool Recording, double RecordedSeconds, float[] Meters);

    public unsafe TransportInfo Transport()
    {
        var o = stackalloc double[6];
        var m = new float[4];
        fixed (float* mp = m) Native.sn_transport(_ptr, o, mp);
        return new TransportInfo(o[0], o[1] != 0, o[2] != 0, o[3] != 0, o[4], m);
    }
}
