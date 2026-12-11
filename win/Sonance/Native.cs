using System.Runtime.InteropServices;

namespace Sonance;

/// <summary>P/Invoke declarations for core/include/sonance.h.</summary>
internal static partial class Native
{
    private const string Lib = "sonance_core";

    [LibraryImport(Lib)] internal static partial IntPtr sn_engine_new();
    [LibraryImport(Lib)] internal static partial void sn_engine_free(IntPtr e);

    [LibraryImport(Lib, StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int sn_command(IntPtr e, string name, string json, out IntPtr result);

    [LibraryImport(Lib, StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int sn_query(IntPtr e, string name, string json, out IntPtr result);

    [LibraryImport(Lib)] internal static partial IntPtr sn_last_error(IntPtr e);
    [LibraryImport(Lib)] internal static partial void sn_string_free(IntPtr s);

    [LibraryImport(Lib)]
    internal static unsafe partial void sn_waveform(IntPtr e, ulong track, int channel, double t0, double secondsPerPixel,
        int width, float* outMin, float* outMax, float* outRms);

    [LibraryImport(Lib)]
    internal static unsafe partial void sn_spectrogram(IntPtr e, ulong track, int channel, double t0, double secondsPerPixel,
        int width, int height, float* outDb);

    [LibraryImport(Lib)]
    internal static unsafe partial void sn_transport(IntPtr e, double* out6, float* meters4);
}
