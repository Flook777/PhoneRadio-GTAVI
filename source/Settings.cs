// SPDX-License-Identifier: AGPL-3.0-only
// Everything that can be changed from the phone or the panel; kept in settings.txt as key=value.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;

static class Set {
    static readonly string F = Path.Combine(Program.Dir, "settings.txt"); static readonly object one = new object();
    // key -> allowed values, the first is the default; keys k* hold a Windows key code
    static readonly Dictionary<string, string[]> all = new Dictionary<string, string[]> {
        { "lang", new[] { "th", "en" } }, { "duck", new[] { "30", "15", "50", "100" } }, { "phone", new[] { "0", "1" } }, { "side", new[] { "1", "0" } }, { "lyrics", new[] { "1", "0" } }, { "lsize", new[] { "100", "80", "130" } },
        { "card", new[] { "map", "lt", "rt", "rb", "off" } }, { "csize", new[] { "100", "80", "125" } }, { "color", new[] { "ec4899", "7c3aed", "0ea5e9", "22c55e", "f59e0b", "ef4444" } },
        { "knext", null }, { "kprev", null }, { "kpause", null }, { "kup", null }, { "kdown", null }, { "kpanel", null } };
    static readonly int[] keys = { 0x22, 0x21, 0xDC, 0xBB, 0xBD, 0x2E, 0xDB, 0xDD, 0xBA, 0xDE, 0xBF, 0x23, 0x24, 0x13 };
    static readonly string[] act = { "knext", "kprev", "kpause", "kup", "kdown", "kpanel" }; static readonly Dictionary<string, string> now = new Dictionary<string, string>();
    static Set() { foreach (var p in all) now[p.Key] = p.Value != null ? p.Value[0] : keys[Array.IndexOf(act, p.Key)].ToString(); if (!File.Exists(F) && System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName != "th") now["lang"] = "en"; try { foreach (var l in File.ReadAllLines(F)) { int i = l.IndexOf('='); if (i > 0) Try(l.Substring(0, i), l.Substring(i + 1)); } } catch { } }
    static bool Try(string k, string v) { string[] ok; int n; if (!all.TryGetValue(k, out ok)) return false; if (ok != null ? Array.IndexOf(ok, v) < 0 : !int.TryParse(v, out n) || Array.IndexOf(keys, n) < 0) return false;
        if (ok == null) foreach (var a in act) if (a != k && now[a] == v) now[a] = now[k];   // two actions never share a key
        now[k] = v; return true; }
    public static bool Put(string k, string v) { lock (one) { if (!Try(k, v)) return false; var s = new StringBuilder(); foreach (var p in now) s.AppendLine(p.Key + "=" + p.Value); try { File.WriteAllText(F, s.ToString()); } catch { } return true; } }
    public static string L(string th, string en) { return Get("lang") == "en" ? en : th; }   // what the user reads, in the chosen language
    public static string Get(string k) { lock (one) return now[k]; } public static int Int(string k) { return int.Parse(Get(k)); }
    public static int Action(int vk) { lock (one) return Array.FindIndex(act, a => now[a] == vk.ToString()) + 1; }
    public static Color Accent { get { return ColorTranslator.FromHtml("#" + Get("color")); } }
    public static string Json() { lock (one) return new JavaScriptSerializer().Serialize(now); }
}
