# Sonance for Windows

A WinUI 3 (Windows App SDK) front end over the same Rust engine as the Mac app.
It is a port of `app/Sources/Sonance`, file for file:

| Windows | Mac | What |
|---|---|---|
| `Native.cs`, `Engine.cs` | `Engine.swift` | P/Invoke to `sonance_core.dll` (core/include/sonance.h) |
| `Models.cs` | `Model.swift` (top) | Engine JSON shapes, time formatting |
| `AppModel.cs`, `AppModel.Files.cs` | `Model.swift`, `Labels.swift` | View state, transport, zoom, effects, files, labels, clip moves |
| `MainWindow.cs` | `MainView.swift`, `Toolbars.swift`, `SonanceApp.swift` | Window, menus and shortcuts, toolbar, meters, selection bar |
| `Tracks.cs` | `TrackViews.swift`, `Labels.swift` (views) | Ruler, track panels, waveform/spectrogram/label lanes (Win2D), mouse handling |
| `Dialogs.cs` | `Dialogs.swift`, `Help.swift` (About) | Effect parameters, Plot Spectrum, Undo History, rename, About |
| `HelpWindow.cs` | `Help.swift` | The manual (docs/MANUAL.md) in WebView2, with Windows key names |

The UI is built in C# rather than XAML so the two front ends read alike.

## Build

Needs Windows 10 1809+ or 11, [Rust](https://rustup.rs), the [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0)
and Visual Studio 2022 (or its Build Tools) with **Desktop development with C++** (for the Rust MSVC toolchain).

```powershell
.\win\build.ps1 -Run              # build x64 and start it
.\win\build.ps1 -Arch arm64       # ARM64
.\win\build.ps1 -Installer        # also make the installer (needs Inno Setup 6)
```

The app lands in `dist\win-<arch>\Sonance`, self-contained (no .NET or Windows App SDK runtime to install).

To work in Visual Studio, run `build.ps1` once (it copies `sonance_core.dll` into
`win\Sonance\native\<Platform>`), then open `win\Sonance\Sonance.csproj` and pick the x64 or ARM64 platform.

## Keys

Mac shortcuts map to Windows as ⌘ → Ctrl, ⌥ → Alt, ⇧ → Shift, with Ctrl+Y as
an extra Redo and F1 for the manual. Single-letter keys (Space, R, P, L, J, K,
Home, End, arrows) are the same.
