using System.Text.Json.Nodes;
using Windows.Storage.Pickers;

namespace Sonance;

// Files, labels and clip moves (port of Model.swift "Files" and Labels.swift).
public sealed partial class AppModel
{
    public static readonly string[] AudioExtensions =
        [".wav", ".wave", ".aif", ".aiff", ".aifc", ".flac", ".mp3", ".ogg", ".oga", ".m4a", ".mp4", ".aac", ".caf", ".mka", ".webm"];

    private static IntPtr Hwnd => WinRT.Interop.WindowNative.GetWindowHandle(App.Main!);

    private static T Init<T>(T picker)
    {
        WinRT.Interop.InitializeWithWindow.Initialize(picker!, Hwnd);
        return picker;
    }

    /// <summary>Asks to save unsaved changes. Returns false if the user cancels.</summary>
    public async Task<bool> ConfirmDiscardAsync()
    {
        if (!State.Dirty || State.Tracks.Count == 0) return true;
        return await Dialogs.SaveChangesAsync() switch
        {
            SaveChoice.Save => await SaveAsync(),
            SaveChoice.DontSave => true,
            _ => false,
        };
    }

    public async Task NewProjectAsync()
    {
        if (!await ConfirmDiscardAsync()) return;
        Run("new");
        FilePath = null;
        _pxPerSec = 86;
        HOffset = 0;
        Refresh();
    }

    public async Task OpenDialogAsync()
    {
        var p = Init(new FileOpenPicker { SuggestedStartLocation = PickerLocationId.MusicLibrary });
        p.FileTypeFilter.Add(".sonance");
        foreach (var e in AudioExtensions) p.FileTypeFilter.Add(e);
        var files = await p.PickMultipleFilesAsync();
        if (files is { Count: > 0 }) await OpenPathsAsync(files.Select(f => f.Path));
    }

    public async Task OpenPathsAsync(IEnumerable<string> paths)
    {
        foreach (var path in paths)
        {
            if (Path.GetExtension(path).Equals(".sonance", StringComparison.OrdinalIgnoreCase))
            {
                if (!await ConfirmDiscardAsync()) return;
                if (Run("open", new { path }))
                {
                    FilePath = path;
                    ZoomFit();
                    Refresh();
                }
            }
            else ImportAudio(path);
        }
    }

    public async Task ImportDialogAsync()
    {
        var p = Init(new FileOpenPicker { SuggestedStartLocation = PickerLocationId.MusicLibrary });
        foreach (var e in AudioExtensions) p.FileTypeFilter.Add(e);
        var files = await p.PickMultipleFilesAsync();
        if (files is null) return;
        foreach (var f in files) ImportAudio(f.Path);
    }

    public void ImportAudio(string path)
    {
        bool wasEmpty = State.Tracks.Count == 0;
        if (Run("import", new { path }) && wasEmpty) ZoomFit();
    }

    public async Task<bool> SaveAsync()
    {
        if (FilePath is null) return await SaveAsAsync();
        return Run("save", new { path = FilePath });
    }

    public async Task<bool> SaveAsAsync()
    {
        var p = Init(new FileSavePicker
        {
            SuggestedFileName = FilePath is null ? "Untitled" : Path.GetFileNameWithoutExtension(FilePath),
        });
        p.FileTypeChoices.Add("Sonance project", [".sonance"]);
        var f = await p.PickSaveFileAsync();
        if (f is null) return false;
        if (!Run("save", new { path = f.Path })) return false;
        FilePath = f.Path;
        Refresh();
        return true;
    }

    public async Task ExportAsync(bool selectionOnly)
    {
        if (selectionOnly && !(State.HasSelection && State.AnyTrackSelected))
        {
            Alert("Export Selected Audio", "Select some audio to export first.");
            return;
        }
        if (State.Tracks.All(t => t.IsLabel))
        {
            Alert("Export Audio", "There is no audio to export.");
            return;
        }
        var bits = await Dialogs.ExportOptionsAsync(selectionOnly ? "Export Selected Audio" : "Export Audio", null);
        if (bits is null) return;
        ExportBits = bits.Value;
        var p = Init(new FileSavePicker
        {
            SuggestedFileName = FilePath is not null ? Path.GetFileNameWithoutExtension(FilePath) : State.Tracks.FirstOrDefault()?.Name ?? "untitled",
            SuggestedStartLocation = PickerLocationId.MusicLibrary,
        });
        p.FileTypeChoices.Add("WAV audio", [".wav"]);
        var f = await p.PickSaveFileAsync();
        if (f is null) return;
        Run("export", new { path = f.Path, bits = ExportBits, selection = selectionOnly });
    }

    // MARK: Labels

    public void AddLabelAtSelection()
    {
        EditingLabel = null;
        var d = RunObject("add_label", new { text = "" });
        if (d?["track"] is JsonNode t && d["index"] is JsonNode i)
        {
            EditingLabel = new LabelRef(t.GetValue<ulong>(), i.GetValue<int>());
            StateChanged?.Invoke();
        }
    }

    public void AddLabelAtPlayhead()
    {
        var t = Playing || Recording ? Playhead : State.Sel0;
        SetSelection(t, t);
        AddLabelAtSelection();
    }

    public LabelState? Label(LabelRef r)
    {
        var tr = State.Tracks.FirstOrDefault(t => t.Id == r.Track);
        return tr is not null && r.Index >= 0 && r.Index < tr.Labels.Count ? tr.Labels[r.Index] : null;
    }

    public void SetLabelText(LabelRef r, string text) =>
        Run("set_label", new { track = r.Track, index = r.Index, text });

    public void DeleteLabel(LabelRef r)
    {
        if (EditingLabel == r) EditingLabel = null;
        ActiveLabel = null;
        Run("remove_label", new { track = r.Track, index = r.Index });
    }

    public void SelectLabel(LabelRef r, bool extend = false)
    {
        if (Label(r) is not { } l) return;
        SetSelection(l.T0, l.T1);
        if (!extend) Run("select_tracks", new { ids = State.Tracks.Select(t => t.Id).ToArray(), exclusive = true });
    }

    public void JumpToLabel(bool forward)
    {
        var all = State.Tracks.Where(t => t.IsLabel)
            .SelectMany(t => t.Labels.Select((l, i) => (Track: t.Id, Index: i, Label: l)))
            .OrderBy(x => x.Label.T0).ToList();
        if (all.Count == 0) return;
        var cur = State.Sel0;
        var pick = forward
            ? all.FirstOrDefault(x => x.Label.T0 > cur + 1e-9, all[0])
            : all.LastOrDefault(x => x.Label.T0 < cur - 1e-9, all[^1]);
        SelectLabel(new LabelRef(pick.Track, pick.Index));
    }

    private bool HasLabels => State.Tracks.Any(t => t.IsLabel && t.Labels.Count > 0);

    public async Task ImportLabelsDialogAsync()
    {
        var p = Init(new FileOpenPicker());
        p.FileTypeFilter.Add(".txt");
        p.FileTypeFilter.Add("*");
        var f = await p.PickSingleFileAsync();
        if (f is not null) Run("import_labels", new { path = f.Path });
    }

    public async Task ExportLabelsDialogAsync()
    {
        if (!HasLabels) { Alert("Export Labels", "There are no labels to export."); return; }
        var p = Init(new FileSavePicker { SuggestedFileName = "labels" });
        p.FileTypeChoices.Add("Label text file", [".txt"]);
        var f = await p.PickSaveFileAsync();
        if (f is not null) Run("export_labels", new { path = f.Path });
    }

    /// <summary>The chord sheet text from the chords label track; alerts and returns null if there is none.</summary>
    string? ChordSheet(string title, string? path = null)
    {
        object args = path is null ? new { } : new { path };
        try { return Engine.Command("chord_sheet", args)?["text"]?.GetValue<string>(); }
        catch (EngineException e) { Alert(title, e.Message); return null; }
    }

    /// <summary>File ▸ Export Chord Sheet: a plain-text chord chart in bars.</summary>
    public async Task ExportChordSheetAsync()
    {
        if (ChordSheet("Export Chord Sheet") is null) return;
        var name = FilePath is not null ? Path.GetFileNameWithoutExtension(FilePath)
            : State.Tracks.FirstOrDefault(t => !t.IsLabel)?.Name ?? "Chords";
        var p = Init(new FileSavePicker { SuggestedFileName = $"{name} chords" });
        p.FileTypeChoices.Add("Text file", [".txt"]);
        var f = await p.PickSaveFileAsync();
        if (f is not null) ChordSheet("Export Chord Sheet", f.Path);
    }

    /// <summary>File ▸ Copy Chord Sheet: the same chart, on the clipboard.</summary>
    public void CopyChordSheet()
    {
        if (ChordSheet("Copy Chord Sheet") is not { } text) return;
        var data = new Windows.ApplicationModel.DataTransfer.DataPackage();
        data.SetText(text.Replace("\n", "\r\n"));
        Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(data);
    }

    /// <summary>File ▸ Export Multiple: one WAV per label into a folder.</summary>
    public async Task ExportMultipleAsync()
    {
        if (!HasLabels)
        {
            Alert("Export Multiple", "Export Multiple writes one file per label. Add labels first (Edit ▸ Labels ▸ Add Label at Selection, Ctrl+B).");
            return;
        }
        var bits = await Dialogs.ExportOptionsAsync("Export Multiple",
            "Next, choose a folder. Each label becomes a WAV file named after the label's text.");
        if (bits is null) return;
        ExportBits = bits.Value;
        var p = Init(new FolderPicker { SuggestedStartLocation = PickerLocationId.MusicLibrary });
        p.FileTypeFilter.Add("*");
        var dir = await p.PickSingleFolderAsync();
        if (dir is null) return;
        try
        {
            var files = Engine.Command("export_multiple", new { dir = dir.Path, bits = ExportBits })?["files"]?.AsArray();
            int n = files?.Count ?? 0;
            Alert("Export Multiple", $"Exported {n} file{(n == 1 ? "" : "s")} to “{dir.Name}”.");
        }
        catch (EngineException e) { Alert("Export Multiple", e.Message); }
    }

    // MARK: Clips

    /// <summary>Live clip move while dragging (no undo entry); commit on mouse-up.</summary>
    public (ulong Track, int Index) MoveClip(ulong track, int index, double start, ulong? toTrack, bool commit)
    {
        var args = new JsonObject { ["track"] = track, ["index"] = index, ["start"] = start, ["commit"] = commit };
        if (toTrack is { } to) args["to_track"] = to;
        var r = RunObject("move_clip", args, alertOnError: false);
        if (r?["track"] is JsonNode t && r["index"] is JsonNode i) return (t.GetValue<ulong>(), i.GetValue<int>());
        return (track, index);
    }
}
