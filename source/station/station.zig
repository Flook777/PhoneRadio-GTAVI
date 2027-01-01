// SPDX-License-Identifier: AGPL-3.0-only
// phone_station: puts one station of the game's own that has no music and is never shown
// onto the radio wheel, with PhoneRadio's logo. For GTA VI Xbox Series build 1.0.2.1 only.
// It calls and hooks nothing in the game. It checks every value it relies on first and leaves the
// game alone if one differs; what it changes is in memory only and gone when the game closes.
// Where things are was learnt from AuxVI's published source (MenfaMAN/auxvi) and VISE's radio notes.
const std = @import("std");
const w = std.os.windows;
extern "kernel32" fn GetModuleHandleA(?[*:0]const u8) callconv(.winapi) ?w.HMODULE;
extern "kernel32" fn GetProcAddress(w.HMODULE, [*:0]const u8) callconv(.winapi) ?*anyopaque;
extern "kernel32" fn GetCurrentProcess() callconv(.winapi) w.HANDLE;
extern "kernel32" fn ReadProcessMemory(w.HANDLE, usize, *anyopaque, usize, ?*usize) callconv(.winapi) w.BOOL;
extern "kernel32" fn WriteProcessMemory(w.HANDLE, usize, *const anyopaque, usize, ?*usize) callconv(.winapi) w.BOOL;
extern "kernel32" fn CreateThread(?*anyopaque, usize, *const fn (?*anyopaque) callconv(.winapi) u32, ?*anyopaque, u32, ?*u32) callconv(.winapi) ?w.HANDLE;
extern "kernel32" fn CloseHandle(w.HANDLE) callconv(.winapi) w.BOOL;
var self: ?w.HMODULE = null;
extern "kernel32" fn GetModuleFileNameA(?w.HMODULE, [*]u8, u32) callconv(.winapi) u32;
extern "kernel32" fn Sleep(u32) callconv(.winapi) void;
extern "kernel32" fn CreateProcessA(?[*:0]const u8, ?[*:0]u8, ?*anyopaque, ?*anyopaque, w.BOOL, u32, ?*anyopaque, ?[*:0]const u8, *Startup, *[4]usize) callconv(.winapi) w.BOOL;
extern "kernel32" fn GetFileAttributesA([*:0]const u8) callconv(.winapi) u32;
extern "advapi32" fn OpenProcessToken(w.HANDLE, u32, *w.HANDLE) callconv(.winapi) w.BOOL;
extern "advapi32" fn GetTokenInformation(w.HANDLE, u32, *u32, u32, *u32) callconv(.winapi) w.BOOL;
const Startup = extern struct { cb: u32 = 104, rest: [100]u8 align(4) = @splat(0) };
extern "user32" fn FindWindowA(?[*:0]const u8, ?[*:0]const u8) callconv(.winapi) ?w.HWND;
extern "user32" fn IsWindowVisible(w.HWND) callconv(.winapi) w.BOOL;
extern "user32" fn GetForegroundWindow() callconv(.winapi) ?w.HWND;
extern "user32" fn GetWindowThreadProcessId(w.HWND, *u32) callconv(.winapi) u32;
extern "user32" fn SetForegroundWindow(w.HWND) callconv(.winapi) w.BOOL;
extern "kernel32" fn GetCurrentProcessId() callconv(.winapi) u32;

const MANAGER = 0x0AB5CDF8;
const BUILD = 0x6AF783D4;
const LIST = 0x40;
const COUNT = 0x840;
const WHEEL = 0x964;
const CHANGED = 0x978;
const SETTINGS = 0x360;
const NO_MUSIC = 0x651;
const STATIONS = 141;
const ON_WHEEL = 22;
const HIDDEN_FLAGS = 0xaaa01010;
const SHOWN_FLAGS = 0xaaa00010;
const LAST_ORDER = 0x59d8; // the last station of the wheel
const NAME = 0x32f2b46a; // the game's own word for "music"; the Thai mod has it as "เพลง"

pub const Ours = struct { code: u32, logo: u64 };
// The code of the empty station, and the key VISE gives the picture phone_radio.luau loads.
pub const ours = [_]Ours{.{ .code = 0xad6a81fd, .logo = 0xE5403B34E0B24589 }};
const Tile = [6]u32;

var log_buf: [2048]u8 = undefined;
var log_file: ?std.fs.File = null;
fn say(comptime f: []const u8, args: anytype) void {
    const file = log_file orelse return;
    var line: [512]u8 = undefined;
    const s = std.fmt.bufPrint(&line, f ++ "\r\n", args) catch return;
    file.writeAll(s) catch {};
}
fn read(comptime T: type, at: usize) ?T {
    var v: T = undefined;
    var n: usize = 0;
    if (ReadProcessMemory(GetCurrentProcess(), at, @ptrCast(&v), @sizeOf(T), &n) == 0 or n != @sizeOf(T)) return null;
    return v;
}
fn write(comptime T: type, at: usize, v: T) bool {
    var n: usize = 0;
    return WriteProcessMemory(GetCurrentProcess(), at, @ptrCast(&v), @sizeOf(T), &n) != 0 and n == @sizeOf(T);
}
fn stamp(base: usize) ?u32 {
    if ((read(u16, base) orelse return null) != 0x5a4d) return null;
    const at = base + (read(u32, base + 0x3c) orelse return null);
    if ((read(u32, at) orelse return null) != 0x4550) return null;
    return read(u32, at + 8);
}

// Kept for the life of the game: it reads them for as long as it runs.
var settings: [ours.len][64]u32 align(64) = @splat(@splat(0));
var tiles: [512]Tile align(64) = undefined;

pub const Outcome = enum { done, not_ready, differs, failed };
pub fn show(m: usize) Outcome {
    const count = read(u32, m + COUNT) orelse return .not_ready;
    if (count < 2) return .not_ready;
    if (count != STATIONS or (read(u32, m + WHEEL) orelse 0) != ON_WHEEL or (read(u8, m + CHANGED) orelse 1) != 0) return .differs;
    var at: [ours.len]usize = @splat(0);
    var last: u32 = 0;
    for (0..count) |i| {
        const s = read(u64, m + LIST + i * 8) orelse return .failed;
        const p = read(u64, s + SETTINGS) orelse return .failed;
        const set = read([16]u32, p) orelse return .failed;
        if (i < ON_WHEEL) last = @max(last, set[3]);
        for (ours, 0..) |o, k| if (set[2] == o.code) {
            // empty: no tracks, no music, nothing playing, and laid out as when this was written
            if (at[k] != 0 or set[0] != HIDDEN_FLAGS or set[15] != 0 or (read(u8, s + NO_MUSIC) orelse 0) != 1 or (read(u32, s + 0x14) orelse 1) != 0) return .differs;
            settings[k][0..16].* = set;
            at[k] = s;
        };
    }
    for (at) |s| if (s == 0) return .differs;
    if (last != LAST_ORDER) return .differs;
    const table = read(u64, m + 8) orelse return .failed;
    const n = read([2]u16, m + 0x10) orelse return .failed;
    if (n[0] < 20 or n[0] > 400 or n[0] > n[1]) return .differs;
    for (0..n[0]) |i| {
        tiles[i] = read(Tile, table + i * @sizeOf(Tile)) orelse return .failed;
        for (ours) |o| if (tiles[i][0] == o.code) return .differs;
    }
    for (ours, 0..) |o, k| {
        tiles[n[0] + k] = .{ o.code, NAME, @truncate(o.logo), @truncate(o.logo >> 32), 0, 0 };
        settings[k][0] = SHOWN_FLAGS;
        settings[k][3] = LAST_ORDER + 100 * (@as(u32, @intCast(k)) + 1);
    }
    // the longer table goes in before its length, so the game never reads past its end
    const more: u16 = n[0] + @as(u16, ours.len);
    if (!write(u64, m + 8, @intFromPtr(&tiles)) or !write([2]u16, m + 0x10, .{ more, more })) return .failed;
    for (at, 0..) |s, k| if (!write(u64, s + SETTINGS, @intFromPtr(&settings[k])) or !write(u8, s + NO_MUSIC, 0)) return .failed;
    if (!write(u8, m + CHANGED, 1)) return .failed;
    return .done;
}
// Windows lets only the program in front give the front away. The game is in front when the music panel
// opens, so the game's own process hands it over, once each time the panel appears.
fn front(_: ?*anyopaque) callconv(.winapi) u32 {
    var given = false;
    while (true) {
        Sleep(60);
        const panel = FindWindowA(null, "PhoneRadio panel") orelse {
            given = false;
            continue;
        };
        if (IsWindowVisible(panel) == 0) {
            given = false;
            continue;
        }
        if (given) continue;
        const top = GetForegroundWindow() orelse continue;
        var owner: u32 = 0;
        _ = GetWindowThreadProcessId(top, &owner);
        if (top == panel) given = true;
        if (owner == GetCurrentProcessId()) given = SetForegroundWindow(panel) != 0;
    }
}
// The music player that comes with the mod. It closes by itself with the game. If the game runs as
// administrator the player is opened through Explorer, so that it does not.
fn player(folder: []const u8) void {
    var exe: [1200]u8 = undefined;
    const file = std.fmt.bufPrintZ(&exe, "{s}PhoneRadio\\PhoneRadio.exe", .{folder}) catch return;
    if (GetFileAttributesA(file) == 0xffffffff) return;
    var token: w.HANDLE = undefined;
    var admin: u32 = 0;
    var size: u32 = 0;
    if (OpenProcessToken(GetCurrentProcess(), 8, &token) != 0) {
        _ = GetTokenInformation(token, 20, &admin, 4, &size);
        _ = CloseHandle(token);
    }
    var line: [1300]u8 = undefined;
    const cmd = (if (admin != 0) std.fmt.bufPrintZ(&line, "explorer.exe \"{s}\"", .{file}) else std.fmt.bufPrintZ(&line, "\"{s}\"", .{file})) catch return;
    var start: Startup = .{};
    var made: [4]usize = @splat(0);
    const ok = CreateProcessA(null, cmd, null, null, 0, 0, null, null, &start, &made) != 0;
    if (ok) {
        _ = CloseHandle(@ptrFromInt(made[0]));
        _ = CloseHandle(@ptrFromInt(made[1]));
    }
    say("player started {}, through Explorer {}", .{ ok, admin != 0 });
}
fn work(_: ?*anyopaque) callconv(.winapi) u32 {
    // the log goes beside this file
    var path: [1024]u8 = undefined;
    const n = GetModuleFileNameA(self, &path, 1000);
    if (n > 4 and n < 1000) {
        @memcpy(path[n - 3 ..][0..3], "log");
        log_file = std.fs.createFileAbsolute(path[0..n], .{}) catch null;
    }
    say("pid {d}", .{GetCurrentProcessId()});
    var tries: u32 = 0;
    const base: usize = while (tries < 600) : (tries += 1) {
        if (GetModuleHandleA("ViceHook.dll")) |h| if (GetProcAddress(h, "getGameBase")) |f| {
            const get: *const fn () callconv(.c) ?*anyopaque = @ptrCast(@alignCast(f));
            if (get()) |b| break @intFromPtr(b);
        };
        Sleep(500);
    } else return 0;
    if (std.mem.lastIndexOfScalar(u8, path[0..@min(n, 1000)], '\\')) |at| player(path[0 .. at + 1]);
    if ((stamp(base) orelse 0) != BUILD) {
        say("another build of the game: nothing done", .{});
        return 0;
    }
    tries = 0;
    while (tries < 900) : (tries += 1) {
        Sleep(1000);
        const m = read(u64, base + MANAGER) orelse continue;
        if (m == 0) continue;
        const r = show(m);
        if (r == .not_ready) continue;
        say("result {s}: {d} stations, {d} on the wheel", .{ @tagName(r), read(u32, m + COUNT) orelse 0, read(u32, m + WHEEL) orelse 0 });
        if (r != .done) return 0;
        for (0..20) |i| {
            Sleep(if (i < 10) 500 else 6000);
            const now = read(u64, m + 0xF60) orelse 0;
            say("after: {d} stations, {d} on the wheel, changed {d}, tiles {d}, current {x}", .{ read(u32, m + COUNT) orelse 0, read(u32, m + WHEEL) orelse 0, read(u8, m + CHANGED) orelse 9, read(u16, m + 0x10) orelse 0, now });
        }
        return 0;
    }
    return 0;
}
pub export fn DllMain(me: w.HINSTANCE, why: w.DWORD, _: ?*anyopaque) callconv(.winapi) w.BOOL {
    if (why == 1) self = @ptrCast(me);
    if (why == 1) for ([_]*const fn (?*anyopaque) callconv(.winapi) u32{ work, front }) |job| if (CreateThread(null, 0, job, null, 0, null)) |t| {
        _ = CloseHandle(t);
    };
    return 1;
}

// A made-up radio with the layout seen in the game, to prove the checks and the writes.
const Fake = struct {
    mem: [0x1000]u8 align(16) = @splat(0),
    st: [STATIONS][0x700]u8 align(16) = undefined,
    set: [STATIONS][16]u32 = undefined,
    tl: [24]Tile = @splat(@splat(7)),
    fn put(comptime V: type, b: []u8, at: usize, v: V) void {
        @memcpy(b[at..][0..@sizeOf(V)], std.mem.asBytes(&v));
    }
    fn init(t: *Fake) usize {
        t.mem = @splat(0);
        t.tl = @splat(@splat(7));
        const m = @intFromPtr(&t.mem);
        for (0..STATIONS) |i| {
            t.st[i] = @splat(0);
            t.set[i] = @splat(0);
            t.set[i][0] = if (i < ON_WHEEL) SHOWN_FLAGS else HIDDEN_FLAGS;
            t.set[i][2] = 1000 + @as(u32, @intCast(i));
            t.set[i][3] = if (i < ON_WHEEL) @as(u32, @intCast(i)) * 1000 + 2000 else 15000;
            t.set[i][15] = 1;
            put(u64, &t.st[i], SETTINGS, @intFromPtr(&t.set[i]));
            put(u64, &t.mem, LIST + i * 8, @intFromPtr(&t.st[i]));
        }
        t.set[21][3] = LAST_ORDER;
        for ([ours.len]usize{64}, 0..) |i, k| {
            t.set[i][2] = ours[k].code;
            t.set[i][15] = 0;
            t.st[i][NO_MUSIC] = 1;
        }
        put(u32, &t.mem, COUNT, STATIONS);
        put(u32, &t.mem, WHEEL, ON_WHEEL);
        put(u64, &t.mem, 8, @intFromPtr(&t.tl));
        put([2]u16, &t.mem, 0x10, .{ 24, 24 });
        return m;
    }
};
test "shows the empty station and touches no other" {
    const t = try std.testing.allocator.create(Fake);
    defer std.testing.allocator.destroy(t);
    const m = t.init();
    try std.testing.expectEqual(Outcome.done, show(m));
    try std.testing.expectEqual(@as(u8, 1), read(u8, m + CHANGED).?);
    try std.testing.expectEqual([2]u16{ 25, 25 }, read([2]u16, m + 0x10).?);
    var moved: usize = 0;
    for (0..STATIONS) |i| {
        const p = read(u64, @intFromPtr(&t.st[i]) + SETTINGS).?;
        if (p != @intFromPtr(&t.set[i])) moved += 1;
    }
    try std.testing.expectEqual(@as(usize, 1), moved);
    const s = read([16]u32, read(u64, @intFromPtr(&t.st[64]) + SETTINGS).?).?;
    try std.testing.expectEqual([4]u32{ SHOWN_FLAGS, 0, ours[0].code, LAST_ORDER + 100 }, s[0..4].*);
    const e = read(Tile, read(u64, m + 8).? + 24 * 24).?;
    try std.testing.expectEqual(ours[0].logo, @as(u64, e[2]) | @as(u64, e[3]) << 32);
    try std.testing.expectEqual(@as(u32, 7), read(Tile, read(u64, m + 8).? + 23 * 24).?[0]);
}
test "leaves a game that looks different alone" {
    const t = try std.testing.allocator.create(Fake);
    defer std.testing.allocator.destroy(t);
    for (0..6) |case| {
        const m = t.init();
        switch (case) {
            0 => Fake.put(u32, &t.mem, COUNT, 140),
            1 => Fake.put(u32, &t.mem, WHEEL, 25),
            2 => t.set[64][2] = 5,
            3 => t.set[64][15] = 1,
            4 => t.st[64][0x14] = 1,
            else => t.set[21][3] = 9,
        }
        const before = t.mem;
        try std.testing.expectEqual(Outcome.differs, show(m));
        try std.testing.expectEqualSlices(u8, &before, &t.mem);
    }
    const m = t.init();
    Fake.put(u32, &t.mem, COUNT, 0);
    try std.testing.expectEqual(Outcome.not_ready, show(m));
}
