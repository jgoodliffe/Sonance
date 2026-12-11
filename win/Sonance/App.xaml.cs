using Microsoft.UI.Xaml;

namespace Sonance;

public partial class App : Application
{
    public static MainWindow? Main { get; private set; }

    public App()
    {
        InitializeComponent();
        // WebView2 (the Help window) must not write next to the exe, which may be read-only.
        Environment.SetEnvironmentVariable("WEBVIEW2_USER_DATA_FOLDER",
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Sonance", "WebView2"));
        UnhandledException += (_, e) =>
        {
            e.Handled = true;
            AppModel.Shared.Alert("Sonance", "Something went wrong: " + e.Message);
        };
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        Main = new MainWindow();
        Main.Activate();
        // Files passed on the command line (e.g. "Open with Sonance").
        var files = Environment.GetCommandLineArgs().Skip(1).Where(File.Exists).ToList();
        if (files.Count > 0) _ = AppModel.Shared.OpenPathsAsync(files);
    }
}
