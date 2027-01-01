// SPDX-License-Identifier: AGPL-3.0-only
// PhoneRadio: plays a paired phone's Bluetooth music on this PC and makes it audible only while
// the game's radio is on the "phone" station. Talks only to YouTube/Google and lrclib.net (lyrics). No admin rights.
// It reads lines the phone_radio.luau script writes to the game's vise.log.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Windows.Devices.Enumeration;
using Windows.Media.Audio;
using Windows.Media.Control;

static class Program {
    public static readonly string Here = AppDomain.CurrentDomain.BaseDirectory;
    // Inside the game's plugins folder this is a mod: the game starts it, nothing is shown, and what it keeps
    // (the YouTube login, settings) goes to the user's own folder, never into the mod.
    public static readonly bool IsMod = Here.IndexOf("\\plugins\\", StringComparison.OrdinalIgnoreCase) >= 0;
    // The panel drawn inside the game (phone_radio.asi) is there: it picks the songs and the game's radio gives the sound. This is the player then, and nothing else.
    public static readonly bool Engine = Environment.GetEnvironmentVariable("PHONERADIO_ENGINE") == "1" || IsMod && File.Exists(Path.Combine(Here, "..", "phone_radio.asi"));
    public static readonly string Dir = Directory.Exists(Path.Combine(Here, "youtube-profile")) ? Here : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "PhoneRadio");
    public static string Text(string name) { using (var s = typeof(Program).Assembly.GetManifestResourceStream(name)) using (var r = new StreamReader(s, Encoding.UTF8)) return r.ReadToEnd(); }
    // For trying a build beside a running one.
    static bool Trial { get { bool t = Environment.GetEnvironmentVariable("PHONERADIO_TRIAL") == "1"; if (t) RemoteServer.Port = 8799; return t; } }
    static byte[] Bytes(string name) { using (var s = typeof(Program).Assembly.GetManifestResourceStream(name)) { if (s == null) return null; var b = new byte[s.Length]; int n = 0; while (n < b.Length) n += s.Read(b, n, b.Length - n); return b; } }
    public static void Log(string s) {
        try { File.AppendAllText(Path.Combine(Dir, "phone-radio.log"), DateTime.Now.ToString("HH:mm:ss ") + s + "\r\n"); } catch { }
    }
    [STAThread] static int Main(string[] a) {
        Directory.CreateDirectory(Dir); AppDomain.CurrentDomain.AssemblyResolve += (s, e) => { var b = Bytes(new System.Reflection.AssemblyName(e.Name).Name + ".dll"); return b == null ? null : System.Reflection.Assembly.Load(b); };
        return Real(a);
    }
    static void Loader() {   // Microsoft's own part that has to be a file
        string d = Path.Combine(Dir, "webview2"), f = Path.Combine(d, "WebView2Loader.dll"); Directory.CreateDirectory(d); var b = Bytes("WebView2Loader.dll"); if (!File.Exists(f) || new FileInfo(f).Length != b.Length) File.WriteAllBytes(f, b); Microsoft.Web.WebView2.Core.CoreWebView2Environment.SetLoaderDllFolderPath(d);
    }
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)] static int Real(string[] a) {
        Loader();
        if (a.Length > 0 && a[0] == "--check") return Check(a.Length > 1 ? a[1] : null);
        if (a.Length > 0 && a[0] == "--test") return Test();
        // --game: one icon for everything. Opens the game as its launcher's Play button does, and the music with it.
        bool auto = a.Length > 0 && a[0] == "--game"; if (auto) Game_.Launch(); auto |= IsMod || Engine;
        if (a.Length > 1 && a[0] == "--where") { File.WriteAllText(a[1], "open " + Game_.Open + " log " + Game_.Log); return 0; }
        if (a.Length > 2 && (a[0] == "--install" || a[0] == "--remove")) { File.WriteAllText(a[2], Game_.Install(a[1], a[0] == "--install")); return 0; }
        bool first; using (var m = new Mutex(true, "PhoneRadioSingle" + (Trial ? "Trial" : ""), out first)) {
            if (!first) return 0;
            try { File.Delete(Path.Combine(Dir, "phone-radio.log")); } catch { }
            Application.EnableVisualStyles(); Application.Run(new Main_(auto)); }
        return 0;
    }
    // Off-screen test: player and remote page on this PC only, nothing shown.
    static int Test() {
        { var a0 = new Rectangle(0, 0, 1920, 1080); using (var b0 = new Bitmap(1920, 1080)) using (var g0 = Graphics.FromImage(b0)) { g0.Clear(Color.FromArgb(120, 140, 110)); using (var c0 = Osd.Card(Osd.CardArea(a0, "map", 1f).Size, "ร้อยบาร์ (Remix) ชื่อยาวมากจนต้องตัดท้าย", "1MILL", 0.4f, true, null, 70)) g0.DrawImage(c0, Osd.CardArea(a0, "map", 1f)); using (var c1 = Osd.Line(Osd.LineArea(a0).Size, "เนื้อเพลงทดสอบ ที่นี่ น้ำ ปั๊ม กู่", 1f)) g0.DrawImage(c1, Osd.LineArea(a0)); b0.Save(Path.Combine(Dir, "test-osd.png")); } }
        if (Environment.GetCommandLineArgs().Length > 2) return 0;   // picture only
        new Lyrics().For("x", "SaWaDiKa", "LISA", 189); RemoteServer.Port = 8788; var y = new Player("test-profile") { WindowState = FormWindowState.Minimized, ShowInTaskbar = false }; var s = new RemoteServer(() => y, x => { }, () => "\"vol\":10,\"note\":\"test\"", () => { }); s.SetChannel = (n, id, name) => { Log("test channel " + n + " " + id + " " + name); return true; }; s.Start(true); s.Stop(); s.Start(true);
        var t = new System.Windows.Forms.Timer { Interval = 200 }; int end = Environment.TickCount + 60000; t.Tick += delegate { y.Volume(0f); if (Environment.TickCount > end || File.Exists(Path.Combine(Dir, "test-stop"))) Application.Exit(); }; t.Start(); y.Show(); Application.Run(); s.Stop(); return 0;
    }
    static int Check(string outFile) {
        var sb = new StringBuilder();
        try {
            sb.AppendLine("selector: " + AudioPlaybackConnection.GetDeviceSelector());
            var names = new List<string>(); foreach (var d in Devices.Find()) { names.Add(d.Name); sb.AppendLine("device: " + d.Name); } Sessions.Find(names);
            sb.AppendLine("sessions:"); foreach (var s in Sessions.List()) sb.AppendLine("  " + s);
            sb.AppendLine("media:"); foreach (var s in Remote.List()) sb.AppendLine("  " + s); sb.AppendLine("ok");
        } catch (Exception e) { sb.AppendLine("ERROR " + e); }
        File.WriteAllText(outFile ?? Path.Combine(Dir, "check.txt"), sb.ToString(), Encoding.UTF8);
        return 0;
    }
}

static class Devices {
    public static List<DeviceInformation> Find() {
        var r = new List<DeviceInformation>();
        var t = DeviceInformation.FindAllAsync(AudioPlaybackConnection.GetDeviceSelector()).AsTask();
        if (!t.Wait(8000)) throw new TimeoutException("device search timed out");
        foreach (var d in t.Result) r.Add(d);
        return r;
    }
}

// The station state, read from the tail of vise.log.
class GameState {
    const string Mark = "[phone-radio] at=", Made = "[phone-radio] station ";
    readonly List<string> codes = new List<string>(); public int Channel, Way, Stars; public bool Talk, Night; public string Car = "-";   // Channel: 1..3 while on one of ours, else 0
    public readonly List<int> Keys = new List<int>();
    long pos; int tuned; bool first = true; public string Note = "";
    public bool GameOpen { get { return Game_.Open; } }
    public int Level() {
        if (!GameOpen) { tuned = 0; pos = 0; codes.Clear(); Channel = 0; Note = Set.L("เกมปิดอยู่: เพลงดังปกติ", "Game closed: music plays normally"); return 100; }
        try {
            string path = Game_.Log; if (path == "") return tuned; using (var f = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)) {
                if (f.Length < pos) { pos = 0; tuned = 0; codes.Clear(); Channel = 0; }   // a new run replaced the log
                f.Position = pos; var b = new byte[f.Length - pos]; int n = f.Read(b, 0, b.Length);
                string s = Encoding.UTF8.GetString(b, 0, n); int cut = s.LastIndexOf('\n');
                if (cut >= 0) {
                    pos += Encoding.UTF8.GetByteCount(s.Substring(0, cut + 1));
                    int i = s.LastIndexOf(Mark, cut, StringComparison.Ordinal);
                    if (!first) for (int k = s.IndexOf("[phone-radio] key=", StringComparison.Ordinal); k >= 0 && k < cut; k = s.IndexOf("[phone-radio] key=", k + 18, StringComparison.Ordinal)) { var mk = System.Text.RegularExpressions.Regex.Match(s.Substring(k + 18, Math.Min(8, s.Length - k - 18)), "^(\\d+)(r?);"); int a = mk.Success ? Set.Action(int.Parse(mk.Groups[1].Value)) : 0; if (a > 0 && (mk.Groups[2].Value == "" || a == 4 || a == 5)) Keys.Add(a); }
                    first = false;
                    for (int k = s.IndexOf(Made, StringComparison.Ordinal); k >= 0 && k < cut; k = s.IndexOf(Made, k + 1, StringComparison.Ordinal)) { var mk = System.Text.RegularExpressions.Regex.Match(s.Substring(k, Math.Min(80, s.Length - k)), "key=0x([0-9A-Fa-f]+)"); if (mk.Success) { string code = Convert.ToUInt32(mk.Groups[1].Value, 16).ToString(); if (!codes.Contains(code)) { codes.Add(code); Program.Log("channel " + codes.Count + " code " + code); } } }
                    if (i >= 0) { var at = System.Text.RegularExpressions.Regex.Match(s.Substring(i + Mark.Length, Math.Min(30, s.Length - i - Mark.Length)), "^(\\d+),(\\d+),(-?\\d+);"); if (at.Success) { Channel = codes.IndexOf(at.Groups[1].Value) + 1; tuned = Channel > 0 ? Math.Min(100, int.Parse(at.Groups[2].Value)) : 0; Way = int.Parse(at.Groups[3].Value); } }
                    int cx = s.LastIndexOf("[phone-radio] ctx=", cut, StringComparison.Ordinal); if (cx >= 0) { var m = System.Text.RegularExpressions.Regex.Match(s.Substring(cx + 18, Math.Min(60, s.Length - cx - 18)), "^(\\d),(\\d),(\\d),([-\\w]*);"); if (m.Success) { Talk = m.Groups[1].Value == "1"; Stars = m.Groups[2].Value[0] - '0'; Night = m.Groups[3].Value == "1"; Car = m.Groups[4].Value; } }
                }
            }
        } catch (IOException) { }
        Note = tuned == 100 ? Set.L("อยู่ช่องเพลง: ปุ่มในเกมใช้ได้", "On the music station: in-game keys work") : tuned > 0 ? Set.L("อยู่ใกล้รถ: เพลงเบาลง", "Near the car: music is quieter") : Set.L("ไม่ได้อยู่ช่องของเรา: เงียบ", "Not on our station: silent");
        return tuned;
    }
}

class Main_ : Form {
    readonly ComboBox box = new ComboBox { Left = 12, Top = 12, Width = 250, DropDownStyle = ComboBoxStyle.DropDownList };
    readonly Button find = new Button { Left = 268, Top = 11, Width = 70, Text = Set.L("ค้นหา", "Search") };
    readonly Button go = new Button { Left = 12, Top = 44, Width = 326, Height = 32, Text = Set.L("เริ่ม", "Start") };
    readonly TrackBar vol = new TrackBar { Left = 6, Top = 104, Width = 336, Maximum = 100, Value = 70, TickFrequency = 10 };
    readonly Label volText = new Label { Left = 12, Top = 84, Width = 326 };
    readonly Label state = new Label { Left = 12, Top = 152, Width = 326, Height = 60 };
    readonly System.Windows.Forms.Timer tick = new System.Windows.Forms.Timer { Interval = 60 };
    readonly GameState game = new GameState();
    readonly Button link = new Button { Left = 12, Top = 214, Width = 326, Height = 30, Text = Set.L("เปิดปุ่มข้ามเพลง (ทำครั้งเดียว)", "Turn on skip buttons (once)") };
    readonly Ams ams;
    List<DeviceInformation> devs = new List<DeviceInformation>();
    AudioPlaybackConnection conn; float level = 0; string status = Set.L("ยังไม่ได้ต่อ", "Not connected"); int seen = -1, look, beat; float sent = -1; bool warned; string phone = "";

    readonly bool auto; bool gameSeen; int gameGone;
    public Main_(bool withGame) {
        auto = withGame; if (auto) { WindowState = FormWindowState.Minimized; ShowInTaskbar = false; }
        if (auto && !Program.Engine) { var tray = new NotifyIcon { Icon = SystemIcons.Application, Text = Set.L("วิทยุ GTA", "GTA Radio"), Visible = true }; tray.Click += delegate { Show(); ShowInTaskbar = true; WindowState = FormWindowState.Normal; Activate(); }; FormClosed += delegate { tray.Dispose(); }; }
        Text = Set.L("เพลงจากมือถือ", "Music from phone"); ClientSize = new Size(350, 330); FormBorderStyle = FormBorderStyle.FixedSingle; MaximizeBox = false;
        Font = new Font("Segoe UI", 9f);
        Controls.AddRange(new Control[] { box, find, go, volText, vol, state, sub, addr, phoneOk, put, take }.Where(c => !Program.IsMod || (c != put && c != take)).ToArray());
        ams = new Ams(pin => (bool)Invoke(new Func<bool>(() => MessageBox.Show(this, Set.L("เลขนี้ตรงกับบน iPhone ไหม?\n\n", "Does this number match the one on the iPhone?\n\n") + pin, Set.L("จับคู่ iPhone", "Pair iPhone"), MessageBoxButtons.YesNo) == DialogResult.Yes)));
        link.Click += delegate { string n = box.SelectedIndex >= 0 && box.SelectedIndex < devs.Count ? devs[box.SelectedIndex].Name : Saved(); if (n == "") { status = Set.L("เลือกมือถือก่อน", "Choose a phone first"); return; } ams.Link(n); };
        find.Click += delegate { Search(); }; go.Click += delegate { Toggle(); };
        vol.ValueChanged += delegate { ShowVol(); }; ShowVol();
        tick.Tick += delegate { Step(); };
        put.Click += delegate { Game_.Ask(this, true); }; take.Click += delegate { Game_.Ask(this, false); };
        phoneOk.Checked = Set.Get("phone") == "1"; phoneOk.CheckedChanged += delegate { Set.Put("phone", phoneOk.Checked ? "1" : "0"); };
        Shown += delegate { Search(); tick.Start(); if (auto) { box.SelectedIndex = devs.Count; StartOwn(); BeginInvoke(new Action(Hide)); } };
        FormClosed += delegate { tick.Stop(); if (yt != null) yt.Close(); if (srv != null) srv.Stop(); Close_(); };
    }
    // The keys are read inside the game by phone_radio.luau; Windows hotkeys do not get past the game.
    bool muted;
    void Pressed(int id) {
        if (Program.Engine) return;
        if (id == 4) { vol.Value = Math.Min(100, vol.Value + 5); return; }
        if (id == 5) { vol.Value = Math.Max(0, vol.Value - 5); return; }
        if (id == 6) { if (yt != null && srv != null) panel.Toggle("http://127.0.0.1:" + RemoteServer.Port + "/" + srv.Key); return; }
        if (yt != null) { paused = false; yt.Tell(id == 1 ? "next" : id == 2 ? "prev" : "toggle"); return; }
        if (Sessions.App != null) { paused = false; Remote.Ask(id); Program.Log("key " + id + " to the pc player"); return; }
        bool viaPhone = ams.Send(id), sent = viaPhone || Remote.Send(id);
        if (id == 3 && !viaPhone) muted = !muted;   // the phone does not obey: at least be silent
        if (viaPhone) muted = false;
        Program.Log("key " + id + " sent " + sent);
    }
    // The phone's name, kept so that it can be linked again after both sides forgot each other.
    static readonly string NameFile = Path.Combine(Program.Dir, "phone-name.txt");
    static string Saved() { try { return File.ReadAllText(NameFile).Trim(); } catch { return ""; } }
    void ShowVol() { volText.Text = Set.L("ความดังเพลง ", "Music volume ") + vol.Value + "%"; }
    void Search() {
        try {
            devs = Devices.Find(); box.Items.Clear(); foreach (var d in devs) box.Items.Add(d.Name); foreach (var p in Pc) box.Items.Add(p[0]); box.SelectedIndex = devs.Count;
            status = devs.Count > 0 ? Set.L("เจอ ", "Found ") + devs.Count + Set.L(" เครื่อง เลือกแล้วกดต่อ", " device(s). Choose one and connect") : Set.L("ไม่เจอมือถือ เลือกเล่นจากคอมแทนได้", "No phone found. You can play from this PC instead");
        } catch (Exception e) { status = Set.L("ค้นหาไม่ได้: ", "Search failed: ") + e.Message; Program.Log("search " + e); }
    }
    // Music played on this PC: a browser window that Windows can skip and pause.
    static readonly string[][] Pc = { new[] { Set.L("YouTube Music + มือถือคุมได้", "YouTube Music + phone remote"), "" }, new[] { Set.L("คอม: YouTube Music (Edge)", "PC: YouTube Music (Edge)"), "msedge" }, new[] { Set.L("คอม: YouTube Music (Chrome)", "PC: YouTube Music (Chrome)"), "chrome" } };
    int quiet; bool paused; int poll;
    // Our own player: the phone, the panel in the game and the keys all work it.
    Player yt; RemoteServer srv; readonly Panel_ panel = new Panel_(); readonly Osd osd = new Osd(), card = new Osd(); volatile Image art; string artFor = ""; readonly Lyrics words = new Lyrics(); string songId = "?"; int stateAt, stateMs;
    readonly CheckBox sub = new CheckBox { Left = 12, Top = 250, Width = 326, Checked = true, Text = Set.L("โชว์เนื้อเพลงในเกม", "Show lyrics in the game") };
    readonly TextBox addr = new TextBox { Left = 12, Top = 278, Width = 326, ReadOnly = true, BorderStyle = BorderStyle.None };
    readonly Button put = new Button { Left = 12, Top = 214, Width = 160, Height = 30, Text = Set.L("ลงม็อดในเกม...", "Install mod...") }, take = new Button { Left = 178, Top = 214, Width = 160, Height = 30, Text = Set.L("ถอดม็อด...", "Remove mod...") };
    readonly CheckBox phoneOk = new CheckBox { Left = 12, Top = 300, Width = 326, Text = Set.L("ให้มือถือคุมได้ (ผ่าน Wi-Fi เดียวกัน)", "Allow phone remote (same Wi-Fi)") }; string phoneNow = "";
    // Off: the page answers this PC only, for the panel in the game.
    void Listen() {
        phoneNow = Set.Get("phone"); srv.Stop(); try { srv.Start(phoneNow == "0"); addr.Text = phoneNow == "0" ? Set.L("ปิดรีโมตมือถืออยู่", "Phone remote is off") : "http://" + RemoteServer.Address() + ":" + RemoteServer.Port + "/" + srv.Key; }
        catch (Exception e) { addr.Text = Set.L("เปิดรีโมตไม่ได้: ", "Could not start the remote: ") + e.Message; Program.Log("remote " + e.Message); } if (phoneOk.Checked != (phoneNow == "1")) phoneOk.Checked = phoneNow == "1";
    }
    // The song and place to go on from next time.
    static readonly string LastFile = Path.Combine(Program.Dir, "last-song.txt"); int savedAt;
    void StartOwn() {
        yt = new Player { Quiet = auto }; yt.FormClosed += delegate { yt = null; if (srv != null) srv.Stop(); osd.Paint_(null, Rectangle.Empty, null); card.Paint_(null, Rectangle.Empty, null); go.Text = Set.L("เริ่ม", "Start"); status = Set.L("ปิดตัวเล่นแล้ว", "Player closed"); }; yt.Show();
        try { if (srv == null) srv = new RemoteServer(() => yt, x => BeginInvoke(new Action(() => vol.Value = x)), () => "\"addr\":\"" + (phoneNow == "1" ? "http://" + RemoteServer.Address() + ":" + RemoteServer.Port + "/" + srv.Key : "") + "\",\"set\":" + Set.Json() + ",\"ch\":" + new System.Web.Script.Serialization.JavaScriptSerializer().Serialize(new[] { "", "", list[2] == "" ? "" : named[2], list[3] == "" ? "" : named[3], list[4] == "" ? "" : named[4], list[5] == "" ? "" : named[5] }) + ",\"vol\":" + volNow + ",\"note\":" + new System.Web.Script.Serialization.JavaScriptSerializer().Serialize(game.Note), () => BeginInvoke(new Action(() => panel.Close_(true)))); LoadChannels(); srv.Login = () => BeginInvoke(new Action(() => { panel.Close_(false); yt.Login(); })); srv.SetChannel = (n, id, name) => (bool)Invoke(new Func<bool>(() => SetChannel(n, id, name))); Listen(); try { var l = File.ReadAllText(LastFile).Trim(); if (System.Text.RegularExpressions.Regex.IsMatch(l, "^[A-Za-z0-9_-]{6,20},[A-Za-z0-9_-]*,\\d+$")) { left[1] = l; onNow = 0; } } catch { } if (auto) onNow = 0; }
        catch (Exception e) { addr.Text = Set.L("เปิดรีโมตไม่ได้: ", "Could not start the remote: ") + e.Message; Program.Log("remote " + e); }
        go.Text = Set.L("เลิกใช้", "Stop"); ams.Note = ""; paused = false; status = Set.L("ครั้งแรก: ล็อกอิน YouTube ในหน้าต่างใหม่", "First time: sign in to YouTube in the new window");
    }
    void GetArt(string id) {
        if (id == artFor || id == "" || !System.Text.RegularExpressions.Regex.IsMatch(id, "^[A-Za-z0-9_-]{6,20}$")) return; artFor = id; art = null;
        ThreadPool.QueueUserWorkItem(delegate { try { System.Net.ServicePointManager.SecurityProtocol |= System.Net.SecurityProtocolType.Tls12; using (var w = new System.Net.WebClient()) { var m = Image.FromStream(new MemoryStream(w.DownloadData("https://i.ytimg.com/vi/" + id + "/mqdefault.jpg"))); if (artFor == id) art = m; } } catch (Exception e) { Program.Log("cover " + e.GetBaseException().Message); } });
    }
    // Channels 2 and 3 each keep a playlist; every channel remembers its song and place.
    static readonly string ChannelFile = Path.Combine(Program.Dir, "channels.txt");
    readonly string[] list = { null, "", "LM", "", "", "" }, named = { null, "", Set.L("เพลงที่ชอบ", "Liked songs"), "", "", "" }; readonly string[] left = new string[6]; readonly Dictionary<string, string> carMusic = new Dictionary<string, string>(); string carNow = "-"; int onNow = 1, wantCh = 1, since, lastStars; float duck = 1; string fxNow = "0,0";
    // What should play: being chased comes first, night music only on the free channel.
    int Mood(int ch, int now) { if (game.Stars >= 2) lastStars = now; bool chased = game.Stars >= 2 || lastStars != 0 && game.Stars > 0 || lastStars != 0 && now - lastStars < 8000; if (ch > 0 && chased && list[4] != "") return 4; if (ch == 1 && game.Night && list[5] != "") return 5; return ch; }
    void LoadChannels() { try { foreach (var x in File.ReadAllLines(ChannelFile)) { var p = x.Split(new[] { '|' }, 3); int n; if (p.Length == 3 && int.TryParse(p[0], out n) && n > 1 && n < 6) { list[n] = p[1]; named[n] = p[2]; } } } catch { } }
    bool SetChannel(int n, string id, string name) { list[n] = id; named[n] = name.Length > 60 ? name.Substring(0, 60) : name; left[n] = null; try { var o = new List<string>(); for (int i = 2; i < 6; i++) o.Add(i + "|" + list[i] + "|" + named[i]); File.WriteAllLines(ChannelFile, o); } catch { return false; } if (onNow == n) onNow = 0; Program.Log("channel " + n + " set"); return true; }
    // true while the right channel is not playing yet
    bool Switching(int ch, Func<string, string> S, int now) {
        if (ch == 1 && game.Car.Length > 3 && game.Car != carNow) { if (carNow != "-" && onNow == 1 && S("v") != "") carMusic[carNow] = S("v") + "," + S("l") + "," + S("p"); carNow = game.Car; string back; if (onNow == 1 && carMusic.TryGetValue(carNow, out back)) { yt.Do("play", back); return false; } }
        if (ch == 1 && onNow == 0 && yt.Playing && S("v") != "") onNow = 1;   // a song picked just now stays
        if (ch == 0 || ch == onNow) { wantCh = ch; return false; } if (ch != wantCh) { wantCh = ch; since = now; } if (now - since < 350) return true;
        if (onNow > 0 && S("v") != "") left[onNow] = S("v") + "," + S("l") + "," + S("p"); onNow = ch; paused = false; quiet = 0;
        if (left[ch] != null) yt.Do("play", left[ch]); else if (list[ch] != "") yt.Do("channel", list[ch]); else if (ch > 1) yt.Tell("pause"); return false;
    }
    volatile int volNow = 70;
    void OwnStep(int lv, float want) {
        if (Program.Engine) { if (phoneNow != Set.Get("phone")) Listen(); yt.Volume(srv == null ? 0f : srv.Gain); return; }
        volNow = vol.Value; int now = Environment.TickCount; var s0 = new System.Web.Script.Serialization.JavaScriptSerializer().Deserialize<Dictionary<string, object>>(yt.State); object o0; if (phoneNow != Set.Get("phone")) Listen();
        Func<string, string> last = k => s0.TryGetValue(k, out o0) && o0 != null ? o0.ToString() : ""; if (onNow == 1 && yt.Playing && now - savedAt > 10000 && last("v") != "") { savedAt = now; try { File.WriteAllText(LastFile, last("v") + "," + last("l") + "," + last("p")); } catch { } }
        bool wait = game.GameOpen && Switching(Mood(lv > 0 ? game.Channel : 0, now), k => s0.TryGetValue(k, out o0) && o0 != null ? o0.ToString() : "", now); float to = game.GameOpen && game.Talk && lv > 0 ? Set.Int("duck") / 100f : 1f; duck += (to - duck) * 0.12f; yt.Volume(wait ? 0f : (float)Math.Round(want * duck, 3)); string fx = game.GameOpen && Set.Get("side") == "1" && lv > 0 && lv < 100 ? (game.Way * 0.008f).ToString("0.00", System.Globalization.CultureInfo.InvariantCulture) + ",1" : "0,0"; if (fx != fxNow) { fxNow = fx; yt.Fx(fx); }
        if (!game.GameOpen) { quiet = 0; paused = false; } else if (lv > 0) { quiet = 0; if (paused) { paused = false; yt.Tell("play"); } } else if (!paused && ++quiet == 20) { quiet = 0; if (yt.Playing) { paused = true; yt.Tell("pause"); } }
        try { var s = new System.Web.Script.Serialization.JavaScriptSerializer().Deserialize<Dictionary<string, object>>(yt.State); object o; Func<string, string> S = k => s.TryGetValue(k, out o) && o != null ? o.ToString() : ""; int ms; int.TryParse(S("ms"), out ms); if (ms != stateMs) { stateMs = ms; stateAt = now; }
            int d; int.TryParse(S("d"), out d); if (S("v") != songId && (d > 0 || S("v") == "")) { songId = S("v"); words.For(songId, S("t"), S("s"), d); }
            bool here = game.GameOpen && lv == 100 && Win.GetForegroundWindow() == Win.Game, play = yt.Playing && !muted; string id = S("v"), title = S("t"), artist = (onNow > 1 ? named[onNow] + " • " : "") + S("s"); if (wait) id = title = ""; else if (here && title == "") { title = Set.L("ยังไม่ได้เลือกเพลง", "No song chosen"); artist = Set.L("เปิดแผงเพื่อเลือกเพลง", "Open the panel to choose one"); } if (here && game.Channel > 1 && list[game.Channel] == "") { title = Set.L("ช่อง ", "Channel ") + game.Channel + Set.L(" ยังว่าง", " is empty"); artist = Set.L("เปิดแผงแล้วตั้งเพลย์ลิสต์", "Open the panel and set a playlist"); }
            string line = here && play && sub.Checked && Set.Get("lyrics") == "1" ? words.At(stateMs + Math.Min(now - stateAt, 1500) + 150) : ""; var area = here ? Win.Area() : Rectangle.Empty;
            osd.Paint_(line == "" ? null : line + Set.Get("lsize"), Osd.LineArea(area), z => Osd.Line(z, line, Set.Int("lsize") / 100f)); if (here) GetArt(id); float part = d > 0 ? stateMs / 1000f / d : 0; var pic = artFor == id ? art : null;
            card.Paint_(here && title != "" && Set.Get("card") != "off" ? title + "|" + artist + "|" + play + "|" + (int)(part * 100) + "|" + (pic != null) + Set.Get("color") + vol.Value : null, Osd.CardArea(area, Set.Get("card"), Set.Int("csize") / 100f), z => Osd.Card(z, title, artist, part, play, pic, vol.Value));
        } catch (Exception e) { if (!warned) { warned = true; Program.Log("state " + e.Message); } }
    }
    void StartPc(string[] p) {
        if (p[1] == "") { StartOwn(); return; }
        try { Process.Start(new ProcessStartInfo(p[1], "--app=https://music.youtube.com") { UseShellExecute = true }); }
        catch (Exception e) { status = Set.L("เปิด ", "Could not open ") + p[1] + Set.L(" ไม่ได้: ", ": ") + e.Message; return; }
        Sessions.App = p[1]; Remote.App = p[1]; ams.Title = ""; ams.Note = ""; go.Text = Set.L("เลิกใช้", "Stop"); status = Set.L("เลือกเพลงใน YouTube Music แล้วกดเล่น", "Choose a song in YouTube Music and press play"); level = 0; seen = -1; sent = -1; warned = false; paused = false; Program.Log("pc player " + p[1]);
    }
    // Off the station the song waits instead of running on.
    void PcStep(int lv) {
        if (++poll % 20 == 0) Remote.Refresh();
        if (!game.GameOpen) { quiet = 0; paused = false; return; }
        if (lv > 0) { quiet = 0; if (paused) { paused = false; Remote.Ask(4); } }
        else if (!paused && ++quiet == 20) { quiet = 0; if (Remote.Playing) { paused = true; Remote.Ask(5); } }
    }
    void Toggle() {
        if (yt != null) { yt.Close(); return; }
        if (Sessions.App != null) { Close_(); status = Set.L("เลิกใช้เพลงจากคอมแล้ว", "Stopped using music from this PC"); return; }
        if (conn == null && box.SelectedIndex >= devs.Count) { StartPc(Pc[box.SelectedIndex - devs.Count]); return; }
        if (conn != null) { Close_(); status = Set.L("ตัดการต่อแล้ว", "Disconnected"); return; }
        if (box.SelectedIndex < 0) { status = Set.L("ยังไม่ได้เลือกมือถือ", "No phone chosen"); return; }
        try {
            phone = devs[box.SelectedIndex].Name; try { File.WriteAllText(NameFile, phone); } catch { } look = 0;
            conn = AudioPlaybackConnection.TryCreateFromId(devs[box.SelectedIndex].Id);
            if (conn == null) { status = Set.L("มือถือเครื่องนี้ต่อไม่ได้", "This phone cannot connect"); return; }
            conn.Start(); var t = conn.OpenAsync().AsTask();
            if (!t.Wait(12000)) { Close_(); status = Set.L("มือถือไม่ตอบ ลองใหม่", "The phone did not answer. Try again"); return; }
            Program.Log("open: " + t.Result.Status);
            if (t.Result.Status != AudioPlaybackConnectionOpenResultStatus.Success) { Close_(); status = Set.L("ต่อไม่ติด: ", "Could not connect: ") + t.Result.Status; return; }
            go.Text = Set.L("ตัดการต่อ", "Disconnect"); status = Set.L("ต่อแล้ว เปิดเพลงในมือถือได้เลย", "Connected. Play music on the phone"); level = 0; seen = -1; warned = false; if (!ams.Ready) ams.Reopen(phone);
        } catch (Exception e) { Program.Log("connect " + e); Close_(); status = Set.L("ต่อไม่ได้: ", "Could not connect: ") + e.Message; }
    }
    void Close_() { if (conn != null || Sessions.App != null) try { Sessions.SetPhone(1f); } catch { } Sessions.App = null; Remote.App = null; muted = false; if (conn != null) { try { conn.Dispose(); } catch { } conn = null; } go.Text = Set.L("เริ่ม", "Start"); }
    void Step() {
        if (auto) { if (game.GameOpen) { gameSeen = true; gameGone = 0; } else if (Program.Engine && !gameSeen && srv != null && Environment.TickCount - srv.Heard < 15000) gameGone = 0; else if (gameSeen && Game_.Pid != 0 || ++gameGone > (gameSeen ? 20 : 6000)) { Close(); return; } }   // the game is closed: so is the music
        int lv = game.Level(); if (auto && !game.GameOpen) lv = 0; if (lv == 100 || !game.GameOpen) foreach (var k in game.Keys) Pressed(k); game.Keys.Clear(); if (Sessions.App != null) PcStep(lv); float want = muted ? 0f : vol.Value / 100f * lv / 100f;
        level = Math.Abs(want - level) < 0.02f ? want : level + (want - level) * 0.22f;   // short fade
        if (yt != null) OwnStep(lv, level);
        string extra = "";
        if (conn != null || Sessions.App != null) {
            if (conn != null && conn.State == AudioPlaybackConnectionState.Closed) extra = Set.L("\nมือถือหลุดหรือยังไม่เปิดเพลง", "\nPhone disconnected or not playing");
            int n = 0; try { if (conn != null && seen <= 0 && ++look % 8 == 1) Sessions.Find(new List<string> { phone }); n = level == sent && beat++ % 20 != 0 ? seen : Sessions.SetPhone(level); sent = level; } catch (Exception e) { if (!warned) { warned = true; Program.Log("volume " + e); } }
            if (n != seen) { seen = n; Program.Log("phone sound sessions: " + n); foreach (var s in Sessions.List()) Program.Log("  " + s); }
            if (n == 0) extra += conn != null ? Set.L("\nยังไม่เจอเสียงมือถือในคอม", "\nNo phone audio on this PC yet") : Set.L("\nยังไม่ได้เล่นเพลง", "\nNothing playing yet");
        }
        if (Sessions.App != null && Remote.Title != "") extra = "";
        state.Text = (yt != null && yt.Error != "" ? yt.Error : yt != null && yt.Title != "" ? yt.Title : Sessions.App != null && Remote.Title != "" ? Remote.Title : ams.Title != "" ? ams.Title + " - " + ams.Artist : status) + "\n" + game.Note + (muted ? Set.L(" (หยุดอยู่)", " (paused)") : "") + extra + (ams.Note != "" ? "\n" + ams.Note : "");
    }
}

// Next, previous and pause for the phone, through the media controls Windows keeps for it.
static class Remote {
    public static volatile string App; public static volatile string Title = ""; public static volatile bool Playing;
    static GlobalSystemMediaTransportControlsSession Mine() {
        string app = App; if (app == null) return null; GlobalSystemMediaTransportControlsSession any = null;
        foreach (var s in Man().GetSessions()) if (s.SourceAppUserModelId.IndexOf(app, StringComparison.OrdinalIgnoreCase) >= 0) { any = s; if (s.GetPlaybackInfo().PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing) return s; }
        return any;
    }
    public static void Refresh() {
        ThreadPool.QueueUserWorkItem(delegate { try { var s = Mine(); if (s == null) { Title = ""; Playing = false; return; }
            Playing = s.GetPlaybackInfo().PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing; var t = s.TryGetMediaPropertiesAsync().AsTask(); if (t.Wait(2000)) Title = t.Result.Title + " - " + t.Result.Artist; } catch (Exception e) { Program.Log("title " + e.GetBaseException().Message); } });
    }
    // 1 next, 2 previous, 3 play or pause, 4 play, 5 pause
    public static void Ask(int id) {
        ThreadPool.QueueUserWorkItem(delegate { try { var s = Mine(); if (s == null) { Program.Log("no player to ask"); return; }
            var t = (id == 1 ? s.TrySkipNextAsync() : id == 2 ? s.TrySkipPreviousAsync() : id == 3 ? s.TryTogglePlayPauseAsync() : id == 4 ? s.TryPlayAsync() : s.TryPauseAsync()).AsTask();
            Program.Log("player " + id + " " + (t.Wait(3000) && t.Result)); Refresh(); } catch (Exception e) { Program.Log("player " + e.GetBaseException().Message); } });
    }
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    static GlobalSystemMediaTransportControlsSessionManager man;
    static GlobalSystemMediaTransportControlsSessionManager Man() {
        if (man == null) { var t = GlobalSystemMediaTransportControlsSessionManager.RequestAsync().AsTask(); if (t.Wait(3000)) man = t.Result; } return man;
    }
    public static List<string> List() {
        var r = new List<string>(); try { foreach (var s in Man().GetSessions()) r.Add(s.SourceAppUserModelId + " " + s.GetPlaybackInfo().PlaybackStatus); } catch (Exception e) { r.Add("media " + e.Message); } return r;
    }
    public static bool Send(int id) {
        try {
            foreach (var x in List()) Program.Log("  media: " + x);
            var m = Man(); var s = m == null ? null : m.GetCurrentSession();
            if (s != null) { if (id == 1) s.TrySkipNextAsync(); else if (id == 2) s.TrySkipPreviousAsync(); else s.TryTogglePlayPauseAsync(); return true; }
        } catch (Exception e) { Program.Log("media " + e.Message); }
        byte vk = id == 1 ? (byte)0xB0 : id == 2 ? (byte)0xB1 : (byte)0xB3;
        keybd_event(vk, 0, 0, UIntPtr.Zero); keybd_event(vk, 0, 2, UIntPtr.Zero); return false;
    }
}

// Windows' own per-app volume, for the phone's sound only.
static class Sessions {
    public static volatile string App;   // set while the PC plays the music itself
    // Windows plays the phone through svchost, in a session named after its sound input; the PC's own microphones are left alone.
    static List<string> inputs = new List<string>();
    public static void Find(List<string> phones) {
        var r = new List<string>(); var t = DeviceInformation.FindAllAsync(Windows.Media.Devices.MediaDevice.GetAudioCaptureSelector()).AsTask();
        if (t.Wait(3000)) foreach (var d in t.Result) if (d.Name.IndexOf("A2DP", StringComparison.OrdinalIgnoreCase) < 0) {
            int a = d.Id.IndexOf("}.{"); if (a < 0) continue; int e = d.Id.IndexOf('}', a + 3); if (e > 0) r.Add(d.Id.Substring(a + 2, e - a - 1)); }
        inputs = r;
    }
    static bool IsPhone(int pid, string id) {
        if (App != null) return id != null && id.IndexOf("\\" + App + ".exe%", StringComparison.OrdinalIgnoreCase) >= 0;
        if (id == null || id.IndexOf("svchost.exe", StringComparison.OrdinalIgnoreCase) < 0) return false;
        int b = id.LastIndexOf("%b{"); if (b < 0 || id.IndexOf("{00000000-", b) >= 0) return false;
        foreach (var g in inputs) if (id.IndexOf(g, StringComparison.OrdinalIgnoreCase) >= 0) return false;   // a real microphone being listened to
        return true;
    }
    static void Each(Action<IAudioSessionControl2, int, string> act) {
        var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDeviceCollection devs; en.EnumAudioEndpoints(0, 1, out devs);
        uint dc; devs.GetCount(out dc);
        for (uint d = 0; d < dc; d++) {
            IMMDevice dev; devs.Item(d, out dev); object o; var iid = typeof(IAudioSessionManager2).GUID;
            if (dev.Activate(ref iid, 23, IntPtr.Zero, out o) != 0) continue;
            IAudioSessionEnumerator list; if (((IAudioSessionManager2)o).GetSessionEnumerator(out list) != 0) continue;
            int n; list.GetCount(out n);
            for (int i = 0; i < n; i++) {
                IAudioSessionControl2 s; if (list.GetSession(i, out s) != 0) continue;
                uint pid; s.GetProcessId(out pid); string id; s.GetSessionIdentifier(out id); act(s, (int)pid, id);
                Marshal.ReleaseComObject(s);
            }
            Marshal.ReleaseComObject(list); Marshal.ReleaseComObject(o); Marshal.ReleaseComObject(dev);
        }
        Marshal.ReleaseComObject(devs); Marshal.ReleaseComObject(en);
    }
    public static int SetPhone(float v) {
        int n = 0; Each((s, pid, id) => { if (IsPhone(pid, id)) { var g = Guid.Empty; ((ISimpleAudioVolume)s).SetMasterVolume(v, ref g); n++; } }); return n;
    }
    public static List<string> List() {
        var r = new List<string>(); Each((s, pid, id) => { string p = "?"; try { p = Process.GetProcessById(pid).ProcessName; } catch { }
            string tail = id ?? ""; int k = tail.IndexOf('|'); if (k >= 0) tail = tail.Substring(k + 1);
            r.Add((IsPhone(pid, id) ? "PHONE " : "") + p + " " + tail); }); return r;
    }
}
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator { }
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { [PreserveSig] int EnumAudioEndpoints(int flow, uint mask, out IMMDeviceCollection c); }
[ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceCollection { [PreserveSig] int GetCount(out uint n); [PreserveSig] int Item(uint i, out IMMDevice d); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { [PreserveSig] int Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioSessionManager2 { [PreserveSig] int a(); [PreserveSig] int b(); [PreserveSig] int GetSessionEnumerator(out IAudioSessionEnumerator e); }
[ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioSessionEnumerator { [PreserveSig] int GetCount(out int n); [PreserveSig] int GetSession(int i, out IAudioSessionControl2 s); }
[ComImport, Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioSessionControl2 {
    [PreserveSig] int GetState(out int s); [PreserveSig] int GetDisplayName([MarshalAs(UnmanagedType.LPWStr)] out string s); [PreserveSig] int c(); [PreserveSig] int d(); [PreserveSig] int e();
    [PreserveSig] int f(); [PreserveSig] int g(); [PreserveSig] int h(); [PreserveSig] int i();
    [PreserveSig] int GetSessionIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string s); [PreserveSig] int GetSessionInstanceIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string s); [PreserveSig] int GetProcessId(out uint pid);
}
[ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface ISimpleAudioVolume { [PreserveSig] int SetMasterVolume(float v, ref Guid g); [PreserveSig] int GetMasterVolume(out float v); }
