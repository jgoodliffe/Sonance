using System.Diagnostics;
using Microsoft.UI.Xaml;

namespace Sonance;

public partial class App : Application
{
    public static MainWindow? Main { get; private set; }

    /// <summary>%LOCALAPPDATA%\Sonance: crash log and WebView2 data.</summary>
    public static readonly string DataDir =
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Sonance");

    public static void LogCrash(string where, object? error)
    {
        try
        {
            Directory.CreateDirectory(DataDir);
            File.AppendAllText(Path.Combine(DataDir, "crash.log"),
                $"[{DateTime.Now:O}] {where}: {error}{Environment.NewLine}{Environment.NewLine}");
        }
        catch { /* nothing more we can do */ }
    }

    /// <summary>Startup breadcrumbs for --smoke-test runs.</summary>
    public static void Trace(string step)
    {
        if (Environment.GetCommandLineArgs().Contains("--smoke-test")) LogCrash("Trace", step);
    }

    public App()
    {
        AppDomain.CurrentDomain.UnhandledException += (_, e) => LogCrash("AppDomain", e.ExceptionObject);
        TaskScheduler.UnobservedTaskException += (_, e) => { LogCrash("Task", e.Exception); e.SetObserved(); };
        InitializeComponent();
        DebugSettings.XamlResourceReferenceFailed += (_, e) => LogCrash("Resource", e.Message);
        DebugSettings.BindingFailed += (_, e) => LogCrash("Binding", e.Message);
        // WebView2 (the Help window) must not write next to the exe, which may be read-only.
        Environment.SetEnvironmentVariable("WEBVIEW2_USER_DATA_FOLDER", Path.Combine(DataDir, "WebView2"));
        UnhandledException += (_, e) =>
        {
            LogCrash("XAML", e.Exception);
            e.Handled = true;
            if (Main != null) AppModel.Shared.Alert("Sonance", "Something went wrong: " + e.Message);
        };
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var argv = Environment.GetCommandLineArgs().Skip(1).ToList();
        try
        {
            Trace("launch");
            Main = new MainWindow();
            Trace("window built");
            Main.Activate();
            Trace("activated");
            Main.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => Trace("first idle"));
        }
        catch (Exception ex)
        {
            LogCrash("Startup", ex);
            throw;
        }

        // Used by CI: start, let the UI settle, check the engine answers, then quit.
        if (argv.Contains("--smoke-test"))
        {
            var timer = Main.DispatcherQueue.CreateTimer();
            timer.Interval = TimeSpan.FromSeconds(4);
            timer.IsRepeating = false;
            timer.Tick += (_, _) =>
            {
                int code = 0;
                try
                {
                    AppModel.Shared.Run("add_track", new { channels = 1 });
                    AppModel.Shared.Run("set_selection", new { t0 = 0.0, t1 = 1.0 });
                    int tracks = AppModel.Shared.State.Tracks.Count, effects = AppModel.Shared.Catalog.Count;
                    LogCrash("Smoke", $"{tracks} track(s), {effects} catalog entries");
                    if (tracks != 1 || effects == 0) code = 2;
                }
                catch (Exception ex) { LogCrash("Smoke", ex); code = 3; }
                File.WriteAllText(Path.Combine(DataDir, "smoke.txt"), code.ToString());
                Process.GetCurrentProcess().Kill(); // exit code is read from smoke.txt
            };
            timer.Start();
            return;
        }

        // Files passed on the command line (e.g. "Open with Sonance").
        var files = argv.Where(File.Exists).ToList();
        if (files.Count > 0) _ = AppModel.Shared.OpenPathsAsync(files);
    }
}
