// SPDX-License-Identifier: AGPL-3.0-only
// Our own YouTube Music window, and a small web page for the phone on the same home network.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

class Player : Form {
    readonly WebView2 web = new WebView2 { Dock = DockStyle.Fill };
    readonly Dictionary<string, TaskCompletionSource<string>> waiting = new Dictionary<string, TaskCompletionSource<string>>();
    int next; public volatile string State = "{}", Title = "", Error = ""; public volatile bool Playing; public volatile int StateAt = Environment.TickCount; public volatile int Pid; bool ready; float lastVol = -1; int volBeat;
    readonly string profile; public Player(string folder = "youtube-profile") { profile = folder; Text = "YouTube Music - PhoneRadio"; ClientSize = new Size(1000, 640); Controls.Add(web); Load += delegate { Begin(); }; }
    // Started by the game: never in its way. The window shows only to sign in, and goes away again after.
    public bool Quiet { get { return quiet; } set { quiet = value; if (value) Aside(); } }
    // Outside every screen, not hidden: a browser does not load a song in a window that was never shown.
    void Aside() { ShowInTaskbar = false; FormBorderStyle = FormBorderStyle.None; WindowState = FormWindowState.Normal; StartPosition = FormStartPosition.Manual; Bounds = new Rectangle(-6000, -6000, 640, 400); }
    bool quiet, asked;
    protected override bool ShowWithoutActivation { get { return quiet && !asked; } }
    protected override void OnFormClosing(FormClosingEventArgs e) { if (quiet && e.CloseReason == CloseReason.UserClosing && asked) { e.Cancel = true; Away(); } base.OnFormClosing(e); }
    public void Login() { asked = true; FormBorderStyle = FormBorderStyle.Sizable; ShowInTaskbar = true; var a = Win.Area(); Bounds = new Rectangle(a.Left + a.Width / 6, a.Top + a.Height / 8, a.Width * 2 / 3, a.Height * 3 / 4); Activate(); if (ready) web.CoreWebView2.Navigate("https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F"); }
    void Away() { asked = false; Aside(); if (Win.Game != IntPtr.Zero) Win.SetForegroundWindow(Win.Game); }
    async void Begin() {
        try {
            var opt = new CoreWebView2EnvironmentOptions("--autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows");
            var env = await CoreWebView2Environment.CreateAsync(null, Path.Combine(Program.Dir, profile), opt); await web.EnsureCoreWebView2Async(env);
            var c = web.CoreWebView2; await c.AddScriptToExecuteOnDocumentCreatedAsync(Program.Text("page.js"));
            c.WebMessageReceived += (s, e) => { if (!e.Source.StartsWith("https://music.youtube.com/")) return; Got(e.TryGetWebMessageAsString()); };
            c.Settings.AreDefaultScriptDialogsEnabled = false;   // "Leave site?" on every change of song: always yes; any other question gets its plain no
            c.ScriptDialogOpening += (s, e) => { if (e.Kind == CoreWebView2ScriptDialogKind.Beforeunload) e.Accept(); };
            c.NewWindowRequested += (s, e) => { e.Handled = true; if (e.Uri.StartsWith("https://")) c.Navigate(e.Uri); };
            c.Navigate("https://music.youtube.com/"); ready = true; Pid = (int)c.BrowserProcessId; Program.Log("player open");
        } catch (Exception e) { Error = e.GetBaseException().Message; Program.Log("player " + e); }
    }
    void Got(string m) {
        int a = m.IndexOf('|'), b = a < 0 ? -1 : m.IndexOf('|', a + 1); if (b < 0) return; string k = m.Substring(0, a), id = m.Substring(a + 1, b - a - 1), v = m.Substring(b + 1);
        if (k == "s") { if (quiet && asked && v.Contains("\"in\":true")) Away(); State = v; StateAt = Environment.TickCount; Playing = id == "1"; } else if (k == "t") Title = v;
        else if (k == "r") { TaskCompletionSource<string> t; lock (waiting) { if (!waiting.TryGetValue(id, out t)) return; waiting.Remove(id); } t.TrySetResult(v); }
    }
    // Any thread. The answer is JSON made by page.js.
    public string Ask(string what, string arg, int ms) {
        var t = new TaskCompletionSource<string>(); string id = Interlocked.Increment(ref next).ToString(); lock (waiting) waiting[id] = t;
        try { BeginInvoke(new Action(() => { if (ready) web.CoreWebView2.PostWebMessageAsString(id + "|" + what + "|" + arg); })); if (t.Task.Wait(ms)) return t.Task.Result; } catch (Exception e) { Program.Log("ask " + e.GetBaseException().Message); }
        lock (waiting) waiting.Remove(id); return Set.L("{\"ok\":false,\"e\":\"YouTube Music \u0e44\u0e21\u0e48\u0e15\u0e2d\u0e1a\"}", "{\"ok\":false,\"e\":\"YouTube Music did not answer\"}");
    }
    public void Do(string what, string arg) { ThreadPool.QueueUserWorkItem(delegate { Program.Log("player " + what + " " + Ask(what, arg, 12000)); }); }
    public void Tell(string cmd) { ThreadPool.QueueUserWorkItem(delegate { Program.Log("player " + cmd + " " + Ask("cmd", cmd, 3000)); }); }
    public void Fx(string v) { if (ready) web.CoreWebView2.PostWebMessageAsString("0|fx|" + v); }
    public void Volume(float v) { if (!ready || (v == lastVol && ++volBeat % 20 != 0)) return; lastVol = v; web.CoreWebView2.PostWebMessageAsString("0|vol|" + v.ToString("0.000", System.Globalization.CultureInfo.InvariantCulture)); }
}

// GET only, home network only, and only with the key in the address.
class RemoteServer {
    public static int Port = 8787; public Func<int, string, string, bool> SetChannel; public Action Login; public string Key; public volatile float Gain; public volatile int Heard = Environment.TickCount - 60000; readonly Queue<string> asks = new Queue<string>();
    // What a phone asks for while the panel in the game is in charge: kept for the panel, which has the list of songs.
    string Later(string what) { lock (asks) { asks.Enqueue(what); while (asks.Count > 8) asks.Dequeue(); } return "{\"ok\":true}"; }
    string Asked() { lock (asks) { var s = "[" + string.Join(",", asks) + "]"; asks.Clear(); return s; } }
    static string Id(string s) { var b = new StringBuilder(); foreach (char c in s) if (char.IsLetterOrDigit(c) || c == '_' || c == '-') b.Append(c); return b.ToString(); }
     readonly Func<Player> player; readonly Action<int> setVol; readonly Func<string> status; readonly Action hidePanel; TcpListener l; int bad;
    public RemoteServer(Func<Player> p, Action<int> vol, Func<string> st, Action hide) {
        hidePanel = hide; player = p; setVol = vol; status = st; string f = Path.Combine(Program.Dir, "remote-key.txt"); try { Key = File.ReadAllText(f).Trim(); } catch { }
        if (string.IsNullOrEmpty(Key) || Key.Length < 8) { var b = new byte[8]; using (var r = RandomNumberGenerator.Create()) r.GetBytes(b); const string a = "23456789abcdefghjkmnpqrstuvwxyz"; Key = ""; foreach (var x in b) Key += a[x % a.Length]; File.WriteAllText(f, Key); }
    }
    public void Start(bool thisPcOnly = false) { if (l != null) return; l = new TcpListener(thisPcOnly ? IPAddress.Loopback : IPAddress.Any, Port); l.Start(); var t = new Thread(Loop) { IsBackground = true }; t.Start(); Program.Log("remote page on"); }
    public void Stop() { if (l != null) { l.Stop(); l = null; } }
    public static string Address() {
        foreach (var n in NetworkInterface.GetAllNetworkInterfaces()) { if (n.OperationalStatus != OperationalStatus.Up || (n.NetworkInterfaceType != NetworkInterfaceType.Wireless80211 && n.NetworkInterfaceType != NetworkInterfaceType.Ethernet) || n.Description.IndexOf("Bluetooth") >= 0 || n.GetIPProperties().GatewayAddresses.Count == 0) continue;
            foreach (var a in n.GetIPProperties().UnicastAddresses) if (a.Address.AddressFamily == AddressFamily.InterNetwork) return a.Address.ToString(); } return "?";
    }
    static bool Home(IPAddress a) { var b = a.GetAddressBytes(); return IPAddress.IsLoopback(a) || b.Length == 4 && (b[0] == 10 || b[0] == 192 && b[1] == 168 || b[0] == 172 && b[1] >= 16 && b[1] < 32); }
    void Loop() { var me = l; while (true) { TcpClient c; try { c = me.AcceptTcpClient(); } catch { return; } ThreadPool.QueueUserWorkItem(delegate { try { using (c) Serve(c); } catch { } }); } }
    void Serve(TcpClient c) {
        if (!Home(((IPEndPoint)c.Client.RemoteEndPoint).Address) || bad > 200) return; c.ReceiveTimeout = c.SendTimeout = 8000; var s = c.GetStream();
        var buf = new byte[32768]; int n = 0; while (n < buf.Length) { int r = s.Read(buf, n, buf.Length - n); if (r <= 0) return; n += r; if (Encoding.ASCII.GetString(buf, 0, n).Contains("\r\n\r\n")) break; }
        var line = Encoding.ASCII.GetString(buf, 0, n).Split('\r')[0].Split(' '); if (line.Length < 2 || line[0] != "GET") { Send(s, "405 No", "text/plain", ""); return; }
        int q = line[1].IndexOf('?'); string path = q < 0 ? line[1] : line[1].Substring(0, q); var arg = new Dictionary<string, string>();
        if (q >= 0) foreach (var p in line[1].Substring(q + 1).Split('&')) { int e = p.IndexOf('='); if (e > 0) arg[p.Substring(0, e)] = Uri.UnescapeDataString(p.Substring(e + 1).Replace('+', ' ')); }
        var part = path.Trim('/').Split('/'); if (part[0] != Key) { Interlocked.Increment(ref bad); Send(s, "404 No", "text/plain", ""); return; }
        if (part.Length == 1) { Send(s, "200 OK", "text/html; charset=utf-8", Program.Text("remote.html").Replace("<html lang=\"th\">", "<html lang=\"" + Set.Get("lang") + "\">")); return; }
        Func<string, string> A = k => { string v; return arg.TryGetValue(k, out v) ? v : ""; }; var pl = player(); string o;
        bool mine = IPAddress.IsLoopback(((IPEndPoint)c.Client.RemoteEndPoint).Address);
        if (part[1] == "engine" && mine) { Heard = Environment.TickCount; float g; if (pl != null && float.TryParse(A("gain"), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out g)) { Gain = Math.Max(0f, Math.Min(1f, g)); }   // the window's own thread passes it on: the browser is not to be touched from here
            o = "{\"play\":" + (pl == null ? "{}" : pl.State) + ",\"age\":" + (pl == null ? 0 : Environment.TickCount - pl.StateAt) + ",\"pid\":" + (pl == null ? 0 : pl.Pid) + ",\"phone\":\"" + (Set.Get("phone") == "1" ? "http://" + Address() + ":" + Port + "/" + Key : "") + "\",\"asks\":" + Asked() + "}"; }
        else if (part[1] == "state") o = "{\"play\":" + (pl == null ? "{}" : pl.State) + "," + status() + "}";
        else if (pl == null) o = Set.L("{\"ok\":false,\"e\":\"\u0e22\u0e31\u0e07\u0e44\u0e21\u0e48\u0e44\u0e14\u0e49\u0e40\u0e1b\u0e34\u0e14\u0e15\u0e31\u0e27\u0e40\u0e25\u0e48\u0e19\u0e1a\u0e19\u0e04\u0e2d\u0e21\"}", "{\"ok\":false,\"e\":\"The player on the PC is not open yet\"}");
        else if (Program.Engine && A("from") != "game" && part[1] == "play") o = Later("{\"v\":\"" + Id(A("v")) + "\",\"l\":\"" + Id(A("l")) + "\"}");
        else if (Program.Engine && A("from") != "game" && part[1] == "playlist") o = Later("{\"l\":\"" + Id(A("id")) + "\"}");
        else if (Program.Engine && A("from") != "game" && part[1] == "cmd" && !A("c").StartsWith("seek")) o = Later("{\"c\":\"" + Id(A("c")) + "\"}");
        else switch (part[1]) {
            case "raw": if (!mine) { Send(s, "404 No", "text/plain", ""); return; } o = pl.Ask("raw", A("what") + "\n" + A("body"), 18000); break;
            case "load": if (!mine) { Send(s, "404 No", "text/plain", ""); return; } o = pl.Ask("load", Id(A("v")) + "," + A("t"), 6000); break;
            case "search": o = pl.Ask("search", A("q").Replace("\n", " ") + "\n" + A("f"), 15000); break; case "open": o = pl.Ask("open", A("id").Replace("\n", "") + "\n" + A("p"), 15000); break;
            case "play": o = pl.Ask("play", A("v").Replace(",", "") + "," + A("l"), 5000); break; case "playlist": o = pl.Ask("playlist", A("id"), 12000); break;
            case "cmd": o = pl.Ask("cmd", A("c"), 4000); break; case "set": o = "{\"ok\":" + (Set.Put(A("k"), A("v")) ? "true" : "false") + "}"; break; case "channel": o = Channel(pl, A("n"), A("id"), A("name")); break; case "login": if (Login != null) Login(); o = "{\"ok\":true}"; break; case "panel": hidePanel(); o = "{\"ok\":true}"; break;
            case "vol": int x; if (int.TryParse(A("x"), out x)) setVol(Math.Max(0, Math.Min(100, x))); o = "{\"ok\":true}"; break;
            default: Send(s, "404 No", "text/plain", ""); return; }
        Send(s, "200 OK", "application/json; charset=utf-8", o);
    }
    string Channel(Player pl, string which, string id, string name) {
        int off; if (id == "" && int.TryParse(which, out off) && off > 1 && off < 6) return "{\"ok\":" + (SetChannel != null && SetChannel(off, "", "") ? "true" : "false") + "}";
        int n; string a = int.TryParse(which, out n) && n > 1 && n < 6 ? pl.Ask("list", id, 12000) : ""; const string head = "{\"ok\":true,\"r\":\""; if (!a.StartsWith(head)) return a == "" ? "{\"ok\":false,\"e\":\"\"}" : a;
        string l = a.Substring(head.Length).TrimEnd('}', '"'); foreach (char c in l) if (!(char.IsLetterOrDigit(c) || c == '_' || c == '-')) return "{\"ok\":false,\"e\":\"\"}";
        return "{\"ok\":" + (SetChannel != null && SetChannel(n, l, name) ? "true" : "false") + "}";
    }
    static void Send(Stream s, string code, string type, string body) {
        var b = Encoding.UTF8.GetBytes(body); var h = Encoding.ASCII.GetBytes("HTTP/1.1 " + code + "\r\nContent-Type: " + type + "\r\nContent-Length: " + b.Length + "\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n"); s.Write(h, 0, h.Length); s.Write(b, 0, b.Length); s.Flush();
    }
}
