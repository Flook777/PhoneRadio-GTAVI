//! PhoneRadio's own player: a program beside the game (`PhoneRadio\PhoneRadio.exe`) that holds the listener's
//! YouTube Music login, answers what is in their library, and plays one song at a time. The panel asks it over
//! this PC's own network, with the key that is in the player's folder. The same program gives the phone its page.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;

/// The player's first process of its browser while it runs; 0 otherwise.
static BROWSER: AtomicU32 = AtomicU32::new(0);
static STATE: Mutex<State> = Mutex::new(State::nothing());
static ASKS: Mutex<Vec<Ask>> = Mutex::new(Vec::new());
/// Only one thread at a time starts the player.
static STARTS: Mutex<Option<Instant>> = Mutex::new(None);

const TIMEOUT: Duration = Duration::from_secs(20);
const START_WAIT: Duration = Duration::from_secs(25);
/// Started, and no answer yet: not started again before this.
const AGAIN_AFTER: Duration = Duration::from_secs(20);

/// How the player stands, as it last said.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub at: Option<Instant>,
    pub signed_in: bool,
    /// Its page is up, so that what it says of the login counts.
    pub up: bool,
    /// The song as it was asked for, whether it plays, and where it is.
    pub id: String,
    pub plays: bool,
    pub over: bool,
    pub advert: bool,
    pub seconds: f64,
    pub length: f64,
    /// Where a phone opens the remote page; empty while that is switched off.
    pub phone: String,
}

impl State {
    const fn nothing() -> State {
        State { at: None, signed_in: false, up: false, id: String::new(), plays: false, over: false, advert: false, seconds: 0.0, length: 0.0, phone: String::new() }
    }
}

/// Something a phone asked for, which the panel carries out: it has the list of songs.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Play { song: String, list: String },
    Next,
    Previous,
    Toggle,
}

fn locked<T>(what: &'static Mutex<T>) -> MutexGuard<'static, T> {
    what.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn state() -> State {
    locked(&STATE).clone()
}

pub fn browser() -> u32 {
    BROWSER.load(Ordering::SeqCst)
}

pub fn take_asks() -> Vec<Ask> {
    std::mem::take(&mut locked(&ASKS))
}

fn trial() -> bool {
    std::env::var_os("PHONERADIO_TRIAL").is_some()
}

fn address() -> Option<String> {
    let file = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("PhoneRadio").join("remote-key.txt");
    let key = std::fs::read_to_string(file).ok()?;
    let key = key.trim();
    (key.len() >= 8 && key.bytes().all(|byte| byte.is_ascii_alphanumeric())).then(|| format!("http://127.0.0.1:{}/{key}", if trial() { 8799 } else { 8787 }))
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).timeout_connect(Some(Duration::from_secs(2))).max_idle_connections(0).build().into())
}

/// Asks the player for `what`. Gives its whole answer.
fn get(what: &str, with: &[(&str, &str)]) -> Result<Value, String> {
    let address = address().ok_or("the player has no key yet")?;
    let mut request = agent().get(format!("{address}/{what}"));
    for (name, value) in with {
        request = request.query(name, value);
    }
    let mut answer = request.call().map_err(|error| format!("{what}: {error}"))?;
    let text = answer.body_mut().with_config().limit(24 * 1024 * 1024).read_to_string().map_err(|error| format!("{what}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("{what}: {error}"))
}

/// The same for what is done or fails: the answer's own part.
fn done(what: &str, with: &[(&str, &str)]) -> Result<Value, String> {
    let mut answer = get(what, with)?;
    if answer["ok"] == true { Ok(answer["r"].take()) } else { Err(answer["e"].as_str().unwrap_or("no answer").to_string()) }
}

/// What YouTube Music answers the signed-in listener.
pub fn raw(what: &str, body: &Value) -> Result<Value, String> {
    done("raw", &[("what", what), ("body", &body.to_string())])
}

pub fn load(id: &str, from: f64) -> Result<(), String> {
    done("load", &[("v", id), ("t", &format!("{from:.0}"))]).map(drop)
}

/// "play", "pause", or "seek<seconds>".
pub fn tell(command: &str) -> Result<(), String> {
    done("cmd", &[("c", command), ("from", "game")]).map(drop)
}

pub fn sign_in() -> Result<(), String> {
    done("login", &[]).map(drop)
}

/// Sets a switch of the player's own: the phone's page on or off.
pub fn set(name: &str, value: &str) -> Result<(), String> {
    done("set", &[("k", name), ("v", value)]).map(drop)
}

/// Looks how the player stands. `gain`: how loud it is to give its sound, 0 to 1.
pub fn look(gain: Option<f32>) -> Result<State, String> {
    let gain = gain.map(|gain| format!("{gain:.2}"));
    let with: Vec<(&str, &str)> = gain.iter().map(|gain| ("gain", gain.as_str())).collect();
    let said = get("engine", &with).inspect_err(|_| BROWSER.store(0, Ordering::SeqCst))?;
    BROWSER.store(said["pid"].as_u64().unwrap_or(0) as u32, Ordering::SeqCst);
    locked(&ASKS).extend(said["asks"].as_array().into_iter().flatten().filter_map(asked));
    let state = read(&said);
    *locked(&STATE) = state.clone();
    Ok(state)
}

fn read(said: &Value) -> State {
    let play = &said["play"];
    let number = |value: &Value| value.as_f64().unwrap_or(0.0);
    let plays = play["on"] == true;
    // What it says is as old as `age`.
    let late = if plays { number(&said["age"]).clamp(0.0, 3000.0) / 1000.0 } else { 0.0 };
    State {
        at: Some(Instant::now()),
        signed_in: play["in"] == true,
        up: play["in"].is_boolean(),
        id: play["id"].as_str().unwrap_or_default().to_string(),
        plays,
        over: play["end"] == true,
        advert: play["ad"] == true,
        seconds: number(&play["ms"]) / 1000.0 + late,
        length: number(&play["d"]),
        phone: said["phone"].as_str().unwrap_or_default().to_string(),
    }
}

fn asked(said: &Value) -> Option<Ask> {
    let text = |name: &str| said[name].as_str().unwrap_or_default().to_string();
    match said["c"].as_str() {
        Some("next") => Some(Ask::Next),
        Some("prev") => Some(Ask::Previous),
        Some(_) => Some(Ask::Toggle),
        None => Some(Ask::Play { song: text("v"), list: text("l") }).filter(|ask| *ask != Ask::Play { song: String::new(), list: String::new() }),
    }
}

/// The player's program, beside the plugin whose own folder is `folder`.
pub fn program(folder: &Path) -> PathBuf {
    std::env::var_os("PHONERADIO_EXE").map_or_else(|| folder.parent().unwrap_or(folder).join("PhoneRadio").join("PhoneRadio.exe"), PathBuf::from)
}

/// Starts the player if it does not answer. It closes by itself with the game.
pub fn start(folder: &Path) -> Result<(), String> {
    if look(None).is_ok() {
        return Ok(());
    }
    let mut started = locked(&STARTS);
    if started.is_some_and(|at| at.elapsed() < AGAIN_AFTER) {
        return Ok(());
    }
    let program = program(folder);
    if !program.is_file() {
        return Err(format!("{} is not there", program.display()));
    }
    *started = Some(Instant::now());
    if trial() {
        return std::process::Command::new(&program).env("PHONERADIO_ENGINE", "1").spawn().map(drop).map_err(|error| error.to_string());
    }
    // The player reads here which program it goes with.
    if let Some(plugins) = folder.parent() {
        let _ = std::fs::write(plugins.join("phone_station.log"), format!("pid {}\n", std::process::id()));
    }
    // By Windows' shell: a game that runs as administrator does not give that to a browser.
    crate::desktop::through_the_shell(&program.display().to_string(), "", 1)
}

/// The same, and waits until its browser is there. Gives that browser's first process.
pub fn ready(folder: &Path, stop: &std::sync::atomic::AtomicBool) -> Result<u32, String> {
    let since = Instant::now();
    loop {
        start(folder)?;
        if look(None).is_ok() && browser() != 0 {
            return Ok(browser());
        }
        if since.elapsed() > START_WAIT || stop.load(Ordering::SeqCst) {
            return Err("PhoneRadio's player did not come up".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_the_player_says_is_read() {
        let said = json!({ "play": { "ms": 12500, "on": true, "d": 189, "in": true, "id": "abc", "end": false, "ad": false }, "age": 300, "pid": 7, "phone": "", "asks": [{ "v": "x", "l": "y" }, { "c": "next" }, { "c": "toggle" }, { "v": "", "l": "" }] });
        let state = read(&said);
        assert_eq!((state.signed_in, state.plays, state.id.as_str(), state.length), (true, true, "abc", 189.0));
        assert!((state.seconds - 12.8).abs() < 0.001);
        let asks: Vec<Ask> = said["asks"].as_array().unwrap().iter().filter_map(asked).collect();
        assert_eq!(asks, [Ask::Play { song: "x".into(), list: "y".into() }, Ask::Next, Ask::Toggle]);
        assert_eq!(read(&json!({})).id, "");
    }
}
