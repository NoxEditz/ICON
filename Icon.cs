using System;
using System.Collections;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Net;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;

class App : Form {
    static readonly Color Ink = Color.FromArgb(28, 33, 48), Paper = Color.FromArgb(232, 236, 244), Mint = Color.FromArgb(126, 224, 190);
    static readonly string KeyFile = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "icon-key.txt");
    TextBox key = new TextBox { UseSystemPasswordChar = true, Width = 420 }, query = new TextBox { Width = 300 };
    ComboBox source = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Width = 120 };
    ComboBox matches = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Width = 420 };
    FlowLayoutPanel icons = new FlowLayoutPanel { Dock = DockStyle.Fill, AutoScroll = true };
    Label status = new Label { AutoSize = true, Text = "Choose a game folder." };
    List<int> ids = new List<int>();
    string folder;
    int run; // newer searches make older ones stop

    App() {
        Text = "ICON"; ClientSize = new Size(620, 640); BackColor = Ink; ForeColor = Paper; Font = new Font("Segoe UI", 10);
        var top = new FlowLayoutPanel { Dock = DockStyle.Top, AutoSize = true, Padding = new Padding(8) };
        var pick = Btn("Choose a game folder", 580, 64);
        var find = Btn("Search", 90, 28);
        var own = Btn("Use my own image", 160, 28);
        source.Items.AddRange(new object[] { "SteamGridDB", "Web" }); source.SelectedIndex = 0;
        if (File.Exists(KeyFile)) key.Text = File.ReadAllText(KeyFile);
        key.Leave += (s, e) => File.WriteAllText(KeyFile, key.Text.Trim());
        top.Controls.AddRange(new Control[] { new Label { Text = "API key", AutoSize = true }, key, pick, query, source, find, matches, own, status });
        Controls.Add(icons); Controls.Add(top);
        pick.Click += (s, e) => {
            using (var d = new FolderBrowserDialog()) {
                if (d.ShowDialog() != DialogResult.OK) return;
                folder = d.SelectedPath; pick.Text = folder;
                query.Text = Regex.Replace(Path.GetFileName(folder), @"\[.*?\]|\(.*?\)|\bv\d.*$|[._]", " ").Trim();
                Search(0);
            }
        };
        find.Click += (s, e) => Search(0);
        AcceptButton = find;
        source.SelectedIndexChanged += (s, e) => { if (folder != null) Search(0); };
        matches.SelectionChangeCommitted += (s, e) => Search(ids[matches.SelectedIndex]);
        own.Click += (s, e) => {
            using (var d = new OpenFileDialog { Filter = "PNG or ICO|*.png;*.ico" }) {
                if (folder == null || d.ShowDialog() != DialogResult.OK) return;
                var b = Read(File.ReadAllBytes(d.FileName));
                if (b == null) status.Text = "That image has no transparency or can't be read."; else Apply(b);
            }
        };
    }

    Button Btn(string text, int w, int h) {
        return new Button { Text = text, Width = w, Height = h, FlatStyle = FlatStyle.Flat, BackColor = Mint, ForeColor = Ink };
    }

    static byte[] Get(string url, string key) {
        var r = (HttpWebRequest)WebRequest.Create(url);
        r.Timeout = 10000; r.UserAgent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
        if (key != null) r.Headers["Authorization"] = "Bearer " + key;
        using (var res = r.GetResponse()) using (var m = new MemoryStream()) { res.GetResponseStream().CopyTo(m); return m.ToArray(); }
    }

    static IEnumerable<Dictionary<string, object>> Api(string path, string key) {
        var text = System.Text.Encoding.UTF8.GetString(Get("https://www.steamgriddb.com/api/v2/" + path, key));
        var json = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(text);
        return ((IEnumerable)json["data"]).Cast<Dictionary<string, object>>().ToList();
    }

    // Returns a transparent image fitted to a 256px square, or null.
    static Bitmap Read(byte[] d) {
        try {
            Bitmap src;
            if (d.Length > 22 && d[0] == 0 && d[2] == 1) { // .ico: take the largest entry
                int best = Enumerable.Range(0, BitConverter.ToUInt16(d, 4)).Select(i => 6 + i * 16)
                    .OrderByDescending(o => d[o] == 0 ? 256 : d[o]).ThenByDescending(o => BitConverter.ToUInt16(d, o + 6)).First();
                int size = BitConverter.ToInt32(d, best + 8), at = BitConverter.ToInt32(d, best + 12), side = d[best] == 0 ? 256 : d[best];
                if (d[at] == 0x89) src = new Bitmap(new MemoryStream(d, at, size));
                else src = new Icon(new MemoryStream(d), side, side).ToBitmap();
            } else src = new Bitmap(new MemoryStream(d));
            bool clear = false;
            for (int y = 0; y < src.Height && !clear; y += 2)
                for (int x = 0; x < src.Width && !clear; x += 2) clear = src.GetPixel(x, y).A < 250;
            if (!clear) return null;
            var square = new Bitmap(256, 256);
            float k = 256f / Math.Max(src.Width, src.Height);
            using (var g = Graphics.FromImage(square))
                g.DrawImage(src, (256 - src.Width * k) / 2, (256 - src.Height * k) / 2, src.Width * k, src.Height * k);
            return square;
        } catch { return null; }
    }

    async void Search(int id) {
        int mine = ++run;
        string k = key.Text.Trim(), q = query.Text.Trim(), name = Uri.EscapeDataString(q);
        bool web = source.SelectedIndex == 1;
        if (!web && k == "") { status.Text = "Paste your SteamGridDB API key first."; return; }
        icons.Controls.Clear(); status.Text = "Searching...";
        if (id == 0) { matches.Items.Clear(); ids.Clear(); }
        try {
            List<string> urls;
            if (web) {
                var page = await Task.Run(() => System.Text.Encoding.UTF8.GetString(Get(
                    "https://www.bing.com/images/search?qft=+filterui:photo-transparent&q=" + name + "+game+icon+png", null)));
                urls = Regex.Matches(page, "murl&quot;:&quot;(.*?)&quot;").Cast<Match>().Select(m => WebUtility.HtmlDecode(m.Groups[1].Value)).ToList();
            } else {
                if (id == 0) {
                    var games = await Task.Run(() => Api("search/autocomplete/" + name, k));
                    if (mine != run) return;
                    foreach (var g in games) { ids.Add((int)g["id"]); matches.Items.Add(g["name"]); }
                    if (ids.Count == 0) { status.Text = "No game found. Edit the name."; return; }
                    id = ids[0]; matches.SelectedIndex = 0;
                }
                var found = await Task.Run(() => Api("icons/game/" + id + "?mimes=image/vnd.microsoft.icon&types=static", k));
                urls = found.Select(i => (string)i["url"]).ToList();
            }
            var jobs = urls.Take(40).Select(u => Task.Run(() => { try { return Read(Get(u, null)); } catch { return null; } })).ToList();
            foreach (var job in jobs) {
                var image = await job;
                if (mine != run) return;
                if (image == null) continue;
                var b = new Button { Width = 88, Height = 88, FlatStyle = FlatStyle.Flat, BackgroundImage = image, BackgroundImageLayout = ImageLayout.Zoom };
                b.Click += (s, e) => Apply(image);
                icons.Controls.Add(b);
            }
            status.Text = icons.Controls.Count > 0 ? "Click an icon to apply it." : "No transparent icons found.";
        } catch (Exception ex) { if (mine == run) status.Text = ex.Message; }
    }

    void Apply(Bitmap image) {
        try {
            var png = new MemoryStream(); image.Save(png, ImageFormat.Png);
            string name = "folder-" + DateTime.Now.Ticks + ".ico", ico = Path.Combine(folder, name), ini = Path.Combine(folder, "desktop.ini");
            using (var w = new BinaryWriter(File.Create(ico))) { // ICO header around the PNG
                w.Write(new byte[] { 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0 });
                w.Write((int)png.Length); w.Write(22); w.Write(png.ToArray());
            }
            File.SetAttributes(ico, FileAttributes.Hidden);
            if (File.Exists(ini)) {
                File.SetAttributes(ini, FileAttributes.Normal);
                if (!File.Exists(ini + ".bak")) File.Copy(ini, ini + ".bak");
            }
            File.WriteAllText(ini, "[.ShellClassInfo]\r\nIconResource=" + name + ",0\r\n");
            File.SetAttributes(ini, FileAttributes.Hidden | FileAttributes.System);
            new DirectoryInfo(folder).Attributes |= FileAttributes.ReadOnly;
            try { System.Diagnostics.Process.Start("ie4uinit.exe", "-show"); } catch { }
            status.Text = "Icon applied.";
        } catch (Exception ex) { status.Text = "Could not apply: " + ex.Message; }
    }

    [STAThread]
    static void Main() {
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
        ServicePointManager.DefaultConnectionLimit = 8;
        Application.EnableVisualStyles();
        Application.Run(new App());
    }
}
