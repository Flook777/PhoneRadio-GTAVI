//! The in-game music panel in a desktop window, used with mouse and keyboard, without the game. The glue is that
//! of `car.rs`, as far as the YouTube Music source needs it.
//!
//!   panelwindow [data folder] [--no-player] [--script <file> --shots <folder>]
//!
//! With `--script` no window is made: the file's commands press the panel and `shot` saves what the window would
//! show. One a line (`#`: comment; x and y are the window's pixels, as in a shot): `wait <ms>`, `move x y`,
//! `click x y`, `rclick x y`, `wheel <notches, down counted up>`, `key <name>`, `type <text>`,
//! `clickzone <beginning of a zone's Debug text>`, `zones`, `shot <name>`, `state`.
#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use spotify_radio::browse::{self, Asked, Browser, Key, SETTINGS, TABS};
use spotify_radio::covers::Covers;
use spotify_radio::desktop::Desktop;
use spotify_radio::grid::{self, Way};
use spotify_radio::library::{Library, Source};
use spotify_radio::paint::{Canvas, Fonts, clock};
use spotify_radio::prefs::{self, Prefs};
use spotify_radio::screen::tube_view::{self, Pressed, Zone};
use spotify_radio::screen::{self, Hints, Look, Screen, Sprite};
use spotify_radio::search::{self, Typed};
use spotify_radio::soloist::Now;
use spotify_radio::stay::Foot;
use spotify_radio::tube::Tube;
use spotify_radio::{clipboard, limit, modes, words, ytmusic};

/// The window's client area, and the part of the 1920 x 1080 screen it shows: from (0, TOP).
const WIDE: u32 = 1480;
const TALL: u32 = 760;
const TOP: f32 = 256.0;
/// Where `screen` puts the panel and how much it shrinks it (its own constants are not public).
const PANEL_AT: [f32; 2] = [36.0, 296.0];
const SHOWN: f32 = 0.9;
const GROUND: [u8; 4] = [9, 8, 13, 255];
/// The account's two rows and the settings.
const ACCOUNT_ROWS: usize = 2;
const ROWS: usize = ACCOUNT_ROWS + prefs::TUBE_ROWS.len();
const SAID_FOR: Duration = Duration::from_secs(4);
const FRAME: Duration = Duration::from_millis(33);
/// After a press or a movement of the mouse a picture may come this soon.
const QUICK: Duration = Duration::from_millis(15);

static STOP: AtomicBool = AtomicBool::new(false);

// ---- The log.

static LOG: OnceLock<Mutex<File>> = OnceLock::new();

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn log(text: &str) {
    let mut now = [0u16; 8];
    unsafe { GetLocalTime(&raw mut now) };
    let line = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {text}", now[0], now[1], now[3], now[4], now[5], now[6], now[7]);
    if let Some(file) = LOG.get() {
        let _ = writeln!(lock(file), "{line}");
    }
    // There may be no one to tell.
    let _ = writeln!(std::io::stdout(), "{line}");
}

// ---- Windows.

#[repr(C)]
struct Class {
    style: u32,
    procedure: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
    class_bytes: i32,
    window_bytes: i32,
    instance: *mut c_void,
    icon: *mut c_void,
    cursor: *mut c_void,
    brush: *mut c_void,
    menu: *const u16,
    name: *const u16,
}

#[repr(C)]
struct Message {
    window: *mut c_void,
    kind: u32,
    w: usize,
    l: isize,
    time: u32,
    at: [i32; 2],
    rest: u32,
}

#[repr(C)]
struct Paint {
    dc: *mut c_void,
    erase: i32,
    area: [i32; 4],
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
struct Track {
    size: u32,
    flags: u32,
    window: *mut c_void,
    hover: u32,
}

#[repr(C)]
struct Bitmap {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image: u32,
    across: i32,
    down: i32,
    used: u32,
    important: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(context: isize) -> i32;
    fn RegisterClassW(class: *const Class) -> u16;
    fn CreateWindowExW(extra: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, width: i32, height: i32, parent: *mut c_void, menu: *mut c_void, instance: *mut c_void, data: *mut c_void) -> *mut c_void;
    fn DefWindowProcW(window: *mut c_void, message: u32, w: usize, l: isize) -> isize;
    fn PeekMessageW(message: *mut Message, window: *mut c_void, first: u32, last: u32, remove: u32) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn MsgWaitForMultipleObjectsEx(count: u32, handles: *const *mut c_void, milliseconds: u32, wake: u32, flags: u32) -> u32;
    fn AdjustWindowRectEx(area: *mut [i32; 4], style: u32, menu: i32, extra: u32) -> i32;
    fn GetSystemMetrics(which: i32) -> i32;
    fn LoadCursorW(instance: *mut c_void, name: usize) -> *mut c_void;
    fn SetCursor(cursor: *mut c_void) -> *mut c_void;
    fn BeginPaint(window: *mut c_void, paint: *mut Paint) -> *mut c_void;
    fn EndPaint(window: *mut c_void, paint: *const Paint) -> i32;
    fn InvalidateRect(window: *mut c_void, area: *const [i32; 4], erase: i32) -> i32;
    fn TrackMouseEvent(track: *mut Track) -> i32;
    fn DestroyWindow(window: *mut c_void) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn SetDIBitsToDevice(dc: *mut c_void, x: i32, y: i32, width: u32, height: u32, from_x: i32, from_y: i32, first: u32, lines: u32, bits: *const u8, info: *const Bitmap, usage: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(now: *mut [u16; 8]);
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn CreateEventW(security: *mut c_void, manual: i32, set: i32, name: *const u16) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

/// What happened to the window, for the main loop. Places are the client area's.
enum Event {
    Move([f32; 2]),
    Left,
    Click([f32; 2]),
    Back([f32; 2]),
    /// Notches, down counted up.
    Wheel(i32),
    Key(u32),
    Close,
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
/// The picture as the window shows it: blue, green, red, alpha.
static PICTURE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// What is left of the wheel under a whole notch.
static TURNED: Mutex<i32> = Mutex::new(0);

fn place_of(l: isize) -> [f32; 2] {
    [f32::from(l as u16 as i16), f32::from((l >> 16) as u16 as i16)]
}

unsafe extern "system" fn procedure(window: *mut c_void, message: u32, w: usize, l: isize) -> isize {
    let told = |event| lock(&EVENTS).push(event);
    match message {
        // WM_MOUSEMOVE: asked to be told when the mouse leaves, too.
        0x200 => {
            let mut track = Track { size: size_of::<Track>() as u32, flags: 2, window, hover: 0 };
            unsafe { TrackMouseEvent(&raw mut track) };
            told(Event::Move(place_of(l)));
        }
        0x2A3 => told(Event::Left),
        // The class has no CS_DBLCLKS: a quick second press comes as a press.
        0x201 => told(Event::Click(place_of(l))),
        0x204 => told(Event::Back(place_of(l))),
        0x20A => {
            let mut turned = lock(&TURNED);
            *turned += i32::from((w >> 16) as u16 as i16);
            let notches = *turned / 120;
            *turned -= notches * 120;
            if notches != 0 {
                told(Event::Wheel(-notches));
            }
            return 0;
        }
        0x100 => {
            told(Event::Key(w as u32));
            return 0;
        }
        // WM_SETCURSOR: over the page the panel's own pointer is the one.
        0x20 if l as u16 == 1 => {
            unsafe { SetCursor(std::ptr::null_mut()) };
            return 1;
        }
        // WM_PAINT.
        0x0F => {
            let mut paint: Paint = unsafe { std::mem::zeroed() };
            let dc = unsafe { BeginPaint(window, &raw mut paint) };
            let picture = lock(&PICTURE);
            if picture.len() == (WIDE * TALL * 4) as usize {
                let info = Bitmap { size: size_of::<Bitmap>() as u32, width: WIDE as i32, height: -(TALL as i32), planes: 1, bits: 32, compression: 0, image: 0, across: 0, down: 0, used: 0, important: 0 };
                unsafe { SetDIBitsToDevice(dc, 0, 0, WIDE, TALL, 0, 0, 0, TALL, picture.as_ptr(), &raw const info, 0) };
            }
            drop(picture);
            unsafe { EndPaint(window, &raw const paint) };
            return 0;
        }
        // WM_ERASEBKGND: the picture covers all of it.
        0x14 => return 1,
        0x10 => {
            told(Event::Close);
            return 0;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn open_window() -> *mut c_void {
    let (name, title) = (wide("PhoneRadioTestPanel"), wide("PhoneRadio - test window"));
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = Class { style: 0, procedure, class_bytes: 0, window_bytes: 0, instance, icon: std::ptr::null_mut(), cursor: LoadCursorW(std::ptr::null_mut(), 32512), brush: std::ptr::null_mut(), menu: std::ptr::null(), name: name.as_ptr() };
        RegisterClassW(&raw const class);
        // Title, system menu, minimise; shown at once. Not to be resized.
        let style = 0x00C0_0000 | 0x0008_0000 | 0x0002_0000 | 0x1000_0000;
        let mut area = [0, 0, WIDE as i32, TALL as i32];
        AdjustWindowRectEx(&raw mut area, style, 0, 0);
        let (width, height) = (area[2] - area[0], area[3] - area[1]);
        let (x, y) = (((GetSystemMetrics(0) - width) / 2).max(0), ((GetSystemMetrics(1) - height) / 2).max(0));
        CreateWindowExW(0, name.as_ptr(), title.as_ptr(), style, x, y, width, height, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null_mut())
    }
}

/// Waits at most `most` for something to happen to the window, and takes it all in.
fn pump(most: Duration) {
    unsafe {
        // QS_ALLINPUT, MWMO_INPUTAVAILABLE.
        MsgWaitForMultipleObjectsEx(0, std::ptr::null(), most.as_millis() as u32, 0x4FF, 4);
        let mut message: Message = std::mem::zeroed();
        while PeekMessageW(&raw mut message, std::ptr::null_mut(), 0, 0, 1) != 0 {
            DispatchMessageW(&raw const message);
        }
    }
}

// ---- The sound.

#[repr(C)]
struct Format {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_a_second: u32,
    align: u16,
    bits: u16,
    extra: u16,
}

#[repr(C)]
struct Header {
    data: *mut i16,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut c_void,
    reserved: usize,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(out: *mut *mut c_void, device: u32, format: *const Format, callback: *mut c_void, instance: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(out: *mut c_void, header: *mut Header, size: u32) -> u32;
    fn waveOutWrite(out: *mut c_void, header: *mut Header, size: u32) -> u32;
    fn waveOutReset(out: *mut c_void) -> u32;
    fn waveOutUnprepareHeader(out: *mut c_void, header: *mut Header, size: u32) -> u32;
    fn waveOutClose(out: *mut c_void) -> u32;
}

const DONE: u32 = 1;
const BUFFERS: usize = 6;
/// Frames of a buffer: 10 ms at 48 kHz.
const FRAMES: usize = 480;

/// What the game does with `fill`: the sound is pulled as fast as the sound card plays it, and played.
fn play(side: &Desktop) {
    let event = unsafe { CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null()) };
    let format = Format { tag: 1, channels: 2, rate: 48_000, bytes_a_second: 192_000, align: 4, bits: 16, extra: 0 };
    let mut out = std::ptr::null_mut();
    // The default device; CALLBACK_EVENT.
    // PHONERADIO_SILENT: nothing is heard on this PC; how loud it would be is logged.
    let silent = std::env::var_os("PHONERADIO_SILENT").is_some();
    let opened = if silent { 1 } else { unsafe { waveOutOpen(&raw mut out, u32::MAX, &raw const format, event, 0, 0x50000) } };
    let mut blocks = vec![[0i16; FRAMES * 2]; BUFFERS];
    if opened != 0 {
        log(&format!("sound: no device to play on (error {opened}): it is pulled and let go"));
        let (mut peak, mut blocks_seen) = (0u16, 0);
        let mut due = Instant::now();
        while !STOP.load(Ordering::SeqCst) {
            side.fill(&mut blocks[0], true);
            peak = blocks[0].iter().fold(peak, |peak, sample| peak.max(sample.unsigned_abs()));
            blocks_seen += 1;
            if blocks_seen == 200 {
                log(&format!("sound: loudest in the last 2 s: {peak}"));
                (peak, blocks_seen) = (0, 0);
            }
            due += Duration::from_millis(10);
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
        unsafe { CloseHandle(event) };
        return;
    }
    log("sound: 48 kHz stereo, 6 buffers of 10 ms");
    let size = size_of::<Header>() as u32;
    // Neither the blocks nor the headers move from here on: Windows holds on to them.
    let mut headers: Vec<Header> = blocks.iter_mut().map(|block| Header { data: block.as_mut_ptr(), length: (FRAMES * 4) as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0 }).collect();
    let headers_at = headers.as_mut_ptr();
    for number in 0..BUFFERS {
        unsafe {
            let header = headers_at.add(number);
            waveOutPrepareHeader(out, header, size);
            (*header).flags |= DONE;
        }
    }
    let mut next = 0;
    while !STOP.load(Ordering::SeqCst) {
        // In the order they were handed over, which is the order they are done in.
        unsafe {
            let header = headers_at.add(next);
            if std::ptr::read_volatile(&raw const (*header).flags) & DONE != 0 {
                side.fill(std::slice::from_raw_parts_mut((*header).data, FRAMES * 2), true);
                (*header).flags &= !DONE;
                waveOutWrite(out, header, size);
                next = (next + 1) % BUFFERS;
                continue;
            }
            WaitForSingleObject(event, 100);
        }
    }
    unsafe {
        waveOutReset(out);
        for number in 0..BUFFERS {
            waveOutUnprepareHeader(out, headers_at.add(number), size);
        }
        waveOutClose(out);
        CloseHandle(event);
    }
}

// ---- The panel.

struct Panel {
    screen: Screen,
    browser: Browser,
    library: Arc<Library>,
    tube: Arc<Tube>,
    side: Arc<Desktop>,
    fonts: Fonts,
    prefs: Prefs,
    prefs_file: PathBuf,
    player: bool,
    /// Where the mouse is, on the 1920 x 1080 screen, while it is over the window.
    mouse: Option<[f32; 2]>,
    toast: Option<(String, Instant)>,
    asked_anew: Option<Instant>,
    /// What the picture was last made of.
    made_of: Option<(Vec<Sprite>, [u32; 4])>,
    /// What lies under everything that moves (the ground; then all up to the page), as it was put together last.
    beds: [Option<(Vec<Sprite>, [u32; 4], Vec<u8>)>; 2],
    /// How often it was put together, how long that took in all and at most: for the log.
    times: (u32, Duration, Duration, Instant),
    picture: Canvas,
    ground: Vec<u8>,
}

impl Panel {
    fn say(&mut self, text: String) {
        log(&format!("said: {text}"));
        self.toast = Some((text, Instant::now() + SAID_FOR));
    }

    fn on_screen(at: [f32; 2]) -> [f32; 2] {
        [at[0], at[1] + TOP]
    }

    fn hover(&mut self, at: [f32; 2]) {
        self.mouse = Some(Self::on_screen(at));
    }

    fn click(&mut self, at: [f32; 2]) {
        self.hover(at);
        let at = Self::on_screen(at);
        let Some((area, zone)) = self.screen.under(&self.browser, &self.library, ROWS, at) else {
            log(&format!("click at {:.0} {:.0} of the screen: nothing there", at[0], at[1]));
            return;
        };
        log(&format!("click: {zone:?}"));
        let said = match tube_view::press(&mut self.browser, &self.library, zone) {
            Pressed::Nothing => None,
            Pressed::Take => self.press(Key::Take),
            Pressed::Skip(forward) => {
                self.tube.skip(forward);
                None
            }
            Pressed::Louder(up) => (0..2).map(|_| self.side.step_volume(up)).last().map(|volume| format!("Volume {volume}")),
            Pressed::Pause => self.ask(Asked::Pause),
            Pressed::Chip(chip) => self.ask(Asked::Chip(chip)),
            Pressed::Seek => {
                self.tube.seek_to(spotify_radio::screen::along(area, at));
                None
            }
        };
        if let Some(said) = said {
            self.say(said);
        }
    }

    fn back(&mut self) {
        // On the row of kinds the game's panel closes; the window's stays.
        grid::back(&mut self.browser);
    }

    fn step(&mut self, way: Way) {
        grid::step(&mut self.browser, way, &self.library);
    }

    fn wheel(&mut self, notches: i32) {
        for _ in 0..notches.unsigned_abs().min(6) {
            self.step(if notches > 0 { Way::Down } else { Way::Up });
        }
    }

    fn key(&mut self, code: u32) {
        // Keys with a job of their own, also for someone who types.
        let own = matches!(code, 0x08 | 0x0D | 0x1B | 0x21..=0x28) || (matches!(code, 0xBB | 0xBD | 0xDC) && !search::other_script());
        if self.browser.typing()
            && !own
            && let Some(typed) = search::typed(code)
        {
            self.browser.search.key(typed, &self.library);
            return;
        }
        let said = match code {
            0x25 => return self.step(Way::Left),
            0x26 => return self.step(Way::Up),
            0x27 => return self.step(Way::Right),
            0x28 => return self.step(Way::Down),
            0x0D => self.press(Key::Take),
            0x08 if self.browser.typing() && !self.browser.search.text.is_empty() => {
                self.browser.search.key(Typed::Backspace, &self.library);
                None
            }
            0x08 | 0x1B => return self.back(),
            0x21 | 0x22 => {
                self.tube.skip(code == 0x22);
                Some(if code == 0x22 { "Next" } else { "Previous" }.to_string())
            }
            0xBB | 0xBD => Some(format!("Volume {}", self.side.step_volume(code == 0xBB))),
            0xDC => self.ask(Asked::Pause),
            _ => None,
        };
        if let Some(said) = said {
            self.say(said);
        }
    }

    fn press(&mut self, key: Key) -> Option<String> {
        let asked = grid::press(&mut self.browser, key, &self.library);
        self.ask(asked)
    }

    fn ask(&mut self, asked: Asked) -> Option<String> {
        match asked {
            Asked::Chip(modes::SHUFFLE) | Asked::Shuffle => Some(self.tube.flip_shuffle()),
            Asked::Chip(modes::DEVICES) => {
                self.prefs.switch_songs();
                modes::LYRICS.store(self.prefs.songs(), Ordering::Relaxed);
                let _ = self.prefs.save(&self.prefs_file);
                Some(if self.prefs.songs() { "Lyrics: on" } else { "Lyrics: off" }.to_string())
            }
            Asked::Chip(_) => Some(self.tube.step_repeat()),
            Asked::Device(_) => Some("It plays in this car".to_string()),
            Asked::Pause if self.tube.now().uri.is_empty() => Some("Pick something to play".to_string()),
            Asked::Pause => {
                let paused = self.tube.toggle_pause();
                let now = self.tube.now();
                Some(format!("{}  -  {} / {}", if paused { "Paused" } else { "Playing" }, clock(now.seconds), clock(now.length)))
            }
            Asked::Add => Some(self.tube.add_link(clipboard::text().as_deref())),
            Asked::Setting(row) => self.set(row),
            Asked::Play { uri, context, title } => {
                log(&format!("picked {title} ({uri}){}", context.as_ref().map(|context| format!(" in {context}")).unwrap_or_default()));
                let whole = context.clone().unwrap_or_else(|| uri.clone());
                let head = self.browser.detail.as_ref().map(|detail| detail.head.clone()).filter(|head| head.uri == whole).or_else(|| self.library.named(&whole)).filter(|_| context.is_some() || !uri.contains(":track:"));
                let known = if head.is_some() || context.is_some() {
                    let source = if browse::kind_of(&whole) == browse::Kind::Show { Source::Episodes(whole.clone()) } else { Source::Tracks(whole.clone()) };
                    let listing = self.library.get(&source);
                    if listing.done { listing.rows.clone() } else { Vec::new() }
                } else {
                    Vec::new()
                };
                self.tube.play(&uri, context.as_deref(), &title, known, head);
                Some(format!("Playing {title}"))
            }
            Asked::Choose(_) | Asked::Nothing => None,
        }
    }

    fn set(&mut self, row: usize) -> Option<String> {
        if row < ACCOUNT_ROWS {
            // Signed in already: most likely they want to see their music, not the window again.
            if row == 0 && self.tube.signed_in() && self.asked_anew.is_none_or(|at| at.elapsed() > Duration::from_secs(8)) {
                self.asked_anew = Some(Instant::now());
                self.library.forget();
                return Some("Fetching your music again. Press once more to sign in anew".to_string());
            }
            // Both of these would start PhoneRadio.exe.
            if !self.player {
                return Some("Not with --no-player".to_string());
            }
            if row == 0 {
                self.asked_anew = None;
                self.library.forget();
                return Some(self.tube.sign_in());
            }
            return Some(self.tube.switch_phone());
        }
        let said = self.prefs.step(*prefs::TUBE_ROWS.get(row - ACCOUNT_ROWS)?)?;
        limit::choose(self.prefs.player);
        words::set_thai(self.prefs.thai);
        if !self.prefs.save(&self.prefs_file) {
            log(&format!("settings: could not be written to {}", self.prefs_file.display()));
        }
        Some(said)
    }

    /// Paints what is to be seen now. True when the picture is another than before.
    fn frame(&mut self) -> bool {
        if self.tube.take_signed() {
            self.library.forget();
        }
        if let Some(news) = self.tube.take_news() {
            self.say(news);
        }
        let mut hints = Hints::keyboard("\\".into(), ["PgUp".into(), "PgDn".into()], ["-".into(), "=".into()]);
        hints.said = self.toast.as_ref().filter(|(_, until)| Instant::now() < *until).map(|(text, _)| text.clone()).unwrap_or_default();
        let view = self.tube.view();
        self.browser.devices = view.devices.len();
        let now = self.tube.now();
        let now = Now { shuffle: view.modes.map_or(now.shuffle, |modes| modes.shuffle), ..now };
        self.screen.player = view;
        self.screen.stay = Foot::Inside { pad: false, lasts: None };
        let mut lines = if self.browser.tab == SETTINGS { screen::lines_of(&ytmusic::rows(self.tube.signed_in(), &hints.take), &self.prefs, &prefs::TUBE_ROWS) } else { Vec::new() };
        let player_row = prefs::TUBE_ROWS.iter().position(|row| *row == prefs::PLAYER_ROW);
        if let Some(line) = player_row.and_then(|row| lines.get_mut(ACCOUNT_ROWS + row))
            && let Some((core, memory)) = limit::takes()
        {
            line.about = format!("Now: {:.1}% of one core, {memory} MB. {}", f64::from(core) / 10.0, line.about.trim_start_matches("For YouTube and Spotify Free. "));
        }
        let started = Instant::now();
        let mut sprites = self.screen.panel(&self.browser, &self.library, &now, &hints, &lines, Look::of(&self.prefs));
        let took = started.elapsed();
        if took > Duration::from_millis(60) {
            log(&format!("painting the page took {} ms", took.as_millis()));
        }
        if let Some(at) = self.mouse {
            let under = self.screen.under(&self.browser, &self.library, ROWS, at);
            sprites.extend(Screen::pointer(at, under.map(|(area, _)| area)));
        }
        let made_of = (sprites, std::array::from_fn(|layer| self.screen.layers[layer].version));
        if self.made_of.as_ref() == Some(&made_of) {
            return false;
        }
        // The mouse moves far more often than the page changes: only what lies over the page is then drawn anew.
        let started = Instant::now();
        let page = made_of.0.iter().position(|sprite| sprite.layer == screen::PAGE).map_or(0, |at| at + 1);
        let ends = [1.min(page), page];
        let same = |bed: &Option<(Vec<Sprite>, [u32; 4], Vec<u8>)>, end: usize| bed.as_ref().is_some_and(|(sprites, versions, _)| end > 0 && sprites[..] == made_of.0[..end] && *versions == made_of.1);
        let known = [1, 0].into_iter().find(|at| same(&self.beds[*at], ends[*at]));
        match known.and_then(|at| self.beds[at].as_ref()) {
            Some((_, _, pixels)) => self.picture.pixels.copy_from_slice(pixels),
            None => self.picture.pixels.copy_from_slice(&self.ground),
        }
        let first = known.map_or(0, |at| ends[at]);
        for (number, sprite) in made_of.0.iter().enumerate().skip(first) {
            for at in 0..2 {
                if number == ends[at] && number > first {
                    self.beds[at] = Some((made_of.0[..number].to_vec(), made_of.1, self.picture.pixels.clone()));
                }
            }
            let layer = &self.screen.layers[sprite.layer].canvas;
            if !layer.pixels.is_empty() {
                let [x, y, w, h] = sprite.area;
                self.picture.sprite(layer, [x, y - TOP, w, h], sprite.color, sprite.part);
            }
        }
        self.made_of = Some(made_of);
        let took = started.elapsed();
        self.times = (self.times.0 + 1, self.times.1 + took, self.times.2.max(took), self.times.3);
        if self.times.3.elapsed() > Duration::from_secs(10) {
            log(&format!("put together {} times, {:.1} ms each, {:.1} ms at most", self.times.0, self.times.1.as_secs_f64() * 1000.0 / f64::from(self.times.0), self.times.2.as_secs_f64() * 1000.0));
            self.times = (0, Duration::ZERO, Duration::ZERO, Instant::now());
        }
        true
    }

    /// Hands the picture to the window.
    fn show(&self, window: *mut c_void) {
        let mut picture = lock(&PICTURE);
        picture.clone_from(&self.picture.pixels);
        picture.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
        drop(picture);
        unsafe { InvalidateRect(window, std::ptr::null(), 0) };
    }

    fn state(&self) {
        let browser = &self.browser;
        let now = self.tube.now();
        let found = browser.search.found(&self.library).0.len();
        let (title, rows) = match &browser.detail {
            Some(detail) => (detail.head.title.clone(), self.library.get(&detail.source).rows.len()),
            None if browser.tab == SETTINGS => (String::new(), ROWS),
            None => (String::new(), browser.cards(&self.library).len()),
        };
        log(&format!(
            "state: tab {}, detail {title:?}, rows {rows}, search {:?}, found {found}, typing {}, in results {}, on kinds {}, playing {:?} by {:?}, paused {}, {:.1} s, signed in {}, thai {}",
            TABS[browser.tab],
            browser.search.text,
            browser.typing(),
            browser.search.in_results,
            browser.tabs,
            now.title,
            now.by,
            now.paused,
            now.seconds,
            self.tube.signed_in(),
            self.prefs.thai,
        ));
    }

    /// The zones as they stand, with their middles in the window's pixels.
    fn zones(&self) -> Vec<([f32; 2], Zone)> {
        tube_view::zones(&self.fonts, &self.browser, &self.library, ROWS, false).into_iter().map(|([x, y, w, h], zone)| ([PANEL_AT[0] + (x + w / 2.0) * SHOWN, PANEL_AT[1] + (y + h / 2.0) * SHOWN - TOP], zone)).collect()
    }
}

// ---- The script.

/// Lets the panel live for `time`, painting as the window would.
fn live(panel: &mut Panel, time: Duration) {
    let until = Instant::now() + time;
    loop {
        panel.frame();
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(FRAME));
    }
}

fn key_code(name: &str) -> Option<u32> {
    Some(match name.to_ascii_lowercase().as_str() {
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "enter" => 0x0D,
        "backspace" => 0x08,
        "esc" => 0x1B,
        "pgup" => 0x21,
        "pgdn" => 0x22,
        "-" => 0xBD,
        "=" => 0xBB,
        "space" => 0x20,
        one => {
            let mut letters = one.chars();
            let letter = letters.next().filter(|letter| letter.is_ascii_alphanumeric() && letters.next().is_none())?;
            u32::from(letter.to_ascii_uppercase())
        }
    })
}

fn run_script(panel: &mut Panel, script: &str, shots: &Path) {
    let _ = std::fs::create_dir_all(shots);
    // So that the first command finds a page.
    live(panel, Duration::from_millis(200));
    for line in script.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        log(&format!("script: {line}"));
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let numbers: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
        let at = (numbers.len() >= 2).then(|| [numbers[0], numbers[1]]);
        match (command, at) {
            ("wait", _) => live(panel, Duration::from_millis(numbers.first().copied().unwrap_or(0.0) as u64)),
            ("move", Some(at)) => panel.hover(at),
            ("click", Some(at)) => panel.click(at),
            ("rclick", Some(at)) => {
                panel.hover(at);
                panel.back();
            }
            ("wheel", _) => panel.wheel(numbers.first().copied().unwrap_or(0.0) as i32),
            ("key", _) => match key_code(rest.trim()) {
                Some(code) => panel.key(code),
                None => log(&format!("script: FAILED: no key called {rest}")),
            },
            ("type", _) => {
                for letter in rest.chars() {
                    if !panel.browser.typing() {
                        log("script: FAILED: nothing is being typed into");
                        break;
                    }
                    panel.browser.search.key(Typed::Letter(letter.to_lowercase().next().unwrap_or(letter)), &panel.library);
                    live(panel, Duration::from_millis(60));
                }
            }
            ("clickzone", _) => {
                let found = panel.zones().into_iter().find(|(_, zone)| format!("{zone:?}").starts_with(rest.trim()));
                match found {
                    Some((at, _)) => panel.click(at),
                    None => log(&format!("script: FAILED: no zone {rest}")),
                }
            }
            ("zones", _) => {
                for (at, zone) in panel.zones() {
                    log(&format!("zone {zone:?} at {:.0} {:.0}", at[0], at[1]));
                }
            }
            ("shot", _) => {
                panel.frame();
                let file = shots.join(format!("{}.png", rest.trim()));
                let saved = image::RgbaImage::from_raw(WIDE, TALL, panel.picture.pixels.clone()).map(|picture| picture.save(&file));
                match saved {
                    Some(Ok(())) => log(&format!("shot: {}", file.display())),
                    other => log(&format!("script: FAILED: {} not saved: {other:?}", file.display())),
                }
            }
            ("state", _) => panel.state(),
            _ => log(&format!("script: FAILED: not understood: {line}")),
        }
        live(panel, Duration::from_millis(50));
    }
}

fn run_window(panel: &mut Panel) {
    let window = open_window();
    if window.is_null() {
        return log("no window could be made");
    }
    let mut painted = Instant::now();
    let mut touched = true;
    loop {
        // With nothing playing nothing moves but what arrives by itself: looked for a few times a second.
        let idle = if panel.tube.now().paused { Duration::from_millis(80) } else { FRAME };
        let due = if touched { QUICK } else { idle };
        pump(due.saturating_sub(painted.elapsed()));
        let events = std::mem::take(&mut *lock(&EVENTS));
        for event in events {
            touched = true;
            match event {
                Event::Move(at) => panel.hover(at),
                Event::Left => panel.mouse = None,
                Event::Click(at) => panel.click(at),
                Event::Back(at) => {
                    panel.hover(at);
                    panel.back();
                }
                Event::Wheel(notches) => panel.wheel(notches),
                Event::Key(code) => panel.key(code),
                Event::Close => {
                    unsafe { DestroyWindow(window) };
                    return;
                }
            }
        }
        if painted.elapsed() >= if touched { QUICK } else { idle } {
            if panel.frame() {
                panel.show(window);
            }
            (painted, touched) = (Instant::now(), false);
        }
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (mut folder, mut script, mut shots, mut player) = (None, None, None, true);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--script") => script = args.next().map(PathBuf::from),
            Some("--shots") => shots = args.next().map(PathBuf::from),
            Some("--no-player") => player = false,
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let folder = folder.unwrap_or_else(|| std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)).unwrap_or_default().join("plugins").join("phone_radio"));
    // The player and the sound's side are given paths that stand by themselves.
    let folder = std::path::absolute(&folder).unwrap_or(folder);
    let _ = std::fs::create_dir_all(&folder);
    if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("window.log")) {
        let _ = LOG.set(Mutex::new(file));
    }
    // Without a console a panic would end the process with nothing said.
    std::panic::set_hook(Box::new(|panic| log(&format!("PANIC: {panic}"))));
    log(&format!("start: data in {}, {}", folder.display(), if player { "with the player" } else { "without the player" }));
    let script = script.map(|file| {
        std::fs::read_to_string(&file).unwrap_or_else(|error| {
            log(&format!("the script {} cannot be read: {error}", file.display()));
            std::process::exit(1)
        })
    });
    unsafe { SetProcessDpiAwarenessContext(-4) };

    let covers = Arc::new(Covers::new(folder.join("covers")));
    let Some(screen) = Screen::new(covers.clone()) else {
        return log("none of the fonts the panel draws with is on this PC");
    };
    let Some(fonts) = Fonts::load() else {
        return;
    };
    let prefs_file = folder.join("spotify-settings.txt");
    let mut prefs = Prefs::load(&prefs_file, Prefs::first(true, 3.0));
    prefs.source = prefs::WINDOW;
    ytmusic::CHOSEN.store(true, Ordering::Relaxed);
    words::set_thai(prefs.thai);
    limit::choose(prefs.player);

    let side = Arc::new(Desktop::new(folder.join(ytmusic::NOTE), 100, log));
    let tube = Arc::new(Tube::new(folder.clone(), side.clone(), log));
    let library = Arc::new(Library::of_tube(tube.clone(), log));
    side.want(true);

    // These give back what they changed on their way out, and are waited for; the others are not.
    let mut held = Vec::new();
    let running = side.clone();
    held.push(std::thread::spawn(move || running.run(&STOP)));
    let capturing = side.clone();
    held.push(std::thread::spawn(move || capturing.capture(&STOP)));
    if player {
        let playing = tube.clone();
        held.push(std::thread::spawn(move || playing.run(&STOP)));
    }
    let sounding = side.clone();
    held.push(std::thread::spawn(move || play(&sounding)));
    let listing = library.clone();
    std::thread::spawn(move || listing.run(&STOP));
    for _ in 0..4 {
        let covers = covers.clone();
        std::thread::spawn(move || covers.run(&STOP));
    }
    for source in [Source::Playlists, Source::Shows, Source::Albums, Source::Recent] {
        library.get(&source);
    }

    let mut browser = Browser::on(browse::HOME, ROWS);
    browser.look();
    let ground: Vec<u8> = GROUND.iter().copied().cycle().take((WIDE * TALL * 4) as usize).collect();
    let mut panel = Panel { screen, browser, library, tube, side, fonts, prefs, prefs_file, player, mouse: None, toast: None, asked_anew: None, made_of: None, beds: [None, None], times: (0, Duration::ZERO, Duration::ZERO, Instant::now()), picture: Canvas::new(WIDE, TALL), ground };

    match script {
        Some(script) => run_script(&mut panel, &script, &shots.unwrap_or_else(|| folder.join("shots"))),
        None => {
            run_window(&mut panel);
            panel.state();
        }
    }

    log("closing");
    STOP.store(true, Ordering::SeqCst);
    let since = Instant::now();
    while !held.iter().all(std::thread::JoinHandle::is_finished) && since.elapsed() < Duration::from_millis(1800) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = held.iter().filter(|thread| !thread.is_finished()).count();
    log(&format!("closed after {} ms{}", since.elapsed().as_millis(), if left > 0 { format!(", {left} threads still busy") } else { String::new() }));
    std::process::exit(0);
}
