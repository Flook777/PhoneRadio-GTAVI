// SPDX-License-Identifier: AGPL-3.0-only
// Next / previous / pause and the song's name on an iPhone, over Bluetooth LE, with Apple's published
// Apple Media Service. Talks only to a phone that carries the chosen name; nothing goes on the internet.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices.WindowsRuntime;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Windows.Devices.Bluetooth;
using Windows.Devices.Bluetooth.Advertisement;
using Windows.Devices.Bluetooth.GenericAttributeProfile;
using Windows.Devices.Enumeration;

class Ams {
    static readonly Guid Service = new Guid("89D3502B-0F36-433A-8EF4-C502AD55F8DC"), Command = new Guid("9B3C81D8-57B1-4A8A-B8DF-0E56F7CA51C2"), Update = new Guid("2F7CABCE-808D-411F-9A0C-BB92BA96C102");
    public volatile string Title = "", Artist = "", Note = "";
    public volatile bool Ready;
    readonly Func<string, bool> confirm; readonly object one = new object();
    BluetoothLEDevice dev; GattDeviceService svc; GattCharacteristic cmd, upd; int busy;
    public Ams(Func<string, bool> confirmPin) { confirm = confirmPin; }

    static readonly string IdFile = System.IO.Path.Combine(Program.Dir, "phone-id.txt");
    static string SavedId() { try { return System.IO.File.ReadAllText(IdFile).Trim(); } catch { return "-"; } }
    static T W<T>(Task<T> t, int ms) { if (!t.Wait(ms)) throw new TimeoutException("no answer from the phone"); return t.Result; }
    void Run(Action a) {
        if (Interlocked.Exchange(ref busy, 1) == 1) return;
        ThreadPool.QueueUserWorkItem(delegate { try { a(); } catch (Exception e) { Note = Set.L("ข้ามเพลง: ", "Skip: ") + e.GetBaseException().Message; Program.Log("ams " + e.GetBaseException().Message); } finally { busy = 0; } });
    }
    // A phone linked before: just open it again.
    public void Reopen(string name) {
        Run(delegate {
            foreach (var d in W(DeviceInformation.FindAllAsync(BluetoothLEDevice.GetDeviceSelectorFromPairingState(true)).AsTask(), 8000))
                if ((d.Name == name || d.Id == SavedId()) && Open(W(BluetoothLEDevice.FromIdAsync(d.Id).AsTask(), 8000))) return;
            Note = Set.L("ยังข้ามเพลงไม่ได้ กด \"เปิดปุ่มข้ามเพลง\"", "Skipping is not set up. Press \"Turn on skip buttons\"");
        });
    }
    // First time: the phone must be unlocked on its Settings > Bluetooth page.
    public void Link(string name) {
        Run(delegate {
            Note = Set.L("กำลังหา iPhone ...", "Looking for the iPhone ..."); var seen = new Dictionary<ulong, BluetoothLEAdvertisementReceivedEventArgs>();
            var w = new BluetoothLEAdvertisementWatcher { ScanningMode = BluetoothLEScanningMode.Active };
            w.Received += (s, e) => { bool apple = false; foreach (var m in e.Advertisement.ManufacturerData) if (m.CompanyId == 0x004C) apple = true;
                if (apple && e.IsConnectable && e.RawSignalStrengthInDBm >= -80) lock (seen) seen[e.BluetoothAddress] = e; };
            w.Start(); Thread.Sleep(7000); w.Stop();
            var list = new List<BluetoothLEAdvertisementReceivedEventArgs>(); lock (seen) list.AddRange(seen.Values);
            list.Sort((a, b) => b.RawSignalStrengthInDBm.CompareTo(a.RawSignalStrengthInDBm)); Program.Log("apple devices near: " + list.Count);
            for (int i = 0; i < list.Count && i < 8; i++) {
                BluetoothLEDevice d = null; bool keep = false;
                try {
                    d = W(BluetoothLEDevice.FromBluetoothAddressAsync(list[i].BluetoothAddress, list[i].BluetoothAddressType).AsTask(), 5000); if (d == null) continue;
                    string who = NameOf(d); int db = list[i].RawSignalStrengthInDBm;
                    // An iPhone that does not know this PC only says "iPhone": then it must be right beside it, and its owner still has to accept on its screen.
                    bool mine = who == name || (who == "iPhone" && db >= -70); Program.Log("  " + db + " dBm " + (who == name ? "the phone" : mine ? "an iPhone right here" : "another device")); if (!mine) continue;
                    if (!d.DeviceInformation.Pairing.IsPaired) {
                        Note = Set.L("เจอแล้ว ดูที่ iPhone กดจับคู่", "Found. Accept pairing on the iPhone"); var c = d.DeviceInformation.Pairing.Custom;
                        c.PairingRequested += (s, a) => { var wait = a.GetDeferral(); try { if (a.PairingKind == DevicePairingKinds.ConfirmOnly || confirm(a.Pin)) a.Accept(); } finally { wait.Complete(); } };
                        var r = W(c.PairAsync(DevicePairingKinds.ConfirmOnly | DevicePairingKinds.ConfirmPinMatch, DevicePairingProtectionLevel.Encryption).AsTask(), 45000);
                        Program.Log("  pairing: " + r.Status); if (r.Status != DevicePairingResultStatus.Paired && r.Status != DevicePairingResultStatus.AlreadyPaired) { Note = Set.L("จับคู่ไม่ผ่าน: ", "Pairing failed: ") + r.Status; return; }
                    }
                    keep = Open(d); if (keep) System.IO.File.WriteAllText(IdFile, d.DeviceId); return;
                } catch (Exception e) { Program.Log("  " + e.GetBaseException().Message); } finally { if (d != null && !keep) d.Dispose(); }
            }
            Note = Set.L("ไม่เจอ iPhone ชื่อ ", "No iPhone named ") + name + Set.L(" เปิดหน้า Settings > Bluetooth ค้างไว้ แล้วลองใหม่", ". Keep Settings > Bluetooth open and try again");
        });
    }
    static string NameOf(BluetoothLEDevice d) {
        try {
            var s = W(d.GetGattServicesForUuidAsync(GattServiceUuids.GenericAccess, BluetoothCacheMode.Uncached).AsTask(), 8000);
            foreach (var x in s.Services) foreach (var c in W(x.GetCharacteristicsForUuidAsync(GattCharacteristicUuids.GapDeviceName).AsTask(), 5000).Characteristics) {
                var v = W(c.ReadValueAsync(BluetoothCacheMode.Uncached).AsTask(), 5000); if (v.Status == GattCommunicationStatus.Success) return Encoding.UTF8.GetString(v.Value.ToArray()).TrimEnd('\0'); }
        } catch (Exception e) { Program.Log("  name: " + e.GetBaseException().Message); }
        return d.Name;
    }
    bool Open(BluetoothLEDevice d) {
        if (d == null) return false;
        var s = W(d.GetGattServicesForUuidAsync(Service, BluetoothCacheMode.Uncached).AsTask(), 15000);
        if (s.Services.Count == 0) { Program.Log("no media service: " + s.Status); Note = Set.L("iPhone ยังไม่เปิดให้คุมเพลง (", "The iPhone does not allow music control yet (") + s.Status + ")"; return false; }
        var sv = s.Services[0]; GattCharacteristic a = null, b = null;
        foreach (var c in W(sv.GetCharacteristicsAsync(BluetoothCacheMode.Uncached).AsTask(), 10000).Characteristics) { if (c.Uuid == Command) a = c; if (c.Uuid == Update) b = c; }
        if (a == null) { Note = Set.L("iPhone ไม่ให้คำสั่งข้ามเพลง", "The iPhone does not offer a skip command"); return false; }
        W(a.WriteClientCharacteristicConfigurationDescriptorAsync(GattClientCharacteristicConfigurationDescriptorValue.Notify).AsTask(), 10000);
        if (b != null) {
            b.ValueChanged += (x, e) => { var v = e.CharacteristicValue.ToArray(); if (v.Length < 3 || v[0] != 2) return; string t = Encoding.UTF8.GetString(v, 3, v.Length - 3); if (v[1] == 0) Artist = t; if (v[1] == 2) Title = t; };
            W(b.WriteClientCharacteristicConfigurationDescriptorAsync(GattClientCharacteristicConfigurationDescriptorValue.Notify).AsTask(), 10000);
            W(b.WriteValueAsync(new byte[] { 2, 0, 2 }.AsBuffer(), GattWriteOption.WriteWithResponse).AsTask(), 10000);
        }
        dev = d; svc = sv; cmd = a; upd = b; Ready = true; Note = Set.L("ข้ามเพลงใช้ได้แล้ว", "Skipping works"); Program.Log("media control ready");
        d.ConnectionStatusChanged += (x, o) => { Program.Log("phone LE " + x.ConnectionStatus); };
        return true;
    }
    // id: 1 next, 2 previous, 3 play or pause
    public bool Send(int id) {
        var c = cmd; if (!Ready || c == null) return false; byte v = (byte)(id == 1 ? 3 : id == 2 ? 4 : 2);
        ThreadPool.QueueUserWorkItem(delegate { lock (one) try { var r = W(c.WriteValueAsync(new[] { v }.AsBuffer(), GattWriteOption.WriteWithResponse).AsTask(), 4000); Program.Log("command " + v + " " + r); if (r != GattCommunicationStatus.Success) Note = Set.L("iPhone ไม่ตอบ: ", "The iPhone did not answer: ") + r; else Note = Set.L("ข้ามเพลงใช้ได้แล้ว", "Skipping works"); } catch (Exception e) { Program.Log("command " + e.GetBaseException().Message); Note = Set.L("iPhone ไม่ตอบ", "The iPhone did not answer"); } });
        return true;
    }
}
