using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Markdig;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Sonance;

/// <summary>
/// Help ▸ Sonance Manual: renders docs/MANUAL.md (shipped next to the exe) in
/// WebView2, with a contents list and search. Keys are shown the Windows way.
/// </summary>
public sealed partial class HelpWindow : Window
{
    private static HelpWindow? _instance;

    private readonly WebView2 _web = new();
    private readonly ListView _toc = new() { SelectionMode = ListViewSelectionMode.Single };
    private readonly TextBox _search = new() { PlaceholderText = "Search the manual" };
    private readonly TextBlock _matches = new() { FontSize = 11, Opacity = 0.65, Margin = new Thickness(2, 0, 0, 0) };
    private readonly List<string> _ids = new();
    private bool _ready;
    private string? _pending;

    public static void Show(string? anchor)
    {
        if (_instance is null)
        {
            _instance = new HelpWindow();
            _instance.Closed += (_, _) => _instance = null;
        }
        _instance.Activate();
        if (anchor is not null) _instance.Jump(anchor);
    }

    public static void CloseIfOpen() => _instance?.Close();

    private HelpWindow()
    {
        Title = "Sonance Manual";
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "Sonance.ico"));
        AppWindow.Resize(new Windows.Graphics.SizeInt32(980, 740));

        var root = new Grid();
        root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(250) });
        root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        root.Background = (Microsoft.UI.Xaml.Media.Brush)Application.Current.Resources["ApplicationPageBackgroundThemeBrush"];

        var side = new Grid { Padding = new Thickness(10), RowSpacing = 8 };
        side.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        side.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        side.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        side.Background = (Microsoft.UI.Xaml.Media.Brush)Application.Current.Resources["LayerFillColorDefaultBrush"];
        side.Children.Add(_search);
        Grid.SetRow(_matches, 1);
        side.Children.Add(_matches);
        Grid.SetRow(_toc, 2);
        side.Children.Add(_toc);
        root.Children.Add(side);
        Grid.SetColumn(_web, 1);
        root.Children.Add(_web);
        Content = root;

        _toc.SelectionChanged += (_, _) =>
        {
            if (_toc.SelectedIndex >= 0 && _toc.SelectedIndex < _ids.Count) Jump(_ids[_toc.SelectedIndex]);
        };
        _search.TextChanged += async (_, _) =>
        {
            if (!_ready) return;
            var r = await _web.ExecuteScriptAsync($"highlight({JsonSerializer.Serialize(_search.Text.Trim())})");
            int n = int.TryParse(r, out var v) ? v : 0;
            _matches.Text = _search.Text.Trim().Length == 0 ? "" : n == 0 ? "No matches" : $"{n} match{(n == 1 ? "" : "es")}";
        };
        _ = InitAsync();
    }

    private async Task InitAsync()
    {
        await _web.EnsureCoreWebView2Async();
        var core = _web.CoreWebView2;
        core.Settings.AreDevToolsEnabled = false;
        core.Settings.IsStatusBarEnabled = false;
        core.NavigationStarting += (_, e) =>
        {
            var uri = e.Uri ?? "";
            if (uri.StartsWith("data:") || uri.StartsWith("about:")) return;
            e.Cancel = true;
            if (uri.StartsWith("http://") || uri.StartsWith("https://")) Links.Open(new Uri(uri));
            else if (Regex.Match(uri, @"([\w.-]+\.md)$") is { Success: true } m)
                Links.Open(new Uri(Links.Repo + "/blob/main/docs/" + m.Groups[1].Value));
        };
        core.NewWindowRequested += (_, e) => { e.Handled = true; Links.Open(new Uri(e.Uri)); };
        core.NavigationCompleted += async (_, _) =>
        {
            _ready = true;
            var json = await _web.ExecuteScriptAsync(
                "Array.from(document.querySelectorAll('h2,h3')).map(h => [h.tagName, h.id, h.textContent])");
            _ids.Clear();
            _toc.Items.Clear();
            foreach (var row in JsonDocument.Parse(json).RootElement.EnumerateArray())
            {
                var tag = row[0].GetString();
                _ids.Add(row[1].GetString() ?? "");
                _toc.Items.Add(new TextBlock
                {
                    Text = row[2].GetString(),
                    Margin = new Thickness(tag == "H3" ? 14 : 0, 0, 0, 0),
                    FontSize = tag == "H3" ? 12 : 13,
                    Opacity = tag == "H3" ? 0.8 : 1,
                    TextTrimming = TextTrimming.CharacterEllipsis,
                });
            }
            if (_pending is { } p) { _pending = null; Jump(p); }
        };
        core.NavigateToString(BuildHtml());
    }

    private void Jump(string id)
    {
        if (!_ready) { _pending = id; return; }
        _ = _web.ExecuteScriptAsync($"(function(){{var e=document.getElementById({JsonSerializer.Serialize(id)}); if(e) e.scrollIntoView();}})()");
    }

    // MARK: Content

    private static string LoadManual()
    {
        foreach (var p in new[] { Path.Combine(AppContext.BaseDirectory, "MANUAL.md"), Path.Combine(AppContext.BaseDirectory, "docs", "MANUAL.md") })
            if (File.Exists(p)) return File.ReadAllText(p);
        return "# Sonance Manual\n\nThe manual file (MANUAL.md) is missing from this installation. Read it online at " + Links.Repo + "/blob/main/docs/MANUAL.md";
    }

    /// <summary>Converts Mac key names inside &lt;kbd&gt; to Windows ones (⇧⌘L → Ctrl+Shift+L).</summary>
    public static string WindowsKeys(string md) =>
        Regex.Replace(md, "<kbd>(.*?)</kbd>", m => "<kbd>" + WindowsKey(m.Groups[1].Value) + "</kbd>");

    public static string WindowsKey(string k)
    {
        if (k == "⌘?") return "F1";
        bool ctrl = false, alt = false, shift = false;
        int i = 0;
        for (; i < k.Length; i++)
        {
            if (k[i] is '⌘' or '⌃') ctrl = true;
            else if (k[i] == '⌥') alt = true;
            else if (k[i] == '⇧') shift = true;
            else break;
        }
        var rest = k[i..].Replace("←", "Left").Replace("→", "Right").Replace("↑", "Up").Replace("↓", "Down");
        var parts = new List<string>();
        if (ctrl) parts.Add("Ctrl");
        if (alt) parts.Add("Alt");
        if (shift) parts.Add("Shift");
        if (rest.Length > 0) parts.Add(rest);
        return parts.Count == 0 ? k : string.Join("+", parts);
    }

    private static string BuildHtml()
    {
        var md = WindowsKeys(LoadManual());
        // Images are relative to docs/ on GitHub and are not shipped; drop them.
        md = Regex.Replace(md, @"!\[[^\]]*\]\([^)]*\)", "");
        var pipeline = new MarkdownPipelineBuilder()
            .UsePipeTables()
            .UseAutoIdentifiers(Markdig.Extensions.AutoIdentifiers.AutoIdentifierOptions.GitHub)
            .UseAutoLinks()
            .UseEmphasisExtras()
            .Build();
        var body = Markdown.ToHtml(md, pipeline);
        var sb = new StringBuilder();
        sb.Append("<!DOCTYPE html><html><head><meta charset='utf-8'><style>").Append(Css).Append("</style><script>").Append(Js).Append("</script></head><body>");
        sb.Append(body);
        sb.Append("</body></html>");
        return sb.ToString();
    }

    private const string Css = """
        :root { color-scheme: light dark; }
        body { font: 14px/1.6 "Segoe UI Variable Text", "Segoe UI", sans-serif; max-width: 820px; margin: 0 auto; padding: 24px 36px 80px; color: #1b1b1f; background: transparent; }
        h1 { font-size: 28px; margin: 8px 0 12px; }
        h2 { font-size: 21px; margin-top: 36px; padding-top: 8px; border-top: 1px solid #8884; }
        h3 { font-size: 16px; margin-top: 24px; }
        a { color: #5b4bd8; }
        code { font: 13px Consolas, monospace; background: #8882; padding: 1px 4px; border-radius: 4px; }
        pre { background: #8881; padding: 10px 12px; border-radius: 6px; overflow-x: auto; }
        pre code { background: none; padding: 0; }
        kbd { font: 12px "Segoe UI", sans-serif; border: 1px solid #8888; border-bottom-width: 2px; border-radius: 4px; padding: 0 5px; background: #8881; white-space: nowrap; }
        table { border-collapse: collapse; margin: 10px 0; width: 100%; }
        th, td { border: 1px solid #8885; padding: 5px 9px; text-align: left; vertical-align: top; }
        th { background: #8881; }
        blockquote { margin: 12px 0; padding: 6px 14px; border-left: 4px solid #5b4bd8; background: #5b4bd811; border-radius: 0 6px 6px 0; }
        mark.hl { background: #ffe066; color: #000; border-radius: 2px; }
        @media (prefers-color-scheme: dark) { body { color: #e6e6ea; } a { color: #a79cff; } }
        """;

    private const string Js = """
        function highlight(q) {
          document.querySelectorAll('mark.hl').forEach(m => m.replaceWith(document.createTextNode(m.textContent)));
          document.body.normalize();
          if (!q) return 0;
          const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          const nodes = [];
          while (walker.nextNode()) nodes.push(walker.currentNode);
          const ql = q.toLowerCase();
          let first = null, n = 0;
          for (const node of nodes) {
            const text = node.nodeValue, lower = text.toLowerCase();
            let idx = lower.indexOf(ql);
            if (idx < 0) continue;
            const frag = document.createDocumentFragment();
            let last = 0;
            while (idx >= 0) {
              frag.appendChild(document.createTextNode(text.slice(last, idx)));
              const m = document.createElement('mark');
              m.className = 'hl';
              m.textContent = text.slice(idx, idx + q.length);
              frag.appendChild(m);
              if (!first) first = m;
              n++;
              last = idx + q.length;
              idx = lower.indexOf(ql, last);
            }
            frag.appendChild(document.createTextNode(text.slice(last)));
            node.replaceWith(frag);
          }
          if (first) first.scrollIntoView({ block: 'center' });
          return n;
        }
        """;
}
