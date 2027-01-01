//! The mouse in the panel. The game keeps Windows' pointer to itself while it is played, so a pointer of ours is
//! moved by what the mouse does, and drawn with the panel. Windows is asked for the mouse's movements only while
//! the listener is in the panel and the game is in front; they are kept from the game for that long, so that a
//! press on a song is no shot and a movement does not turn the camera.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const LOW_LEVEL: i32 = 14;
const MOVED: usize = 0x200;
const LEFT_DOWN: usize = 0x201;
const LEFT_UP: usize = 0x202;
const RIGHT_DOWN: usize = 0x204;
const RIGHT_UP: usize = 0x205;
const WHEEL: usize = 0x20A;
const QUIT: u32 = 0x12;
/// The pointer is drawn for so long after the mouse was last used.
const SHOWN_FOR: Duration = Duration::from_secs(4);

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Event {
    at: Point,
    data: u32,
    flags: u32,
    time: u32,
    extra: usize,
}

#[repr(C)]
#[derive(Default)]
struct Message {
    window: usize,
    kind: u32,
    w: usize,
    l: isize,
    time: u32,
    at: Point,
    rest: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowsHookExW(kind: i32, hook: unsafe extern "system" fn(i32, usize, isize) -> isize, module: *mut c_void, thread: u32) -> *mut c_void;
    fn UnhookWindowsHookEx(hook: *mut c_void) -> i32;
    fn CallNextHookEx(hook: *mut c_void, code: i32, w: usize, l: isize) -> isize;
    fn GetMessageW(message: *mut Message, window: *mut c_void, first: u32, last: u32) -> i32;
    fn PostThreadMessageW(thread: u32, message: u32, w: usize, l: isize) -> i32;
    fn GetCursorPos(at: *mut Point) -> i32;
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
    fn GetClientRect(window: *mut c_void, area: *mut [i32; 4]) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
}

/// What the mouse did since it was last asked.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Did {
    pub click: bool,
    pub back: bool,
    /// Notches of the wheel, down counted up.
    pub wheel: i32,
}

struct State {
    /// On a screen of 1920 x 1080.
    at: [f32; 2],
    did: Did,
    used: Option<Instant>,
    /// The left button is down.
    held: bool,
}

static STATE: Mutex<State> = Mutex::new(State { at: [738.0, 600.0], did: Did { click: false, back: false, wheel: 0 }, used: None, held: false });
static WANTED: AtomicBool = AtomicBool::new(false);
/// When the panel last said that it wants the mouse, in milliseconds since this was first asked. A game that
/// stands still (its pause menu, loading) says nothing, and has its mouse back at once.
static SAID_AT: AtomicU32 = AtomicU32::new(0);
const SAID_WITHIN: u32 = 300;
static THREAD: AtomicU32 = AtomicU32::new(0);
/// How tall the game's picture is on the screen.
static TALL: AtomicI32 = AtomicI32::new(1080);

fn clock() -> u32 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The game's own window is the one in front.
pub fn in_front() -> bool {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &raw mut process) };
    process == std::process::id()
}

/// Takes the pointer by `by` on a screen of 1920 x 1080.
fn moved(at: [f32; 2], by: [f32; 2]) -> [f32; 2] {
    [(at[0] + by[0]).clamp(0.0, 1919.0), (at[1] + by[1]).clamp(0.0, 1079.0)]
}

unsafe extern "system" fn hook(code: i32, kind: usize, event: isize) -> isize {
    if code < 0 || !WANTED.load(Ordering::Relaxed) || clock().wrapping_sub(SAID_AT.load(Ordering::Relaxed)) > SAID_WITHIN || !in_front() {
        return unsafe { CallNextHookEx(std::ptr::null_mut(), code, kind, event) };
    }
    let event = unsafe { &*(event as *const Event) };
    let mut state = state();
    match kind {
        MOVED => {
            let mut now = Point::default();
            unsafe { GetCursorPos(&raw mut now) };
            let scale = 1080.0 / TALL.load(Ordering::Relaxed).max(1) as f32;
            let by = [(event.at.x - now.x) as f32 * scale, (event.at.y - now.y) as f32 * scale];
            state.at = moved(state.at, by);
            if by != [0.0, 0.0] {
                state.used = Some(Instant::now());
            }
        }
        LEFT_DOWN => (state.did.click, state.used, state.held) = (true, Some(Instant::now()), true),
        RIGHT_DOWN => (state.did.back, state.used) = (true, Some(Instant::now())),
        WHEEL => {
            state.did.wheel -= i32::from((event.data >> 16) as i16).signum();
            state.used = Some(Instant::now());
        }
        LEFT_UP => state.held = false,
        RIGHT_UP => {}
        _ => {
            drop(state);
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, kind, std::ptr::from_ref(event) as isize) };
        }
    }
    1
}

/// Whether the mouse is the panel's now. Asked every frame; something happens only when it changes.
pub fn want(on: bool) {
    SAID_AT.store(clock(), Ordering::Relaxed);
    if WANTED.swap(on, Ordering::SeqCst) == on {
        return;
    }
    if !on {
        let thread = THREAD.swap(0, Ordering::SeqCst);
        if thread != 0 {
            unsafe { PostThreadMessageW(thread, QUIT, 0, 0) };
        }
        return;
    }
    let mut area = [0i32; 4];
    if unsafe { GetClientRect(GetForegroundWindow(), &raw mut area) } != 0 && area[3] > 200 {
        TALL.store(area[3], Ordering::Relaxed);
    }
    {
        let mut state = state();
        (state.did, state.used, state.held) = (Did::default(), None, false);
    }
    let _ = std::thread::Builder::new().name("phoneradio mouse".into()).spawn(|| unsafe {
        let hooked = SetWindowsHookExW(LOW_LEVEL, hook, GetModuleHandleW(std::ptr::null()), 0);
        if hooked.is_null() {
            return crate::vicehook::log("PhoneRadio: Windows does not hand the mouse over: the panel is for keys and pad only");
        }
        THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mut message = Message::default();
        // `want` may have changed its mind before the thread's number was known.
        while WANTED.load(Ordering::SeqCst) && GetMessageW(&raw mut message, std::ptr::null_mut(), 0, 0) > 0 {}
        UnhookWindowsHookEx(hooked);
    });
}

/// What the mouse did since the last time, once.
pub fn take() -> Did {
    std::mem::take(&mut state().did)
}

/// Where the pointer is while the left button is held down.
pub fn held() -> Option<[f32; 2]> {
    let state = state();
    state.held.then_some(state.at)
}

/// Where the pointer is, while it is used.
pub fn at() -> Option<[f32; 2]> {
    let state = state();
    state.used.filter(|used| used.elapsed() < SHOWN_FOR).map(|_| state.at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows hands the mouse over and gets it back; with another window in front nothing of it is taken.
    #[test]
    fn the_mouse_is_had_and_given_back() {
        want(true);
        std::thread::sleep(Duration::from_millis(250));
        assert_ne!(THREAD.load(Ordering::SeqCst), 0);
        want(false);
        assert_eq!((THREAD.load(Ordering::SeqCst), take()), (0, Did::default()));
    }

    #[test]
    fn the_pointer_stays_on_the_screen() {
        assert_eq!(moved([10.0, 10.0], [5.0, -20.0]), [15.0, 0.0]);
        assert_eq!(moved([1900.0, 1070.0], [500.0, 500.0]), [1919.0, 1079.0]);
    }
}
