// SPDX-License-Identifier: AGPL-3.0-only
// What shows over the game: the music panel (the same page as on the phone), the song's name and its lyrics.
// Ordinary Windows windows on top of the game; nothing is put inside the game.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Net;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

static class Win {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l); delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    static IntPtr last; static int looked = Environment.TickCount - 9999;
    // The game's own window class, or else the largest window of the process the mod runs in.
    public static IntPtr Game { get {
        var g = FindWindow("sgaWindowClass", null); if (g != IntPtr.Zero || Game_.Pid == 0) return g;
        if (last != IntPtr.Zero && IsWindow(last)) return last; if (unchecked(Environment.TickCount - looked) < 1000) return IntPtr.Zero; looked = Environment.TickCount; last = IntPtr.Zero; int best = 400 * 300;
        EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); RECT r; if (p == Game_.Pid && IsWindowVisible(h) && GetWindowRect(h, out r) && (r.R - r.L) * (r.B - r.T) > best) { best = (r.R - r.L) * (r.B - r.T); last = h; } return true; }, IntPtr.Zero); return last; } }
    public static Rectangle Area() { RECT r; var g = Game; if (g != IntPtr.Zero && GetWindowRect(g, out r) && r.R - r.L > 400) return Rectangle.FromLTRB(r.L, r.T, r.R, r.B); return Screen.PrimaryScreen.Bounds; }
}

class Panel_ : Form {
    readonly WebView2 web = new WebView2 { Dock = DockStyle.Fill }; bool ready; int closed = Environment.TickCount - 5000;
    public Panel_() { FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; TopMost = true; StartPosition = FormStartPosition.Manual; BackColor = Color.FromArgb(18, 13, 24); Text = "PhoneRadio panel"; Controls.Add(web); Deactivate += delegate { if (Visible && ready) Close_(false); }; }
    protected override void OnFormClosing(FormClosingEventArgs e) { if (e.CloseReason == CloseReason.UserClosing) { e.Cancel = true; Close_(true); } base.OnFormClosing(e); }
    public async void Toggle(string url) {
        if (Visible) { Close_(true); return; } if (unchecked(Environment.TickCount - closed) < 700) return;   // the same key press that just closed it
        var a = Win.Area(); int w = Math.Min(a.Width * 74 / 100, 1500), h = a.Height * 76 / 100; Bounds = new Rectangle(a.Left + (a.Width - w) / 2, a.Top + (a.Height - h) / 2, w, h);
        Show(); Win.SetForegroundWindow(Handle); if (Win.GetForegroundWindow() != Handle) { Win.ShowWindow(Handle, 6); Win.ShowWindow(Handle, 9); Win.SetForegroundWindow(Handle); }
        Program.Log("panel has focus: " + (Win.GetForegroundWindow() == Handle));
        try { if (!ready) { var env = await CoreWebView2Environment.CreateAsync(null, Path.Combine(Program.Dir, "panel-profile")); await web.EnsureCoreWebView2Async(env); web.CoreWebView2.Navigate(url); ready = true; } web.Focus(); } catch (Exception e) { Program.Log("panel " + e.GetBaseException().Message); }
    }
    public void Close_(bool back) { if (!Visible) return; closed = Environment.TickCount; Hide(); var g = Win.Game; if (back && g != IntPtr.Zero) Win.SetForegroundWindow(g); }
}

// Times and lines of a song's lyrics from lrclib.net, a free public list. It is sent the song's title and artist only.
class Lyrics {
    readonly object one = new object(); List<KeyValuePair<int, string>> lines = new List<KeyValuePair<int, string>>(); string song = "";
    public void For(string id, string title, string artist, int seconds) {
        if (id == song) return; song = id; lock (one) lines = new List<KeyValuePair<int, string>>(); if (id == "" || title == "") return;
        ThreadPool.QueueUserWorkItem(delegate { try {
            ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12; string t = Clean(title), best = null; double off = 1e9;
            foreach (var q in new[] { "track_name=" + Uri.EscapeDataString(t) + "&artist_name=" + Uri.EscapeDataString(artist), "q=" + Uri.EscapeDataString(t + " " + artist), "q=" + Uri.EscapeDataString(t) }) {
                var r = (HttpWebRequest)WebRequest.Create("https://lrclib.net/api/search?" + q); r.UserAgent = "PhoneRadio"; r.Timeout = 9000; string j; using (var a = r.GetResponse()) using (var s = new StreamReader(a.GetResponseStream(), Encoding.UTF8)) j = s.ReadToEnd();
                foreach (var o in new JavaScriptSerializer { MaxJsonLength = 20000000 }.Deserialize<List<Dictionary<string, object>>>(j)) { object v, d; if (!o.TryGetValue("syncedLyrics", out v) || string.IsNullOrEmpty(v as string) || !o.TryGetValue("duration", out d) || d == null) continue; double k = Math.Abs(Convert.ToDouble(d) - seconds); if (k < off) { off = k; best = (string)v; } }
                if (off <= 4) break;
            }
            var l = off <= 4 ? Parse(best) : new List<KeyValuePair<int, string>>(); if (song == id) lock (one) lines = l; Program.Log("lyrics lines: " + l.Count);
        } catch (Exception e) { Program.Log("lyrics " + e.GetBaseException().Message); } });
    }
    static string Clean(string t) { t = Regex.Replace(t, @"[\(\[【][^\)\]】]*(official|mv|m/v|video|audio|lyric|prod|visualizer|4k|hd)[^\)\]】]*[\)\]】]", "", RegexOptions.IgnoreCase); return t.Trim(); }
    public static List<KeyValuePair<int, string>> Parse(string s) {
        var r = new List<KeyValuePair<int, string>>(); foreach (var x in s.Split('\n')) { var m = Regex.Match(x, @"^\[(\d+):(\d+)(?:[.:](\d+))?\](.*)$"); if (!m.Success) continue; string f = (m.Groups[3].Value + "000").Substring(0, 3); r.Add(new KeyValuePair<int, string>((int.Parse(m.Groups[1].Value) * 60 + int.Parse(m.Groups[2].Value)) * 1000 + int.Parse(f), m.Groups[4].Value.Trim())); }
        r.Sort((a, b) => a.Key.CompareTo(b.Key)); return r;
    }
    public string At(int ms) { lock (one) { string t = ""; foreach (var x in lines) { if (x.Key > ms) break; t = x.Value; } return t; } }
}

// Small pictures over the game that the mouse and keys go straight through.
class Osd : Form {
    string shown = null; bool up;
    public Osd() { FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; StartPosition = FormStartPosition.Manual; }
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x80000 | 0x20 | 0x8000000 | 0x80 | 0x8; return p; } }
    // key: what is on it; drawn again only when that changes. null hides it.
    public void Paint_(string key, Rectangle r, Func<Size, Bitmap> draw) {
        if (key == null) { if (up) { Hide(); up = false; shown = null; } return; }
        key += r; if (key == shown) return; shown = key; if (!up) { Show(); up = true; } using (var b = draw(r.Size)) Put(b, r.Location);
    }
    public static Rectangle LineArea(Rectangle a) { return new Rectangle(a.Left + a.Width * 15 / 100, a.Bottom - a.Height * 85 / 1000, a.Width * 70 / 100, a.Height * 80 / 1000); }
    public static Rectangle CardArea(Rectangle a, string at, float k) { int h = (int)(a.Height * 0.08f * k), w = (int)(a.Height * 0.33f * k), m = a.Width * 16 / 1000; return new Rectangle(at[0] == 'r' ? a.Right - m - w : a.Left + m, at == "map" ? a.Top + a.Height * 655 / 1000 - h : at[1] == 't' ? a.Top + a.Height * 45 / 1000 : a.Bottom - a.Height * 45 / 1000 - h, w, h); }
    public static Bitmap Line(Size z, string t, float big) { var b = new Bitmap(z.Width, z.Height, PixelFormat.Format32bppPArgb); using (var g = Graphics.FromImage(b)) { g.SmoothingMode = SmoothingMode.AntiAlias; float k = z.Height / 86f; Text_(g, t, 23 * k * big, FontStyle.Bold, new RectangleF(0, 0, z.Width, z.Height - 4 * k), StringAlignment.Center, StringAlignment.Far, Color.White, k * 0.8f); } return b; }
    static GraphicsPath Round(RectangleF r, float d) { var p = new GraphicsPath(); p.AddArc(r.X, r.Y, d, d, 180, 90); p.AddArc(r.Right - d, r.Y, d, d, 270, 90); p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90); p.AddArc(r.X, r.Bottom - d, d, d, 90, 90); p.CloseFigure(); return p; }
    public static Bitmap Card(Size z, string title, string artist, float part, bool on, Image art, int vol) {
        var b = new Bitmap(z.Width, z.Height, PixelFormat.Format32bppPArgb); using (var g = Graphics.FromImage(b)) { g.SmoothingMode = SmoothingMode.AntiAlias; g.InterpolationMode = InterpolationMode.HighQualityBicubic; g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAlias; float k = z.Height / 86f, m = 10 * k, s = z.Height - 2 * m;
            using (var p = Round(new RectangleF(0, 0, z.Width - 1, z.Height - 1), 20 * k)) using (var f = new SolidBrush(Color.FromArgb(205, 18, 13, 24))) g.FillPath(f, p);
            var box = new RectangleF(m, m, s, s); using (var p = Round(box, 12 * k)) { if (art == null) using (var f = new SolidBrush(Set.Accent)) g.FillPath(f, p); else { g.SetClip(p); int q = Math.Min(art.Width, art.Height); g.DrawImage(art, box, new RectangleF((art.Width - q) / 2f, (art.Height - q) / 2f, q, q), GraphicsUnit.Pixel); g.ResetClip(); } }
            float x = m + s + 12 * k, w = z.Width - x - 14 * k; float vw = 58 * k, vx = x + w - vw, vy = 47 * k;
            // loudness: a speaker with waves, or a cross when silent, and the number
            using (var f = new SolidBrush(Set.Accent)) g.FillPolygon(f, new[] { new PointF(vx, vy - 3 * k), new PointF(vx + 4 * k, vy - 3 * k), new PointF(vx + 9 * k, vy - 7 * k), new PointF(vx + 9 * k, vy + 7 * k), new PointF(vx + 4 * k, vy + 3 * k), new PointF(vx, vy + 3 * k) });
            using (var l = new Pen(Set.Accent, 1.8f * k)) { if (vol == 0) { g.DrawLine(l, vx + 12 * k, vy - 3 * k, vx + 18 * k, vy + 3 * k); g.DrawLine(l, vx + 12 * k, vy + 3 * k, vx + 18 * k, vy - 3 * k); } else { g.DrawArc(l, vx + 7 * k, vy - 4 * k, 7 * k, 8 * k, -55, 110); if (vol > 50) g.DrawArc(l, vx + 7 * k, vy - 7 * k, 12 * k, 14 * k, -55, 110); } }
            using (var ff = new FontFamily("Leelawadee UI")) using (var a = new Font(ff, 14 * k, FontStyle.Bold, GraphicsUnit.Pixel)) using (var sf = new StringFormat(StringFormatFlags.NoWrap) { Alignment = StringAlignment.Far }) g.DrawString(vol.ToString(), a, Brushes.White, new RectangleF(vx + 16 * k, 36 * k, vw - 14 * k, 24 * k), sf);
            using (var ff = new FontFamily("Leelawadee UI")) using (var a = new Font(ff, 18 * k, FontStyle.Bold, GraphicsUnit.Pixel)) using (var c = new Font(ff, 14 * k, FontStyle.Regular, GraphicsUnit.Pixel)) using (var sf = new StringFormat(StringFormatFlags.NoWrap) { Trimming = StringTrimming.EllipsisCharacter }) using (var dim = new SolidBrush(Color.FromArgb(190, 178, 202))) { g.DrawString(title, a, Brushes.White, new RectangleF(x, 9 * k, w, 28 * k), sf); g.DrawString((on ? "" : Set.L("หยุดอยู่ - ", "Paused - ")) + artist, c, dim, new RectangleF(x, 36 * k, w - vw - 6 * k, 24 * k), sf); }
            using (var t = new SolidBrush(Color.FromArgb(90, 255, 255, 255))) g.FillRectangle(t, x + 3 * k, 67 * k, w - 3 * k, 4 * k); using (var t = new SolidBrush(Set.Accent)) g.FillRectangle(t, x + 3 * k, 67 * k, (w - 3 * k) * Math.Max(0, Math.Min(1, part)), 4 * k); } return b;
    }
    static void Text_(Graphics g, string t, float px, FontStyle st, RectangleF r, StringAlignment h, StringAlignment v, Color c, float k) {
        using (var p = new GraphicsPath()) using (var f = new FontFamily("Leelawadee UI")) using (var s = new StringFormat { Alignment = h, LineAlignment = v, Trimming = StringTrimming.EllipsisWord }) { p.AddString(t, f, (int)st, px, r, s); using (var o = new Pen(Color.FromArgb(215, 0, 0, 0), 5 * k) { LineJoin = LineJoin.Round }) g.DrawPath(o, p); using (var b = new SolidBrush(c)) g.FillPath(b, p); }
    }
    void Put(Bitmap b, Point at) {
        IntPtr sc = GetDC(IntPtr.Zero), dc = CreateCompatibleDC(sc), bm = b.GetHbitmap(Color.FromArgb(0)), old = SelectObject(dc, bm); var z = new SIZE { x = b.Width, y = b.Height }; var o = new SIZE(); var p = new SIZE { x = at.X, y = at.Y }; var bl = new BLEND { a = 255, f = 1 };
        UpdateLayeredWindow(Handle, sc, ref p, ref z, dc, ref o, 0, ref bl, 2); SelectObject(dc, old); DeleteObject(bm); DeleteDC(dc); ReleaseDC(IntPtr.Zero, sc);
    }
    [StructLayout(LayoutKind.Sequential)] struct SIZE { public int x, y; } [StructLayout(LayoutKind.Sequential, Pack = 1)] struct BLEND { public byte op, fl, a, f; }
    [DllImport("user32.dll")] static extern bool UpdateLayeredWindow(IntPtr h, IntPtr d, ref SIZE p, ref SIZE z, IntPtr s, ref SIZE o, int k, ref BLEND b, int f); [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h); [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr d);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr d); [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr d); [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr d, IntPtr o); [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
}
