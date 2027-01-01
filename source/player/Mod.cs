// SPDX-License-Identifier: AGPL-3.0-only
// Finds the running game whatever program runs it, opens it, and puts the mod's files in or takes them out.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

static class Game_ {
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, int flags, StringBuilder s, ref int size);
    static IntPtr known; static string log = "";
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
    // As a mod: phone_station.asi writes the number of the process it is in at the top of its log.
    static uint pid_; static IntPtr held; static bool asked;
    public static uint Pid { get { if (!asked) { asked = true; if (Program.IsMod) try { using (var f = new FileStream(Path.Combine(Program.Here, "..", "phone_station.log"), FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)) using (var r = new StreamReader(f)) { var l = r.ReadLine() ?? ""; if (l.StartsWith("pid ")) uint.TryParse(l.Substring(4), out pid_); } } catch { } if (pid_ != 0) held = OpenProcess(0x1000, false, pid_); } return pid_; } }
    public static bool Open { get { uint c; if (Pid != 0 && held != IntPtr.Zero) return GetExitCodeProcess(held, out c) && c == 259; return Win.Game != IntPtr.Zero; } }
    // VISE writes its log beside the program the game runs in.
    public static string Log { get {
        if (Pid != 0) return Path.GetFullPath(Path.Combine(Program.Here, "..", "..", "vise.log")); var g = Win.Game; if (g == IntPtr.Zero) return ""; if (g == known && log != "") return log; known = g; uint pid; GetWindowThreadProcessId(g, out pid);
        var p = OpenProcess(0x1000, false, pid); if (p == IntPtr.Zero) return ""; var s = new StringBuilder(1024); int n = s.Capacity; bool ok = QueryFullProcessImageName(p, 0, s, ref n); CloseHandle(p);
        log = ok ? Path.Combine(Path.GetDirectoryName(s.ToString()), "vise.log") : ""; Program.Log("game log " + (File.Exists(log) ? "found" : "missing: is VISE on?")); return log; } }

    static readonly string LauncherFile = Path.Combine(Program.Dir, "game-launcher.txt");
    public static void Launch() {
        if (Open) return; string f = ""; try { f = File.ReadAllText(LauncherFile).Trim(); } catch { }
        if (!File.Exists(f)) { using (var d = new OpenFileDialog { Title = Set.L("เลือกโปรแกรมที่ใช้เปิดเกม (launcher)", "Choose the program that starts the game (launcher)"), Filter = Set.L("โปรแกรม|*.exe", "Programs|*.exe") }) { if (d.ShowDialog() != DialogResult.OK) return; f = d.FileName; } File.WriteAllText(LauncherFile, f); }
        string name = Path.GetFileNameWithoutExtension(f); if (Process.GetProcessesByName(name).Length > 0) return;
        try { var g = new ProcessStartInfo(f, name.StartsWith("tequila-launcher", StringComparison.OrdinalIgnoreCase) ? "--play" : "") { WorkingDirectory = Path.GetDirectoryName(f), UseShellExecute = false }; g.EnvironmentVariables["__COMPAT_LAYER"] = "RunAsInvoker"; Process.Start(g); }
        catch (Exception e) { MessageBox.Show(Set.L("เปิดเกมไม่ได้: ", "Could not start the game: ") + e.Message, Set.L("วิทยุ", "Radio")); }
    }

    static readonly string[][] Files = { new[] { "plugins", "phone_station.asi" }, new[] { "scripts", "phone_radio.luau" }, new[] { "scripts", "phone_radio.png" }, new[] { "scripts", "phone_radio2.png" }, new[] { "scripts", "phone_radio3.png" } };
    // The folder itself or one just below it, wherever VISE is.
    public static List<string> Places(string root) {
        var r = new List<string>(); var look = new List<string> { root }; try { look.AddRange(Directory.GetDirectories(root)); } catch { }
        foreach (var d in look) if (File.Exists(Path.Combine(d, "vise_core.dll"))) r.Add(d); return r;
    }
    public static string Install(string root, bool put) {
        var where = Places(root); string run = Log; if (Open && (run == "" || where.Exists(d => run.StartsWith(d, StringComparison.OrdinalIgnoreCase)))) return Set.L("ปิดเกมก่อน", "Close the game first"); if (where.Count == 0) return Set.L("ไม่เจอ VISE ในโฟลเดอร์นี้ ต้องลงหรือเปิด VISE ก่อน (หาไฟล์ vise_core.dll ไม่เจอ)", "VISE is not in this folder. Install or turn on VISE first (vise_core.dll not found)");
        string mod = Path.Combine(Program.Dir, "mod"); if (put) foreach (var f in Files) if (!File.Exists(Path.Combine(mod, f[0], f[1]))) return Set.L("ไฟล์ของม็อดไม่ครบ: ", "A mod file is missing: ") + f[1];
        try { foreach (var d in where) foreach (var f in Files) { string to = Path.Combine(d, f[0], f[1]); if (put) { Directory.CreateDirectory(Path.GetDirectoryName(to)); File.Copy(Path.Combine(mod, f[0], f[1]), to, true); } else if (File.Exists(to)) File.Delete(to); } }
        catch (Exception e) { return Set.L("ทำไม่สำเร็จ: ", "Failed: ") + e.Message; }
        return (put ? Set.L("ลงแล้ว ", "Installed in ") : Set.L("ถอดแล้ว ", "Removed from ")) + where.Count + Set.L(" ที่:\n", " place(s):\n") + string.Join("\n", where);
    }
    public static void Ask(IWin32Window w, bool put) {
        using (var d = new FolderBrowserDialog { Description = put ? Set.L("เลือกโฟลเดอร์ของตัวรันเกมที่มี VISE อยู่", "Choose the game runner's folder that has VISE") : Set.L("เลือกโฟลเดอร์ที่จะถอดม็อดออก", "Choose the folder to remove the mod from") }) if (d.ShowDialog(w) == DialogResult.OK) MessageBox.Show(w, Install(d.SelectedPath, put), Set.L("วิทยุ", "Radio"));
    }
}
