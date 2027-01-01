//! What the Spotify station looks like: a panel under the radio menu, in the room the menu leaves empty,
//! with what is playing on its left and the library on its right (Home as Spotify's own is laid out: tiles
//! of what was played lately, then shelves; covers in a grid; the songs of a playlist). It is painted here
//! into a picture and laid out as sprites; the game draws those itself.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::RgbaImage;

use crate::browse::{Browser, COLUMNS, Detail, GRID_ROWS, HOME, Kind, LIST_ROWS, MORE_FROM, SETTINGS, Shelf, TABS, TILE_COLUMNS, home, kind_of, shelf_of};
use crate::check::At;
use crate::covers::Covers;
use crate::cues;
use crate::library::{Library, Listing};
use crate::paint::{Canvas, Color, Face, Fonts, WHITE, clock};
#[cfg(test)]
use crate::browse::TILE_ROWS;
use crate::prefs::{ACCENTS, Prefs};
use crate::setup;
use crate::soloist::{App, Now};
use crate::webapi::Entry;

#[path = "search_view.rs"]
mod search_view;
#[path = "check_view.rs"]
mod check_view;
#[path = "stay_view.rs"]
mod stay_view;
#[path = "tube_view.rs"]
pub mod tube_view;
#[path = "choose_view.rs"]
pub mod choose_view;
#[path = "screen_rest.rs"]
mod rest;
#[path = "controls_view.rs"]
mod controls_view;
#[path = "widget_view.rs"]
mod widget_view;
pub use widget_view::ELSEWHERE as WIDGET_ELSEWHERE;

/// The screen as it is laid out here; the game stretches it over its own.
pub const WIDTH: f32 = 1920.0;
pub const HEIGHT: f32 = 1080.0;

const GREEN: Color = [30, 215, 96, 255];
pub(crate) const GREY: Color = [212, 203, 224, 255];
pub(crate) const BLACK: Color = [0, 0, 0, 255];
pub(crate) const CHIP: Color = [255, 255, 255, 28];
const EDGE: Color = [56, 56, 56, 255];
pub(crate) const NO_COVER: Color = [52, 38, 66, 255];
/// The panel itself, over the menu's blurred world; how solid it is the listener sets.
const GROUND: [u8; 3] = [26, 11, 52];
/// Something that still wants doing.
const AMBER: Color = [255, 176, 32, 255];
/// What lies under the cover or row the listener is on.
const FOCUS: Color = [255, 255, 255, 40];

/// The panel on the screen, under the radio menu's tiles and its line of text.
/// It ends left of the game's own window about the car, which lies over whatever is at the right of `CAR_WINDOW`.
const PANEL_AT: [f32; 2] = [36.0, 296.0];
/// Where the listener dragged it to, as the bits of two numbers; 0: it stands where it belongs.
static MOVED_TO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

thread_local! {
    /// How many pixels of the game's picture one of our 1920 x 1080 takes.
    static SHARP: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

pub fn sharp() -> f32 {
    SHARP.get()
}

/// The nearest place that begins on a whole pixel of the game's picture: between two everything blurs.
fn whole_pixel(value: f32) -> f32 {
    let sharp = sharp();
    (value * sharp).round() / sharp
}

/// Where the panel is.
pub fn place() -> [f32; 2] {
    match MOVED_TO.load(std::sync::atomic::Ordering::Relaxed) {
        0 => PANEL_AT,
        bits => [f32::from_bits((bits >> 32) as u32), f32::from_bits(bits as u32)],
    }
}

/// The place nearest to `at` where all of the panel is on the screen, on whole pixels: between them it would blur.
fn within([x, y]: [f32; 2]) -> [f32; 2] {
    let [wide, tall] = PANEL.map(|side| (side as f32 * SHOWN).ceil());
    // Never both 0, which stands for the place it has of itself.
    [whole_pixel(x).clamp(1.0, WIDTH - wide), whole_pixel(y).clamp(1.0, HEIGHT - tall)]
}

/// The panel is dragged to `at`, as far as it stays on the screen.
pub fn put(at: [f32; 2]) {
    if at.iter().all(|value| value.is_finite()) {
        let [x, y] = within(at);
        MOVED_TO.store(u64::from(x.to_bits()) << 32 | u64::from(y.to_bits()), std::sync::atomic::Ordering::Relaxed);
    }
}

/// The next lower of a few heights, and from the lowest the highest again: for who moves it with a key.
pub fn lower() {
    let [x, y] = place();
    let next = [24.0, 160.0, PANEL_AT[1], 431.0].into_iter().find(|height| *height > y + 1.0).unwrap_or(24.0);
    put([x, next]);
}

/// Whether the point is on the panel.
pub fn holds([x, y]: [f32; 2]) -> bool {
    let ([left, top], [wide, tall]) = (place(), PANEL.map(|side| side as f32 * SHOWN));
    (left..left + wide).contains(&x) && (top..top + tall).contains(&y)
}
/// The page is laid out in a measure larger than the screen's: this many pixels for each of it.
const SHOWN: f32 = 0.9;
#[cfg(test)]
const CAR_WINDOW: f32 = 1456.0;
pub(crate) const PANEL: [u32; 2] = [1560, 720];
/// What is playing, on the left: the block the listener can be on, and the cover in it.
/// It begins under the row of chips (`modes`); under it is the strip of what comes next (`queue`).
/// Along the foot of the panel, as in our first version.
pub(crate) const NOW: [i32; 4] = [16, 614, 400, 96];
const NOW_COVER: u32 = 76;
/// Our first version's buttons: a dark violet plate with corners just rounded, pink with dark words when it is on.
pub(crate) const PLATE: Color = [66, 36, 118, 190];
pub(crate) const INK: Color = [26, 11, 52, 255];
pub(crate) const PLATE_ROUND: f32 = 9.0;
/// What is playing.
pub(crate) const PEACH: Color = [255, 138, 61, 255];
/// What is switched on.
pub(crate) const TEAL: Color = [25, 227, 210, 255];
/// The line of how far the song is, under the cover and its two lines of text.
/// Where it begins, and how long it is; its clocks stand at its ends.
const PROGRESS: [f32; 3] = [580.0, 690.0, 420.0];
const NOW_PAD: i32 = 10;
/// The library, on the right.
pub(crate) const LEFT: i32 = 262;
pub(crate) const RIGHT: i32 = 1534;
/// The kinds, one under the other at the left.
const SIDE: [i32; 4] = [12, 88, 212, 46];
const SIDE_STEP: i32 = 50;
const SIDE_END: i32 = 238;
const TAB_TOP: i32 = 24;
const TAB_HEIGHT: i32 = 40;
const GRID_TOP: i32 = 24;
const CARD: [i32; 2] = [220, 220];
const CARD_GAP: [i32; 2] = [43, 30];
const CARD_PAD: i32 = 8;
const COVER: u32 = 204;
const HEAD_COVER: u32 = 112;
const BUTTON: [i32; 2] = [150, 46];
const BUTTON_TOP: i32 = 34;
const LIST_TOP: i32 = 152;
const ROW: i32 = 68;
const THUMB: u32 = 48;
pub(crate) const HINTS_TOP: i32 = 604;
/// Home. A tile of what was played lately: its cover at its left, as tall as it is.
const TILE: [i32; 2] = [280, 64];
const TILE_GAP: [i32; 2] = [12, 10];
const TILE_GROUND: Color = [255, 255, 255, 24];
/// The room under the tiles; a shelf's title, a cover of it with its two lines, the room under a shelf.
const TILES_UNDER: i32 = 22;
const SHELF_HEAD: i32 = 44;
const SHELF_CARD: [i32; 2] = [220, 220];
const SHELF_COVER: u32 = 204;
/// The cover of a card with its words under it.
const WORDED: u32 = 168;
const SHELF_PAD: i32 = 8;
/// The card of an episode to go on with: as wide as half the page, its cover at its left.
const WIDE_CARD: [i32; 2] = [572, 156];
const WIDE_COVER: u32 = 124;
const WIDE_PAD: i32 = 16;
const WIDE_DISC: i32 = 44;
const SHELF_UNDER: i32 = 12;
/// Home ends here; what goes on below thins out over the last of it.
const VIEW_BOTTOM: i32 = HINTS_TOP - 6;
const FADE: i32 = 56;
/// Letters of what was just done that the foot of the panel has room for.
const SAID_LETTERS: usize = 96;
/// Home while the Spotify app on this PC is the sound and no library is connected: what plays, large.
/// Its cover, where the words beside it begin, the bar of how far it is, and the line under it all.
const PLAYING_TOP: i32 = GRID_TOP + 60;
const PLAYING_COVER: u32 = 360;
const PLAYING_TEXT: i32 = LEFT + PLAYING_COVER as i32 + 40;
const PLAYING_BAR: i32 = PLAYING_TOP + PLAYING_COVER as i32 - 40;
const PLAYING_FOOT: i32 = PLAYING_TOP + PLAYING_COVER as i32 + 76;
/// The rows of the settings, under the tabs.
const SETTING: i32 = 53;
const SWATCH: i32 = 26;

/// The picture of small pieces the panel is put together with: a plain block, a rounded block and a
/// rounded outline to be stretched by their middles, and the digits of the clock.
const PARTS: [u32; 2] = [270, 270];
/// In its lower half: the ground of the panel, made of the cover that plays and stretched over the whole panel.
const BACK_AT: [f32; 4] = [0.0, 130.0, 256.0, 124.0];
const BLOCK: [f32; 4] = [4.0, 4.0, 24.0, 24.0];
const SLICE: f32 = 48.0;
const CORNER: f32 = 16.0;
const ROUND_AT: [f32; 2] = [48.0, 0.0];
const RING_AT: [f32; 2] = [112.0, 0.0];
const DIGITS_AT: [f32; 2] = [0.0, 64.0];
#[cfg(test)]
const DIGIT: [f32; 2] = [11.0, 26.0];
/// One digit on the screen, and in the picture: the same, so that it stays sharp.
const DIGIT_SHOWN: [f32; 2] = [10.0, 24.0];
const DIGIT_LETTERS: &str = "0123456789:";
/// Pink going into orange: the line of how far the song is.
const DUSK_AT: [f32; 4] = [130.0, 64.0, 110.0, 8.0];
/// The round play button that shows on what the listener is on, tinted with their colour.
const DISC_AT: [f32; 2] = [176.0, 8.0];
const DISC: f32 = 48.0;

/// Covers arrive one by one: the panel is painted again for them this often at most.
const COVERS_EVERY: Duration = Duration::from_millis(250);

pub const PAGE: usize = 0;
pub const PIECES: usize = 1;
/// The small bar that stands under the radio menu until the listener goes in.
pub const BAR: usize = 2;
/// The sign of what plays over the game's map: let go and had back by itself, not with the panel.
pub const WIDGET: usize = 3;
/// How many of the layers are the panel's.
pub const PANELS: usize = 3;

/// A picture the game is to hold. `version` goes up when it was painted anew.
pub struct Layer {
    pub name: &'static str,
    pub canvas: Canvas,
    pub version: u32,
}

/// A part of a layer, drawn somewhere on the screen with a tint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    pub layer: usize,
    /// Left, top, width, height on the 1920 x 1080 screen.
    pub area: [f32; 4],
    pub color: Color,
    /// Left, top, right, bottom of the part, 0 to 1.
    pub part: [f32; 4],
}

/// The names of the buttons or keys that have a place of their own, for the line that says what they do.
#[derive(Debug, Clone, PartialEq)]
pub struct Hints {
    /// What takes: A, or Enter.
    pub take: String,
    /// A keyboard's own keys for pausing, for the previous and next, and for the volume.
    pub pause: String,
    pub track: [String; 2],
    pub volume: [String; 2],
    /// What was just done, said in their place for a moment. Empty: the buttons.
    pub said: String,
}

/// How the listener wants the panel: how solid its ground is, and the colour of what is chosen or on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub ground: u8,
    pub accent: Color,
}

impl Look {
    pub fn of(prefs: &Prefs) -> Look {
        Look { ground: prefs.ground(), accent: prefs.colour() }
    }
}

/// A row of the settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub title: String,
    pub about: String,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Where a part of the account stands, and whether that is as it should be.
    State(String, bool),
    /// What a setting is set to.
    Set(String),
    /// The colour chosen, of those there are.
    Colour(usize),
}

/// The rows of the settings: the account's two, then what can be set.
pub fn lines(account: &[setup::Row], prefs: &Prefs) -> Vec<Line> {
    let mut lines: Vec<Line> = account.iter().map(|row| Line { title: row.title.to_string(), about: row.about.clone(), value: Value::State(row.state.clone(), row.good) }).collect();
    lines.extend(prefs.rows().into_iter().map(|row| Line { title: row.title.to_string(), about: row.about.to_string(), value: if row.colours { Value::Colour(prefs.accent) } else { Value::Set(row.value.to_string()) } }));
    lines
}

/// The same with only the settings `rows`, in that order: a press on a row changes the one that is shown in it.
pub fn lines_of(account: &[setup::Row], prefs: &Prefs, rows: &[usize]) -> Vec<Line> {
    let mut all: Vec<Option<Line>> = lines(account, prefs).into_iter().map(Some).collect();
    let count = account.len();
    (0..count).chain(rows.iter().map(|row| row + count)).filter_map(|row| all.get_mut(row).and_then(Option::take)).collect()
}

impl Hints {
    pub fn pad() -> Hints {
        Hints { take: crate::sony::name("A").into(), pause: crate::sony::name("X").into(), track: Default::default(), volume: Default::default(), said: String::new() }
    }

    pub fn keyboard(pause: String, track: [String; 2], volume: [String; 2]) -> Hints {
        Hints { take: "Enter".into(), pause, track, volume, said: String::new() }
    }
}

pub struct Screen {
    fonts: Fonts,
    covers: Arc<Covers>,
    pub layers: [Layer; 4],
    /// The cover the ground is made of; empty for the plain one.
    tinted: Option<String>,
    /// What the panel was last painted for.
    painted_for: String,
    /// And the bar.
    /// The title in the bar: since when it is there, when it was last shown, and how wide it is when it is too long
    /// for its place.
    bar_song: String,
    bar_since: Instant,
    bar_at: Option<Instant>,
    bar_title: f32,
    bar_for: String,
    widget: widget_view::Widget,
    covers_seen: u32,
    covers_at: Instant,
    /// The player's side as last read from Spotify: shuffle and repeat, what comes next, the devices.
    /// Whoever shows the panel sets it before `panel`.
    pub player: Arc<crate::remote::View>,
    /// Whether the panel is looked at with the menu held open, or walked. Whoever shows the panel sets it before `panel`.
    pub stay: crate::stay::Foot,
    /// The lines of "Is it working?". Whoever shows the panel sets them before `panel` while the settings are in view.
    pub checks: Vec<crate::check::Line>,
    /// Paints the page on a thread of its own. None: it is painted where it is asked for.
    painter: Option<crate::brush::Painter>,
    /// The page that is being painted is no longer wanted.
    stale: bool,
    /// What the page in view was last shown with: kept up while the next one is being painted.
    shown: Vec<Sprite>,
}

impl Screen {
    /// The page is painted on a thread of its own from here on, which `work` starts.
    pub fn paint_apart(&mut self, work: impl FnOnce(Box<dyn FnOnce() + Send>)) {
        self.painter = Some(crate::brush::Painter::new(work));
    }

    /// Another station's panel is next: nothing of this one's is shown for it.
    pub fn anew(&mut self) {
        self.painted_for.clear();
        self.shown.clear();
        self.stale = self.painting();
    }

    /// The game's picture is this large: the page, the pieces and the radio menu's page are painted in its pixels.
    /// Gives whether anything changed.
    pub fn fit(&mut self, [wide, tall]: [i32; 2]) -> bool {
        let to = (wide as f32 / WIDTH).min(tall as f32 / HEIGHT).clamp(0.5, 2.0);
        if (to - sharp()).abs() < 0.0005 || self.painting() {
            return false;
        }
        SHARP.set(to);
        for (layer, [wide, tall], zoom) in [(PAGE, PANEL, SHOWN * to), (PIECES, PARTS, to), (BAR, controls_view::BAR_SHEET, to)] {
            let layer = &mut self.layers[layer];
            layer.canvas = Canvas::zoomed(wide, tall, zoom);
            layer.version += 1;
        }
        paint_pieces(&mut self.layers[PIECES].canvas, &self.fonts);
        self.layers[PAGE].canvas.rest();
        self.layers[BAR].canvas.rest();
        self.tinted = None;
        self.painted_for.clear();
        self.bar_for.clear();
        self.shown.clear();
        true
    }

    fn painting(&self) -> bool {
        self.painter.as_ref().is_some_and(crate::brush::Painter::busy)
    }

    /// Before the page is painted: with a painter it is only noted what is to be.
    fn begin(&self) {
        if self.painter.is_some() {
            crate::brush::note(&self.layers[PAGE].canvas);
        }
    }

    /// And after.
    fn finish(&mut self) {
        let layer = &mut self.layers[PAGE];
        if let (Some(painter), Some(strokes)) = (&mut self.painter, crate::brush::noted()) {
            let blank = Canvas { width: layer.canvas.width, height: layer.canvas.height, pixels: Vec::new(), zoom: layer.canvas.zoom };
            let Err(canvas) = painter.begin(std::mem::replace(&mut layer.canvas, blank), strokes) else {
                return;
            };
            layer.canvas = canvas;
            self.painter = None;
        }
        self.layers[PAGE].version += 1;
    }

    /// Takes in the page the painter is done with.
    fn collect(&mut self) {
        match self.painter.as_mut().map(crate::brush::Painter::done) {
            Some(Ok(Some(canvas))) => {
                if std::mem::take(&mut self.stale) {
                    self.painted_for.clear();
                    return;
                }
                self.layers[PAGE].canvas = canvas;
                self.layers[PAGE].version += 1;
            }
            Some(Err(())) => {
                (self.painter, self.stale) = (None, false);
                self.painted_for.clear();
            }
            _ => {}
        }
    }

    /// None when the PC has no font we know.
    pub fn new(covers: Arc<Covers>) -> Option<Screen> {
        let fonts = Fonts::load()?;
        let layer = |name, width, height| Layer { name, canvas: Canvas::new(width, height), version: 0 };
        let mut pieces = layer("spotify_radio_pieces", PARTS[0], PARTS[1]);
        paint_pieces(&mut pieces.canvas, &fonts);
        pieces.version = 1;
        // These two are painted on when they are first shown.
        let unused = |name, [width, height]: [u32; 2]| Layer { name, canvas: Canvas { width, height, pixels: Vec::new(), zoom: 1.0 }, version: 0 };
        Some(Screen { fonts, covers, layers: [Layer { name: "spotify_radio_panel", canvas: Canvas::zoomed(PANEL[0], PANEL[1], SHOWN), version: 0 }, pieces, unused("spotify_radio_bar", controls_view::BAR_SHEET), unused("spotify_radio_widget", widget_view::WIDGET_SIZE)], tinted: None, painted_for: String::new(), bar_for: String::new(), bar_song: String::new(), bar_since: Instant::now(), bar_at: None, bar_title: 0.0, widget: Default::default(), covers_seen: 0, covers_at: Instant::now(), player: Arc::default(), stay: Default::default(), checks: Vec::new(), painter: None, stale: false, shown: Vec::new() })
    }

    /// The panel's ground takes the colours of the cover `of`, soft and dark. Painted once for a cover.
    fn tint(&mut self, of: &str, size: u32) {
        let image = (!of.is_empty()).then(|| self.covers.get(of, size)).flatten();
        let name = if image.is_some() { of } else { "" };
        if self.tinted.as_deref() == Some(name) {
            return;
        }
        // While the next cover is on its way the ground stays as it was.
        if image.is_none() && !of.is_empty() && self.tinted.is_some() {
            return;
        }
        self.tinted = Some(name.to_string());
        let layer = &mut self.layers[PIECES];
        paint_back(&mut layer.canvas, image.as_deref());
        layer.version += 1;
    }

    /// Covers that arrived are painted now and then, not one by one.
    fn covers_due(&mut self) -> bool {
        let version = self.covers.version();
        if self.painting() || version == self.covers_seen || self.covers_at.elapsed() < COVERS_EVERY {
            return false;
        }
        (self.covers_seen, self.covers_at) = (version, Instant::now());
        true
    }

    /// The panel under the radio menu. Moving within what is in view paints nothing anew. `lines` are the
    /// rows of the settings, needed while those are in view.
    ///
    /// With a painter (`paint_apart`) the page before it stays as it was until the new one is painted, a frame or
    /// two; nothing is given while there is none yet.
    /// What of the page is under the mouse at `at` (on the screen), and where that is.
    pub fn under(&self, browser: &Browser, library: &Library, settings: usize, [x, y]: [f32; 2]) -> Option<([f32; 4], tube_view::Zone)> {
        let [left, top] = place();
        let at = [(x - left) / SHOWN, (y - top) / SHOWN];
        tube_view::zones(&self.fonts, browser, library, settings, self.stay.pad()).into_iter().filter(|(_, zone)| *zone != tube_view::Zone::Check || !self.checks.is_empty()).find(|(area, _)| at[0] >= area[0] && at[0] < area[0] + area[2] && at[1] >= area[1] && at[1] < area[1] + area[3])
    }

    /// The mouse's pointer, and a ring around what is under it.
    pub fn pointer([x, y]: [f32; 2], under: Option<[f32; 4]>) -> Vec<Sprite> {
        let mut sprites = under.map(|area| nine(RING_AT, on_screen(area), [255, 190, 225, 220])).unwrap_or_default();
        sprites.extend(nine(ROUND_AT, [x - 9.0, y - 9.0, 18.0, 18.0], tube_view::RED));
        sprites.extend(nine(ROUND_AT, [x - 5.0, y - 5.0, 10.0, 10.0], WHITE));
        sprites
    }

    pub fn panel(&mut self, browser: &Browser, library: &Library, now: &Now, hints: &Hints, lines: &[Line], look: Look) -> Vec<Sprite> {
        self.collect();
        if self.painting() {
            return self.shown.clone();
        }
        let sprites = self.page(browser, library, now, hints, lines, look);
        if self.painting() {
            return self.shown.clone();
        }
        if self.painter.is_some() {
            self.shown.clone_from(&sprites);
        }
        sprites
    }

    fn page(&mut self, browser: &Browser, library: &Library, now: &Now, hints: &Hints, lines: &[Line], look: Look) -> Vec<Sprite> {
        if let Some(at) = browser.choosing {
            return choose_view::panel(self, at, hints, look, browser.first_choice);
        }
        let accent = look.accent;
        let pad = self.stay.pad();
        let settings = browser.tab == SETTINGS && browser.detail.is_none();
        let at_home = browser.tab == HOME && browser.detail.is_none();
        // On the search: what was found for the words as they stand (asked for when it is time).
        crate::search::PICKED.set(pad);
        crate::grid::SIDE.set(true);
        let sought = (browser.tab == crate::browse::SEARCH && browser.detail.is_none()).then(|| browser.search.found(library));
        let fresh = self.covers_due();
        let shelves = if at_home { home(library) } else { Vec::new() };
        // With the Spotify app as the sound and no library to show, Home is what the app plays.
        let playing_page = at_home && now.app != App::NotUsed && shelves.is_empty();
        let cards: Vec<Entry> = if at_home { shelves.iter().flat_map(|shelf| shelf.cards.iter().cloned()).collect() } else { browser.cards(library) };
        // On Home: the part the listener is in, which one of it they are on, and how far that scrolls the page.
        let (on_shelf, on_slot) = shelf_of(&shelves, browser.at().min(cards.len().saturating_sub(1)));
        let scroll = scrolled(&shelves, on_shelf);
        let slide = shelves.get(on_shelf).map_or(0, |shelf| slid(shelf, on_slot));
        let listing = browser.detail.as_ref().map(|detail| library.get(&detail.source));
        let view = match (&browser.detail, &listing) {
            (Some(detail), Some(listing)) => format!("{:?} {} {} {}", detail.source, detail.first, listing.rows.len(), listing.done),
            _ if settings => format!("{lines:?} {:?} {:?}", self.checks, browser.check),
            _ if sought.is_some() => sought.as_ref().map(|(found, state)| search_view::painted_for(browser, found, state)).unwrap_or_default(),
            _ if at_home => format!("home {scroll} {on_shelf} {slide} {}", library.lacks_recent()),
            _ => format!("{} {} {}", browser.tab, browser.first_row(), cards.len()),
        };
        // The devices' page, and whether the listener is on a song that a long press would queue.
        let (on_devices, on_song) = (browser.device.is_some(), crate::queue::song_on(browser, library).is_some());
        let painted_for = format!("{view} {} {} {:?} {} {} {} {} {:?} {playing_page} {hints:?} {accent:?} {} {on_devices} {on_song} {:?} {} {} {}", settings && !browser.on_now, library.version(), (&now.uri, &now.by), now.paused, now.shuffle, now.cover, now.episode, now.app, self.player.version, self.stay, crate::grid::back_word(browser, pad), now.volume, crate::modes::LYRICS.load(std::sync::atomic::Ordering::Relaxed));
        if painted_for != self.painted_for || fresh {
            self.painted_for = painted_for;
            self.begin();
            let canvas = &mut self.layers[PAGE].canvas;
            canvas.clear();
            paint_tabs(canvas, &self.fonts, browser.kinds, browser.tab);
            match (&browser.detail, &listing) {
                _ if on_devices => crate::devices::paint(canvas, &self.fonts, &self.player, accent),
                (Some(detail), Some(listing)) => {
                    paint_detail(canvas, &self.fonts, &self.covers, detail, listing, now, accent);
                }
                _ if settings && browser.check == At::Page => check_view::paint_page(canvas, &self.fonts, &self.checks),
                _ => {
                    if settings {
                        paint_settings(canvas, &self.fonts, lines, accent, setting_rect);
                        if !self.checks.is_empty() {
                            check_view::paint_chip(canvas, &self.fonts, &self.checks);
                        }
                    } else if let Some((found, state)) = &sought {
                        search_view::paint(canvas, &self.fonts, &self.covers, browser, found, state, accent);
                    } else if playing_page {
                        paint_playing(canvas, &self.fonts, &self.covers, now, accent, &hints.pause);
                    } else if at_home {
                        paint_home(canvas, &self.fonts, &self.covers, &shelves, scroll, (on_shelf, slide), library);
                    } else {
                        paint_grid(canvas, &self.fonts, &self.covers, browser, &cards, library);
                    }
                }
            }
            // The foot comes last: a page that goes on below its view is cut off above it.
            canvas.fill([24, HINTS_TOP, PANEL[0] as i32 - 48, 1], [255, 255, 255, 22]);
            paint_now(canvas, &self.fonts, &self.covers, now);
            controls_view::paint(canvas, &self.fonts, now, &controls_view::keys(pad, hints));
            crate::modes::paint(canvas, &self.fonts, &self.player, accent);
            let take = match browser.check {
                At::Chip => "Open",
                At::Page => "Done",
                At::Elsewhere => if settings && !browser.on_now { "Change" } else { "Select" },
            };
            stay_view::paint(canvas, &self.fonts, &self.stay, hints, take, crate::grid::back_word(browser, pad), now.episode, on_song);
            self.finish();
        }

        let of = if now.cover.is_empty() { cards.iter().find(|card| !card.image.is_empty()).map(|card| (small(card).image, TILE[1] as u32)).unwrap_or_default() } else { (now.cover.clone(), NOW_COVER) };
        self.tint(&of.0, of.1);
        let mut sprites = vec![Sprite { layer: PIECES, area: on_screen([0.0, 0.0, PANEL[0] as f32, PANEL[1] as f32]), color: [255, 255, 255, look.ground], part: part(PIECES_SIZE, [BACK_AT[0] + 0.5, BACK_AT[1] + 0.5, BACK_AT[2] - 1.0, BACK_AT[3] - 1.0]) }];
        let mut over = Vec::new();
        if matches!(self.stay, crate::stay::Foot::Peek { .. }) {
            // Looked at from outside: nothing is under a highlight yet.
        } else if let Some((area, ring)) = crate::modes::focus(browser) {
            // On a chip above what is playing (a ring around it), or on a device of the devices' page.
            if ring {
                over.extend(nine(RING_AT, on_screen(area), accent));
            } else {
                sprites.extend(nine(ROUND_AT, on_screen(area), FOCUS));
            }
        } else if browser.check == At::Chip {
            over.extend(nine(RING_AT, on_screen(grown(check_view::chip_rect(&self.fonts), 5)), accent));
        } else if browser.check == At::Page {
            // Nothing on it is under a highlight.
        } else if browser.on_now {
            over.extend(nine(RING_AT, on_screen(NOW.map(|value| value as f32)), accent));
        } else if browser.tabs && browser.detail.is_none() {
            // On the row of kinds, where the D-pad changes the kind.
            over.extend(nine(RING_AT, on_screen(grown(tab_rect(browser.kinds, browser.tab), 5)), accent));
        } else {
            match &browser.detail {
                Some(detail) => match detail.button {
                    Some(button) => over.extend(nine(RING_AT, on_screen(grown(button_rect(button), 5)), accent)),
                    None if listing.as_ref().is_some_and(|listing| !listing.rows.is_empty()) => sprites.extend(nine(ROUND_AT, on_screen(row_rect(detail.at - detail.first)), FOCUS)),
                    None => {}
                },
                None if sought.is_some() => {
                    if let Some((found, _)) = &sought {
                        let (under, top) = search_view::sprites(browser, found, accent, on_screen);
                        sprites.extend(under);
                        over.extend(top);
                    }
                }
                None if settings && !lines.is_empty() => sprites.extend(nine(ROUND_AT, on_screen(setting_rect(browser.setting.min(lines.len() - 1))), FOCUS)),
                None if at_home && !cards.is_empty() => {
                    let [x, y, w, h] = home_rect(&shelves, on_shelf, on_slot - slide, scroll);
                    sprites.extend(nine(ROUND_AT, on_screen([x, y, w, h]), FOCUS));
                    over.push(disc(on_screen(home_disc(&shelves[on_shelf], [x, y, w, h])), accent));
                }
                None if !cards.is_empty() => {
                    let [x, y, w, h] = card_rect(browser.at().min(cards.len() - 1) - browser.first_row() * COLUMNS);
                    sprites.extend(nine(ROUND_AT, on_screen([x, y, w, h]), FOCUS));
                    over.push(disc(on_screen([x + (CARD_PAD + WORDED as i32) as f32 - 56.0, y + (CARD_PAD + WORDED as i32) as f32 - 56.0, DISC, DISC]), accent));
                }
                None => {}
            }
        }
        // A pixel of the page for every pixel of the screen.
        let sheet = &self.layers[PAGE].canvas;
        sprites.push(whole(PAGE, [whole_pixel(place()[0]), whole_pixel(place()[1]), sheet.width as f32 / sharp(), sheet.height as f32 / sharp()]));
        sprites.extend(over);
        if !now.uri.is_empty() {
            let [x, y, w, _] = on_screen([PROGRESS[0], PROGRESS[1], PROGRESS[2], 0.0]);
            sprites.extend(progress(now, [x, y, w], PEACH));
            // Not over the devices' page, which then lies where the large one would be.
            if playing_page && !on_devices {
                let [x, y, w, _] = on_screen([PLAYING_TEXT as f32, PLAYING_BAR as f32, (RIGHT - PLAYING_TEXT) as f32, 0.0]);
                sprites.extend(progress(now, [x, y, w], accent));
            }
        }
        sprites
    }
}

/// Where a piece of the panel is on the screen.
/// How far along the part `area` of the page the mouse at `at` is, 0 to 1.
pub fn along(area: [f32; 4], at: [f32; 2]) -> f32 {
    let [x, _, w, _] = on_screen(area);
    ((at[0] - x) / w.max(1.0)).clamp(0.0, 1.0)
}

fn on_screen([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    let at = place();
    let (left, top) = (whole_pixel(at[0] + x * SHOWN), whole_pixel(at[1] + y * SHOWN));
    [left, top, whole_pixel(at[0] + (x + w) * SHOWN) - left, whole_pixel(at[1] + (y + h) * SHOWN) - top]
}

/// The bar of how far the song is, with its two clocks under its ends.
fn progress(now: &Now, [x, y, width]: [f32; 3], accent: Color) -> Vec<Sprite> {
    let done = if now.length > 0.0 { (now.seconds / now.length).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let _ = accent;
    let mut sprites = vec![block([x, y, width, 4.0], [255, 255, 255, 46])];
    if done > 0.0 {
        sprites.push(Sprite { layer: PIECES, area: [x, y, width * done, 4.0], color: WHITE, part: part(PIECES_SIZE, [DUSK_AT[0] + 1.0, DUSK_AT[1] + 2.0, (DUSK_AT[2] - 2.0) * done, DUSK_AT[3] - 4.0]) });
    }
    sprites.extend(nine(ROUND_AT, [x + width * done - 6.0, y - 4.0, 12.0, 12.0], WHITE));
    let (elapsed, length) = (clock(now.seconds), clock(now.length));
    sprites.extend(digits(&elapsed, x - 14.0 - elapsed.len() as f32 * DIGIT_SHOWN[0], y - 10.0));
    sprites.extend(digits(&length, x + width + 14.0, y - 10.0));
    sprites
}

fn digits(text: &str, x: f32, y: f32) -> Vec<Sprite> {
    text.chars()
        .enumerate()
        .filter_map(|(at, letter)| {
            let cell = DIGIT_LETTERS.find(letter)? as f32;
            let (left, top) = (DIGITS_AT[0] + cell * DIGIT_SHOWN[0], DIGITS_AT[1]);
            Some(Sprite { layer: PIECES, area: [whole_pixel(x) + at as f32 * DIGIT_SHOWN[0], whole_pixel(y), DIGIT_SHOWN[0], DIGIT_SHOWN[1]], color: GREY, part: part(PIECES_SIZE, [left, top, DIGIT_SHOWN[0], DIGIT_SHOWN[1]]) })
        })
        .collect()
}

const PIECES_SIZE: [f32; 2] = [PARTS[0] as f32, PARTS[1] as f32];

fn part([width, height]: [f32; 2], [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x / width, y / height, (x + w) / width, (y + h) / height]
}

/// How far a text that is `over` pixels too long for its place is slid to the left after `shown`: it rests, goes to
/// its end, rests, and goes back.
fn slide(over: f32, shown: Duration) -> f32 {
    const RESTS: f32 = 2.5;
    const PACE: f32 = 60.0;
    let goes = (over / PACE).max(0.1);
    let at = shown.as_secs_f32() % (2.0 * (RESTS + goes));
    let there = if at < RESTS { 0.0 } else if at < RESTS + goes { (at - RESTS) / goes } else if at < 2.0 * RESTS + goes { 1.0 } else { 1.0 - (at - 2.0 * RESTS - goes) / goes };
    (over * there).round()
}

fn whole(layer: usize, area: [f32; 4]) -> Sprite {
    Sprite { layer, area, color: WHITE, part: [0.0, 0.0, 1.0, 1.0] }
}

/// The round play button, in the listener's colour.
fn disc(area: [f32; 4], accent: Color) -> Sprite {
    Sprite { layer: PIECES, area, color: accent, part: part(PIECES_SIZE, [DISC_AT[0], DISC_AT[1], DISC, DISC]) }
}

/// A plain rectangle of one colour.
fn block(area: [f32; 4], color: Color) -> Sprite {
    Sprite { layer: PIECES, area, color, part: part(PIECES_SIZE, BLOCK) }
}

/// A rounded piece stretched over `area` by its middle, so that its corners keep their size.
fn nine(at: [f32; 2], [x, y, w, h]: [f32; 4], color: Color) -> Vec<Sprite> {
    let corner = CORNER.min(w / 2.0).min(h / 2.0);
    let from = [0.0, CORNER, SLICE - CORNER, SLICE];
    let (to_x, to_y) = ([0.0, corner, w - corner, w], [0.0, corner, h - corner, h]);
    let mut sprites = Vec::with_capacity(9);
    for row in 0..3 {
        for column in 0..3 {
            let area = [x + to_x[column], y + to_y[row], to_x[column + 1] - to_x[column], to_y[row + 1] - to_y[row]];
            if area[2] > 0.0 && area[3] > 0.0 {
                // Half a pixel in from the piece's edges, so that its neighbours do not bleed in.
                let inset = |low: f32, high: f32| if high - low > 2.0 { (low + 0.5, high - low - 1.0) } else { (low, high - low) };
                let ((left, wide), (top, tall)) = (inset(from[column], from[column + 1]), inset(from[row], from[row + 1]));
                sprites.push(Sprite { layer: PIECES, area, color, part: part(PIECES_SIZE, [at[0] + left, at[1] + top, wide, tall]) });
            }
        }
    }
    sprites
}

fn grown([x, y, w, h]: [f32; 4], by: i32) -> [f32; 4] {
    let by = by as f32;
    [x - by, y - by, w + 2.0 * by, h + 2.0 * by]
}

/// The ground of the panel, small: plain dark violet, leaning only a little to the colour of the cover. The game
/// stretches it, which is what makes it smooth.
fn paint_back(canvas: &mut Canvas, cover: Option<&RgbaImage>) {
    const SKY: [(f32, [f32; 3]); 2] = [(0.0, [34.0, 15.0, 66.0]), (1.0, [22.0, 9.0, 45.0])];
    let lean = cover.map(|cover| {
        let colour = tone(cover).map(f32::from);
        let most = colour.iter().fold(1.0f32, |most, channel| most.max(*channel));
        colour.map(|channel| channel * (96.0 / most).min(1.0))
    });
    let [left, top, w, h] = BACK_AT.map(|side| (side * canvas.zoom).round() as usize);
    for y in 0..h {
        for x in 0..w {
            let (across, down) = (x as f32 / (w - 1) as f32, y as f32 / (h - 1) as f32);
            let next = SKY.iter().position(|(at, _)| *at >= down).unwrap_or(SKY.len() - 1).max(1);
            let ((from, upper), (to, lower)) = (SKY[next - 1], SKY[next]);
            let part = ((down - from) / (to - from)).clamp(0.0, 1.0);
            let much = 0.08 * (1.0 - across * 0.7) * (1.0 - down * 0.5);
            let depth = rounded_depth(x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32, 3.4 * canvas.zoom);
            let at = ((top + y) * canvas.width as usize + left + x) * 4;
            for channel in 0..3 {
                let sky = upper[channel] + (lower[channel] - upper[channel]) * part;
                let sky = lean.map_or(sky, |lean| sky + (lean[channel] - sky) * much);
                canvas.pixels[at + channel] = sky.round().clamp(0.0, 255.0) as u8;
            }
            canvas.pixels[at + 3] = ((depth + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}

/// How deep a point lies in a rounded rectangle; below nothing it is outside.
fn rounded_depth(x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let (dx, dy) = ((radius - x).max(x - (w - radius)).max(0.0), (radius - y).max(y - (h - radius)).max(0.0));
    if dx > 0.0 && dy > 0.0 { radius - (dx * dx + dy * dy).sqrt() } else { x.min(y).min(w - x).min(h - y) }
}

fn paint_pieces(canvas: &mut Canvas, fonts: &Fonts) {
    paint_back(canvas, None);
    canvas.fill([0, 0, 32, 32], WHITE);
    canvas.round([ROUND_AT[0] as i32, ROUND_AT[1] as i32, SLICE as i32, SLICE as i32], CORNER, WHITE);
    canvas.ring([RING_AT[0] as i32, RING_AT[1] as i32, SLICE as i32, SLICE as i32], CORNER, 3.0, WHITE);
    // White, to take the listener's colour as its tint; the sign stays black under any tint.
    canvas.circle(DISC_AT[0] + DISC / 2.0, DISC_AT[1] + DISC / 2.0, DISC / 2.0 - 0.5, WHITE);
    canvas.play_sign(DISC_AT[0] + DISC / 2.0 - 8.4, DISC_AT[1] + DISC / 2.0 - 10.0, 20.0, BLACK);
    for column in 0..DUSK_AT[2] as i32 {
        let along = column as f32 / (DUSK_AT[2] - 1.0);
        let colour = [0, 1, 2].map(|channel| (f32::from(tube_view::RED[channel]) * (1.0 - along) + f32::from(PEACH[channel]) * along) as u8);
        canvas.fill([DUSK_AT[0] as i32 + column, DUSK_AT[1] as i32, 1, DUSK_AT[3] as i32], [colour[0], colour[1], colour[2], 255]);
    }
    for (at, letter) in DIGIT_LETTERS.chars().enumerate() {
        let text = letter.to_string();
        let middle = DIGITS_AT[0] + (at as f32 + 0.5) * DIGIT_SHOWN[0];
        canvas.text_mid(fonts, Face::Regular, 17.0, middle, DIGITS_AT[1] + 18.0, WHITE, &text);
    }
}

/// Where the cover numbered `slot` of those in view is in the panel (0 is the top left one).
fn card_rect(slot: usize) -> [f32; 4] {
    let (column, row) = ((slot % COLUMNS) as i32, (slot / COLUMNS) as i32);
    [(LEFT + column * (CARD[0] + CARD_GAP[0])) as f32, (GRID_TOP + row * (CARD[1] + CARD_GAP[1])) as f32, CARD[0] as f32, CARD[1] as f32]
}

/// How tall a part of Home is, with the room under it.
fn shelf_height(shelf: &Shelf) -> i32 {
    if shelf.title.is_empty() {
        let rows = shelf.cards.len().div_ceil(TILE_COLUMNS) as i32;
        rows * TILE[1] + (rows - 1).max(0) * TILE_GAP[1] + TILES_UNDER
    } else {
        SHELF_HEAD + card_size(shelf)[1] + SHELF_UNDER
    }
}

fn card_size(shelf: &Shelf) -> [i32; 2] {
    if shelf.wide() { WIDE_CARD } else { SHELF_CARD }
}

/// Where each part of Home begins, down the page from its top.
fn shelf_tops(shelves: &[Shelf]) -> Vec<i32> {
    let mut top = 0;
    let mut begins = |shelf: &Shelf| {
        let at = top;
        top += shelf_height(shelf);
        at
    };
    shelves.iter().map(&mut begins).collect()
}

/// The part of Home that is the first in view with the listener in the one numbered `on`: the earliest with which
/// theirs is still whole, so that where they came from stays in sight where there is room.
pub fn leads(shelves: &[Shelf], on: usize) -> usize {
    let tops = shelf_tops(shelves);
    let Some(theirs) = tops.get(on) else {
        return 0;
    };
    let foot = theirs + shelf_height(&shelves[on]) - SHELF_UNDER;
    tops[..on].iter().position(|top| foot - top <= VIEW_BOTTOM - GRID_TOP).unwrap_or(on)
}

/// How far down Home is scrolled with the listener in the part numbered `on`.
fn scrolled(shelves: &[Shelf], on: usize) -> i32 {
    shelf_tops(shelves).get(leads(shelves, on)).copied().unwrap_or(0)
}

/// How many cards of the part have slid out at the left, with the listener on the one numbered `slot`.
fn slid(shelf: &Shelf, slot: usize) -> usize {
    if shelf.title.is_empty() { 0 } else { (slot + 1).saturating_sub(shelf.seen()) }
}

/// Where the card numbered `slot` of those in view of the part numbered `shelf` of Home is in the panel.
fn home_rect(shelves: &[Shelf], shelf: usize, slot: usize, scroll: i32) -> [f32; 4] {
    let top = GRID_TOP + shelf_tops(shelves)[shelf] - scroll;
    if shelves[shelf].title.is_empty() {
        let (column, row) = ((slot % TILE_COLUMNS) as i32, (slot / TILE_COLUMNS) as i32);
        [(LEFT + column * (TILE[0] + TILE_GAP[0])) as f32, (top + row * (TILE[1] + TILE_GAP[1])) as f32, TILE[0] as f32, TILE[1] as f32]
    } else {
        let [wide, tall] = card_size(&shelves[shelf]);
        let step = (RIGHT - LEFT - wide) as f32 / (shelves[shelf].seen() - 1) as f32;
        [LEFT as f32 + (slot as f32 * step).round(), (top + SHELF_HEAD) as f32, wide as f32, tall as f32]
    }
}

/// Where the play button of a card of Home is, on the card at `area`: at a tile's right end, at the foot of a cover.
fn home_disc(shelf: &Shelf, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    let (pad, side) = (SHELF_PAD as f32, WIDE_DISC as f32);
    if shelf.title.is_empty() {
        [x + w - 52.0, y + (h - 40.0) / 2.0, 40.0, 40.0]
    } else if shelf.wide() {
        [x + w - side - 12.0, y + h - side - 12.0, side, side]
    } else {
        [x + pad + WORDED as f32 - 52.0, y + pad + WORDED as f32 - 52.0, side, side]
    }
}

/// Where the row numbered `slot` of the settings is in the panel.
fn setting_rect(slot: usize) -> [f32; 4] {
    [LEFT as f32, (GRID_TOP + slot as i32 * SETTING) as f32, (RIGHT - LEFT) as f32, (SETTING - 4) as f32]
}

fn row_rect(slot: usize) -> [f32; 4] {
    [LEFT as f32, (LIST_TOP + slot as i32 * ROW) as f32, (RIGHT - LEFT) as f32, (ROW - 4) as f32]
}

/// `pad`: LB stands before the first of them.
fn tab_rect(kinds: &[usize], tab: usize) -> [f32; 4] {
    let at = kinds.iter().position(|kind| *kind == tab).unwrap_or(0) as i32;
    [SIDE[0] as f32, (SIDE[1] + at * SIDE_STEP) as f32, SIDE[2] as f32, SIDE[3] as f32]
}

/// Play (0) and Shuffle (1), at the right of what was opened.
fn button_rect(button: usize) -> [f32; 4] {
    [(RIGHT - (2 - button as i32) * BUTTON[0] - (1 - button as i32) * 14) as f32, BUTTON_TOP as f32, BUTTON[0] as f32, BUTTON[1] as f32]
}

/// The way back from what is opened, under its first button.
fn back_rect() -> [f32; 4] {
    let [x, y, _, h] = button_rect(0);
    [x, y + h + 12.0, 110.0, 32.0]
}

fn rect(area: [f32; 4]) -> [i32; 4] {
    area.map(|value| value.round() as i32)
}

/// What is playing: its cover, its name, who it is by, and whether it is paused or shuffled. The bar of
/// how far it is and the clocks are sprites laid over this.
fn paint_now(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, now: &Now) {
    let (x, y) = (NOW[0] + NOW_PAD, NOW[1] + NOW_PAD);
    let left = (x + NOW_COVER as i32 + 16) as f32;
    let (room, middle) = ((NOW[0] + NOW[2]) as f32 - left, (y + NOW_COVER as i32 / 2) as f32);
    if now.uri.is_empty() {
        canvas.round([x, y, NOW_COVER as i32, NOW_COVER as i32], 8.0, PLATE);
        sun(canvas, x + 18, y + 18, 40);
        let (what, how) = match now.app {
            App::NotUsed => ("Nothing is playing", "Pick something on the right"),
            App::Open if crate::free::chosen() => ("Nothing is playing", "Pick a playlist on the right"),
            App::Open => ("Nothing is playing", "Play something in the Spotify app"),
            App::Closed => ("Spotify is not open", "Open Spotify on this PC"),
            App::WindowOpen => ("Nothing is playing", "Play something in its window"),
            App::WindowClosed => ("YouTube Music is not open", "Its window opens from here"),
        };
        canvas.text_in(fonts, Face::Bold, 19.0, left, middle - 3.0, room, WHITE, what);
        canvas.text_in(fonts, Face::Regular, 15.0, left, middle + 21.0, room, GREY, how);
        return;
    }
    cover(canvas, covers, &Entry { image: now.cover.clone(), ..Entry::default() }, x, y, NOW_COVER, 8.0);
    canvas.text_in(fonts, Face::Bold, 19.0, left, middle - 3.0, room, WHITE, &cues::clean(&now.title));
    canvas.text_in(fonts, Face::Regular, 15.0, left, middle + 21.0, room, GREY, &crate::words::say(&cues::clean(&now.by)));
}

/// Whether what plays is paused or shuffled, in a word or two; nothing when it just plays.
pub(crate) fn state_with_shuffle(now: &Now) -> &'static str {
    match (now.paused, now.shuffle) {
        (true, true) => "Paused  \u{2022}  Shuffle on",
        (true, false) => "Paused",
        (false, true) => "Shuffle on",
        (false, false) => "",
    }
}

/// Whether what plays is paused, in a word; nothing when it just plays. (Whether it is shuffled is on
/// the chips above it.)
fn state_of(now: &Now) -> &'static str {
    if now.paused { "Paused" } else { "" }
}

/// Home while the Spotify app on this PC is the station's sound and no library is connected: what the app
/// plays, large, or what to do so that it plays. The bar of how far it is and its clocks are sprites laid
/// over this.
fn paint_playing(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, now: &Now, accent: Color, pause: &str) {
    let (left, right, middle) = (LEFT as f32, RIGHT as f32, (LEFT + RIGHT) as f32 / 2.0);
    let foot = if now.app.is_window() { "YouTube Music gives other programs no library to browse: songs and playlists are picked in its own window." } else { "Your playlists, podcasts and albums appear here once the library is connected in Settings." };
    canvas.text_mid(fonts, Face::Regular, 18.0, middle, PLAYING_FOOT as f32, GREY, foot);
    if now.uri.is_empty() {
        let opens = format!("{pause} opens its window on this PC. Play something in it, then come back to the game.");
        let (what, how) = match now.app {
            App::Closed => ("Open Spotify on this PC", "The station plays what the Spotify app plays: start the app and pick something in it."),
            App::WindowClosed => ("Open YouTube Music", opens.as_str()),
            App::WindowOpen => ("Play something in YouTube Music", "The station plays what the YouTube Music window on this PC plays."),
            _ => ("Play something in the Spotify app", "The station plays what the Spotify app on this PC plays."),
        };
        sign(canvas, now.app, middle - 48.0, (PLAYING_TOP + 56) as f32, 96.0);
        canvas.text_mid(fonts, Face::Bold, 34.0, middle, (PLAYING_TOP + 216) as f32, WHITE, what);
        canvas.text_mid(fonts, Face::Regular, 20.0, middle, (PLAYING_TOP + 256) as f32, GREY, how);
        return;
    }
    canvas.text(fonts, Face::Bold, 24.0, left, (GRID_TOP + 30) as f32, WHITE, "Now playing");
    let from = if now.app.is_window() { "From the YouTube Music window on this PC" } else { "From the Spotify app on this PC" };
    canvas.text(fonts, Face::Regular, 16.0, right - fonts.width(Face::Regular, 16.0, from), (GRID_TOP + 30) as f32, GREY, from);
    cover(canvas, covers, &Entry { image: now.cover.clone(), ..Entry::default() }, LEFT, PLAYING_TOP, PLAYING_COVER, 12.0);
    let (x, room) = (PLAYING_TEXT as f32, (RIGHT - PLAYING_TEXT) as f32);
    let title = cues::clean(&now.title);
    let size = if fonts.width(Face::Bold, 44.0, &title) <= room { 44.0 } else { 32.0 };
    canvas.text_in(fonts, Face::Bold, size, x, (PLAYING_TOP + 64) as f32, room, WHITE, &title);
    canvas.text_in(fonts, Face::Regular, 26.0, x, (PLAYING_TOP + 112) as f32, room, WHITE, &cues::clean(&now.by));
    canvas.text_in(fonts, Face::Regular, 20.0, x, (PLAYING_TOP + 150) as f32, room, GREY, &cues::clean(&now.album));
    canvas.text(fonts, Face::Bold, 17.0, x, (PLAYING_BAR - 28) as f32, if now.paused { WHITE } else { accent }, state_of(now));
}

/// The sun going down over the sea, in bands: the radio's sign.
fn sun(canvas: &mut Canvas, x: i32, y: i32, side: u32) {
    let image = drawn_once(("sun", side), || {
        let (half, mut picture) = (side as f32 / 2.0, RgbaImage::new(side, side));
        for (column, row, pixel) in picture.enumerate_pixels_mut() {
            let (across, down) = (column as f32 + 0.5 - half, row as f32 + 0.5);
            let inside = (half - across.hypot(down - half)).clamp(0.0, 1.0);
            let along = down / side as f32;
            // The gaps grow towards the sea.
            let gap = [(0.56, 0.035), (0.68, 0.05), (0.81, 0.065)].iter().any(|(at, tall)| along >= *at && along < at + tall);
            let colour = [0, 1, 2].map(|channel| (f32::from(PEACH[channel]) * (1.0 - along) + f32::from(tube_view::RED[channel]) * along) as u8);
            pixel.0 = [colour[0], colour[1], colour[2], if gap { 0 } else { (inside * 255.0) as u8 }];
        }
        picture
    });
    canvas.image(&image, x, y, 0.0);
}

/// The kinds one under the other at the left with their signs, as in our first version, the one in view on a plate.
fn paint_tabs(canvas: &mut Canvas, fonts: &Fonts, kinds: &[usize], chosen: usize) {
    const SIGNS: [&str; TABS.len()] = ["\u{E80F}", "\u{E8FD}", "\u{E720}", "\u{E93C}", "\u{E713}", "\u{E721}"];
    sun(canvas, 26, 28, 38);
    canvas.write(fonts, Face::Bold, 21.0, 76.0, 54.0, WHITE, "PhoneRadio");
    canvas.fill([SIDE_END, 24, 1, HINTS_TOP - 48], [255, 255, 255, 22]);
    for kind in kinds {
        let [x, y, w, h] = rect(tab_rect(kinds, *kind));
        let on = *kind == chosen;
        if on {
            canvas.round([x, y, w, h], PLATE_ROUND, [108, 43, 217, 120]);
        }
        canvas.write(fonts, Face::Regular, 19.0, (x + 16) as f32, (y + 32) as f32, if on { tube_view::RED } else { GREY }, SIGNS[*kind]);
        canvas.text(fonts, if on { Face::Bold } else { Face::Regular }, 18.0, (x + 52) as f32, (y + 30) as f32, if on { WHITE } else { GREY }, TABS[*kind]);
    }
}

/// The settings: a row each, its name and what it is for on the left, where it stands on the right.
fn paint_settings(canvas: &mut Canvas, fonts: &Fonts, lines: &[Line], accent: Color, place: fn(usize) -> [f32; 4]) {
    for (slot, line) in lines.iter().enumerate() {
        let [x, y, w, h] = rect(place(slot));
        let (left, right, middle) = ((x + 22) as f32, (x + w - 22) as f32, y + h / 2);
        // Its two lines stand in the middle of it.
        let first = middle - 4;
        canvas.text(fonts, Face::Bold, 20.0, left, first as f32, WHITE, &line.title);
        let mut room = w as f32 - 44.0;
        match &line.value {
            Value::State(state, good) => {
                // Where it stands is said beside the name: what to do about it has the whole row.
                let colour = if *good { accent } else { AMBER };
                let wide = fonts.width(Face::Bold, 17.0, state);
                canvas.text(fonts, Face::Bold, 17.0, right - wide, (first - 1) as f32, colour, state);
                canvas.circle(right - wide - 16.0, (first - 7) as f32, 5.0, colour);
            }
            Value::Set(value) => {
                let on = value != "Off";
                let wide = (fonts.width(Face::Bold, 17.0, value) + 40.0).round().max(96.0);
                let chip = [(right - wide) as i32, middle - 19, wide as i32, 38];
                canvas.round(chip, PLATE_ROUND, PLATE);
                if on {
                    canvas.ring(chip, PLATE_ROUND, 1.5, [accent[0], accent[1], accent[2], 130]);
                }
                canvas.text_mid(fonts, Face::Bold, 17.0, right - wide / 2.0, (middle + 6) as f32, if on { WHITE } else { GREY }, value);
                room -= wide + 24.0;
            }
            Value::Colour(chosen) => {
                let all = ACCENTS.len() as i32;
                for (at, (_, colour)) in ACCENTS.iter().enumerate() {
                    let centre = right - ((all - 1 - at as i32) * (SWATCH + 14)) as f32 - SWATCH as f32 / 2.0;
                    if at == *chosen {
                        canvas.circle(centre, middle as f32, SWATCH as f32 / 2.0 + 5.0, WHITE);
                        canvas.circle(centre, middle as f32, SWATCH as f32 / 2.0 + 2.5, [24, 24, 24, 255]);
                    }
                    canvas.circle(centre, middle as f32, SWATCH as f32 / 2.0, *colour);
                }
                let swatches = (all * (SWATCH + 14)) as f32;
                let name = ACCENTS[*chosen].0;
                canvas.text(fonts, Face::Bold, 17.0, right - swatches - 10.0 - fonts.width(Face::Bold, 17.0, name), (middle + 6) as f32, WHITE, name);
                room -= swatches + 120.0;
            }
        }
        canvas.text_in(fonts, Face::Regular, 15.0, left, (first + 22) as f32, room, GREY, &line.about);
    }
}

/// The colour a cover is of on the whole, made lively enough to tint a page with and never glaring.
pub(crate) fn tone(image: &RgbaImage) -> [u8; 3] {
    let mut sum = [0u64; 3];
    for pixel in image.pixels() {
        for (channel, sum) in sum.iter_mut().enumerate() {
            *sum += u64::from(pixel.0[channel]);
        }
    }
    let count = (u64::from(image.width()) * u64::from(image.height())).max(1);
    let mean = sum.map(|sum| (sum / count) as f32);
    let grey = (mean[0] + mean[1] + mean[2]) / 3.0;
    let lively = mean.map(|channel| (grey + (channel - grey) * 1.5).max(0.0));
    let most = lively.iter().fold(1.0f32, |most, channel| most.max(*channel));
    let scale = (150.0 / most).clamp(0.5, 2.5);
    lively.map(|channel| (channel * scale).min(255.0) as u8)
}

/// The line under a card's name: what it is, and who it is by.
pub(crate) fn card_under(card: &Entry) -> String {
    if is_artist(&card.uri) {
        return "Artist".into();
    }
    if card.uri.contains(":episode:") {
        return card.by.clone();
    }
    match kind_of(&card.uri) {
        Kind::Liked => "Playlist".to_string(),
        Kind::Playlist if card.by.is_empty() => "Playlist".to_string(),
        Kind::Playlist => format!("Playlist \u{2022} {}", card.by),
        Kind::Show => card.by.clone(),
        Kind::Album => format!("Album \u{2022} {}", card.by),
    }
}

/// Said in the middle of a page that has nothing to show.
fn paint_nothing(canvas: &mut Canvas, fonts: &Fonts, library: &Library) {
    let words = if !library.connected() { "Not connected yet: Settings leads you through it" } else if library.version() < 3 { "Loading..." } else { "Nothing saved here yet" };
    canvas.text_mid(fonts, Face::Regular, 24.0, (LEFT + RIGHT) as f32 / 2.0, 360.0, GREY, words);
}

/// Home, as Spotify's own is laid out: tiles of what was played lately, then shelves of covers under their
/// titles. `scroll` is how far down the page the view begins; a part that goes on below it thins out. `slide`: the part the
/// listener is in, and how many of its cards have slid out at the left.
fn paint_home(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, shelves: &[Shelf], scroll: i32, slide: (usize, usize), library: &Library) {
    if library.lacks_recent() {
        let words = "Log in again in Settings for what you played lately";
        canvas.text(fonts, Face::Regular, 16.0, RIGHT as f32 - fonts.width(Face::Regular, 16.0, words), (TAB_TOP + 26) as f32, GREY, words);
    }
    if shelves.is_empty() {
        return paint_nothing(canvas, fonts, library);
    }
    let tops = shelf_tops(shelves);
    let across = [LEFT - 12, RIGHT - LEFT + 24];
    for (number, shelf) in shelves.iter().enumerate() {
        let top = GRID_TOP + tops[number] - scroll;
        if top < GRID_TOP {
            continue;
        }
        if top >= VIEW_BOTTOM {
            break;
        }
        let gone = if slide.0 == number { slide.1 } else { 0 };
        let seen = if shelf.title.is_empty() { shelf.cards.len() } else { shelf.seen() };
        if !shelf.title.is_empty() {
            paint_shelf_title(canvas, fonts, covers, shelves, shelf.title, top);
        }
        for (slot, card) in shelf.cards.iter().skip(gone).take(seen).enumerate() {
            let [x, y, w, h] = rect(home_rect(shelves, number, slot, scroll));
            if shelf.title.is_empty() {
                cover(canvas, covers, &small(card), x + 4, y + 4, (h - 8) as u32, 8.0);
                canvas.text_in(fonts, Face::Bold, 18.0, (x + h + 10) as f32, (y + 38) as f32, (w - h - 58) as f32, WHITE, &cues::clean(&card.title));
            } else if shelf.wide() {
                paint_wide(canvas, fonts, covers, card, [x, y, w, h]);
            } else {
                paint_card(canvas, fonts, covers, card, x + SHELF_PAD, y + SHELF_PAD);
            }
        }
        // The one that slides in next has its cover by then.
        if let Some(next) = shelf.cards.get(gone + seen).filter(|next| !next.image.is_empty() && slide.0 == number) {
            covers.get(&next.image, if shelf.wide() { WIDE_COVER } else { SHELF_COVER });
        }
        let foot = top + shelf_height(shelf);
        if foot > VIEW_BOTTOM {
            let from = top.max(VIEW_BOTTOM - FADE);
            canvas.fade([across[0], from, across[1], VIEW_BOTTOM - from]);
        }
    }
    canvas.erase([across[0], VIEW_BOTTOM, across[1], PANEL[1] as i32 + 4 - VIEW_BOTTOM]);
}

/// The title of a row of Home; that of one artist's releases has their face before it, where it is known.
fn paint_shelf_title(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, shelves: &[Shelf], title: &str, top: i32) {
    let artist = title.strip_prefix(MORE_FROM).and_then(|name| shelves.iter().flat_map(|shelf| &shelf.cards).find(|card| is_artist(&card.uri) && card.title == name));
    let Some(artist) = artist else {
        canvas.text(fonts, Face::Bold, 27.0, (LEFT + SHELF_PAD) as f32, (top + 31) as f32, WHITE, title);
        return;
    };
    let (left, side) = (LEFT + SHELF_PAD, 40);
    cover(canvas, covers, &small(artist), left, top, side as u32, side as f32 / 2.0);
    let text = (left + side + 12) as f32;
    canvas.text(fonts, Face::Regular, 14.0, text, (top + 13) as f32, GREY, MORE_FROM.trim_end());
    canvas.text(fonts, Face::Bold, 23.0, text, (top + 36) as f32, WHITE, &cues::clean(&artist.title));
}

fn is_artist(uri: &str) -> bool {
    uri.contains(":artist:")
}

/// A cover of Home with its words, `x` and `y` being the cover's corner: an artist is round, with the name in the middle.
fn paint_card(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, card: &Entry, x: i32, y: i32) {
    let (room, under) = (SHELF_COVER as f32, y + SHELF_COVER as i32);
    let title = cues::clean(&card.title);
    if is_artist(&card.uri) {
        let side = SHELF_COVER - 36;
        cover(canvas, covers, card, x + 18, y, side, side as f32 / 2.0);
        return canvas.text_mid(fonts, Face::Bold, 18.0, x as f32 + room / 2.0, (under - 10) as f32, WHITE, &fonts.fit(Face::Bold, 18.0, &title, room));
    }
    worded(canvas, fonts, covers, card, x, y);
}

/// A cover, and under it its name and who it is by.
fn worded(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, card: &Entry, x: i32, y: i32) {
    cover(canvas, covers, card, x, y, WORDED, 10.0);
    let (left, under, room) = (x as f32, (y + WORDED as i32) as f32, WORDED as f32 + 22.0);
    canvas.text_in(fonts, Face::Bold, 17.0, left, under + 21.0, room, WHITE, &cues::clean(&card.title));
    canvas.text_in(fonts, Face::Regular, 14.0, left, under + 39.0, room, GREY, &cues::clean(&card.by));
}

/// An episode to go on with: its cover, its name, the show and how long it still is, and what it is about.
fn paint_wide(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, card: &Entry, area: [i32; 4]) {
    let [x, y, w, _] = area;
    canvas.round(area, 10.0, TILE_GROUND);
    cover(canvas, covers, card, x + WIDE_PAD, y + WIDE_PAD, WIDE_COVER, 6.0);
    let left = (x + 2 * WIDE_PAD + WIDE_COVER as i32) as f32;
    let room = (x + w - WIDE_PAD) as f32 - left;
    canvas.text_in(fonts, Face::Bold, 18.0, left, (y + 34) as f32, room, WHITE, &cues::clean(&card.title));
    let minutes = (card.seconds * (1.0 - card.heard) / 60.0).ceil() as u64;
    let long = if minutes == 0 { String::new() } else { format!(" \u{2022} {minutes} min{}", if card.heard > 0.0 { " left" } else { "" }) };
    canvas.text_in(fonts, Face::Regular, 15.0, left, (y + 57) as f32, room, GREY, &cues::clean(&format!("{}{long}", card.by)));
    // Its two lines end before the play button.
    let room = room - WIDE_DISC as f32 - 12.0;
    let about = cues::clean(&card.about);
    let mut first = String::new();
    let mut rest = about.split(' ');
    let mut over = None;
    for word in rest.by_ref() {
        let longer = if first.is_empty() { word.to_string() } else { format!("{first} {word}") };
        if fonts.width(Face::Regular, 15.0, &longer) > room {
            over = Some(word);
            break;
        }
        first = longer;
    }
    let second = over.into_iter().chain(rest).collect::<Vec<_>>().join(" ");
    canvas.text(fonts, Face::Regular, 15.0, left, (y + 88) as f32, GREY, &first);
    canvas.text_in(fonts, Face::Regular, 15.0, left, (y + 108) as f32, room, GREY, &second);
    if card.heard > 0.0 {
        let bar = [left as i32, y + 128, room as i32, 4];
        canvas.round(bar, 2.0, [255, 255, 255, 60]);
        canvas.round([bar[0], bar[1], ((bar[2] as f64 * card.heard) as i32).max(4), 4], 2.0, WHITE);
    }
    let [dx, dy, side, _] = [x + w - WIDE_DISC - 12, y + WIDE_CARD[1] - WIDE_DISC - 12, WIDE_DISC, 0].map(|value| value as f32);
    canvas.circle(dx + side / 2.0, dy + side / 2.0, side / 2.0, WHITE);
    canvas.play_sign(dx + side / 2.0 - 7.0, dy + side / 2.0 - 8.0, 16.0, BLACK);
}

fn paint_grid(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, browser: &Browser, cards: &[Entry], library: &Library) {
    if cards.is_empty() {
        return paint_nothing(canvas, fonts, library);
    }
    for (slot, card) in cards.iter().skip(browser.first_row() * COLUMNS).take(GRID_ROWS * COLUMNS).enumerate() {
        let [x, y, ..] = rect(card_rect(slot));
        paint_card(canvas, fonts, covers, card, x + CARD_PAD, y + CARD_PAD);
    }
}

fn paint_detail(canvas: &mut Canvas, fonts: &Fonts, covers: &Covers, detail: &Detail, listing: &Listing, now: &Now, accent: Color) {
    let left = (LEFT + HEAD_COVER as i32 + 20) as f32;
    let play = rect(button_rect(0));
    let room = play[0] as f32 - 24.0 - left;
    cover(canvas, covers, &detail.head, LEFT, 24, HEAD_COVER, if is_artist(&detail.head.uri) { HEAD_COVER as f32 / 2.0 } else { 18.0 });
    let (kind, things) = match detail.kind {
        Kind::Playlist | Kind::Liked => ("PLAYLIST", "songs"),
        Kind::Album => ("ALBUM", "songs"),
        Kind::Show => ("PODCAST", "episodes"),
    };
    let (kind, things) = if is_artist(&detail.head.uri) { ("ARTIST", "hits") } else { (kind, things) };
    let _ = kind;
    let size = if fonts.width(Face::Bold, 38.0, &detail.head.title) <= room { 38.0 } else { 28.0 };
    canvas.text_in(fonts, Face::Bold, size, left, 80.0, room, WHITE, &cues::clean(&detail.head.title));
    let count = if listing.done { listing.rows.len() as u64 } else { detail.head.count.max(listing.rows.len() as u64) };
    let by = if detail.kind == Kind::Liked || is_artist(&detail.head.uri) { String::new() } else { detail.head.by.clone() };
    let counted = if count > 0 { crate::words::say(&format!("{count} {}", if count == 1 { things.trim_end_matches('s') } else { things })).into_owned() } else { String::new() };
    let under = [by, counted].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("  \u{2022}  ");
    canvas.text_in(fonts, Face::Regular, 18.0, left, 112.0, room, GREY, &cues::clean(&under));

    canvas.round(play, PLATE_ROUND, tube_view::RED);
    canvas.play_sign(play[0] as f32 + 36.0, play[1] as f32 + 15.0, 16.0, INK);
    canvas.text(fonts, Face::Bold, 19.0, play[0] as f32 + 62.0, play[1] as f32 + 30.0, INK, "Play");
    let shuffle = rect(button_rect(1));
    canvas.round(shuffle, PLATE_ROUND, if now.shuffle { accent } else { PLATE });
    canvas.text_mid(fonts, Face::Bold, 19.0, shuffle[0] as f32 + BUTTON[0] as f32 / 2.0, shuffle[1] as f32 + 30.0, if now.shuffle { INK } else { WHITE }, if now.shuffle { "Shuffle on" } else { "Shuffle" });

    // The way back, for the mouse; keys and pad have theirs at the foot.
    let back = rect(back_rect());
    canvas.round(back, PLATE_ROUND, PLATE);
    canvas.text_mid(fonts, Face::Bold, 15.0, (back[0] + back[2] / 2) as f32, (back[1] + 21) as f32, WHITE, "Back");

    let middle = (LEFT + RIGHT) as f32 / 2.0;
    if listing.rows.is_empty() {
        let words = match (&listing.failed, listing.done) {
            (Some(_), _) => "What is in this one is not listed. Play still starts it.",
            (None, false) => "Loading...",
            (None, true) => "Nothing in here",
        };
        canvas.text_mid(fonts, Face::Regular, 22.0, middle, (LIST_TOP + 120) as f32, GREY, words);
        return;
    }
    for (at, row) in listing.rows.iter().enumerate().skip(detail.first).take(LIST_ROWS) {
        let slot = at - detail.first;
        let [x, y, w, _] = rect(row_rect(slot));
        let playing = !now.uri.is_empty() && now.uri == row.uri;
        if playing {
            canvas.round(rect(row_rect(slot)), 14.0, [PEACH[0], PEACH[1], PEACH[2], 26]);
        }
        let mut text_left = (x + 18) as f32;
        if detail.kind == Kind::Album {
            let number = (at + 1).to_string();
            canvas.text_mid(fonts, Face::Regular, 18.0, (x + 36) as f32, (y + 39) as f32, if playing { PEACH } else { GREY }, &number);
            text_left = (x + 76) as f32;
        } else if detail.kind != Kind::Show {
            thumb(canvas, covers, row, x + 12, y + 8);
            text_left = (x + 76) as f32;
        }
        let length = if row.seconds > 0.0 { if detail.kind == Kind::Show { format!("{} min", (row.seconds / 60.0).round() as u64) } else { clock(row.seconds) } } else { String::new() };
        let length_wide = fonts.width(Face::Regular, 17.0, &length);
        canvas.text(fonts, Face::Regular, 17.0, (x + w - 20) as f32 - length_wide, (y + 39) as f32, GREY, &length);
        let room = (x + w) as f32 - text_left - 120.0;
        canvas.text_in(fonts, Face::Bold, 19.0, text_left, (y + 28) as f32, room, if playing { PEACH } else { WHITE }, &cues::clean(&row.title));
        let under = if detail.kind == Kind::Show {
            let heard = if row.heard >= 0.97 { "  \u{2022}  Played".to_string() } else if row.heard > 0.02 { format!("  \u{2022}  {} min left", ((1.0 - row.heard) * row.seconds / 60.0).ceil() as u64) } else { String::new() };
            format!("{}{heard}", date(&row.by))
        } else {
            row.by.clone()
        };
        let end = canvas.text_in(fonts, Face::Regular, 15.0, text_left, (y + 51) as f32, room, GREY, &cues::clean(&under));
        if detail.kind == Kind::Show && row.heard > 0.02 && row.heard < 0.97 {
            canvas.round([end as i32 + 14, y + 44, 110, 4], 2.0, [90, 90, 90, 255]);
            canvas.round([end as i32 + 14, y + 44, (110.0 * row.heard) as i32, 4], 2.0, accent);
        }
    }
}

/// A button of the pad as a coloured disc with its letter, or a key as a small plate with its name.
fn key(canvas: &mut Canvas, fonts: &Fonts, name: &str, x: f32, y: f32) {
    let name = crate::sony::name(name);
    if is_sign(name) {
        canvas.circle(x + 13.0, y + 13.0, 13.0, [20, 20, 24, 255]);
        return canvas.pad_sign(name, x + 13.0, y + 13.0);
    }
    let colour = match name {
        "A" => Some([107, 190, 69, 255]),
        "B" => Some([228, 58, 47, 255]),
        "X" => Some([47, 127, 222, 255]),
        "Y" => Some([243, 183, 0, 255]),
        _ => None,
    };
    match colour {
        Some(colour) => {
            canvas.circle(x + 13.0, y + 13.0, 13.0, colour);
            canvas.text_mid(fonts, Face::Bold, 17.0, x + 13.0, y + 19.0, BLACK, name);
        }
        None => {
            let wide = key_width(fonts, name);
            canvas.round([x as i32, y as i32, wide as i32, 26], 6.0, [255, 255, 255, 20]);
            canvas.text_mid(fonts, Face::Regular, 14.0, x + wide / 2.0, y + 18.0, [205, 192, 222, 255], name);
        }
    }
}

/// A PlayStation pad's face button.
fn is_sign(name: &str) -> bool {
    matches!(name, "Cross" | "Circle" | "Square" | "Triangle")
}

fn key_width(fonts: &Fonts, name: &str) -> f32 {
    let name = crate::sony::name(name);
    if is_sign(name) || matches!(name, "A" | "B" | "X" | "Y") { 26.0 } else { (fonts.width(Face::Bold, 15.0, name) + 16.0).round() }
}

/// The cover of `entry` as a square of `size`, a plain square until it has come, a heart for the liked songs.
pub(crate) fn cover(canvas: &mut Canvas, covers: &Covers, entry: &Entry, x: i32, y: i32, size: u32, radius: f32) {
    if entry.uri == crate::free::ADD {
        let (side, arm, thick) = (size as i32, size as i32 * 2 / 5, (size as i32 / 28).max(3));
        let (cx, cy) = (x + side / 2, y + side / 2);
        let ink = if crate::ytmusic::chosen() { WHITE } else { GREEN };
        canvas.round([x, y, side, side], radius, [42, 42, 42, 255]);
        canvas.fill([cx - arm / 2, cy - thick / 2, arm, thick], ink);
        return canvas.fill([cx - thick / 2, cy - arm / 2, thick, arm], ink);
    }
    if entry.uri.ends_with(":collection") {
        return canvas.image(&drawn_once(("liked", size), || liked(size)), x, y, radius);
    }
    match covers.get(&entry.image, size) {
        Some(image) => canvas.image(&image, x, y, radius),
        None => {
            canvas.round([x, y, size as i32, size as i32], radius, NO_COVER);
            canvas.circle(x as f32 + size as f32 / 2.0, y as f32 + size as f32 / 2.0, size as f32 * 0.16, [70, 70, 70, 255]);
            canvas.circle(x as f32 + size as f32 / 2.0, y as f32 + size as f32 / 2.0, size as f32 * 0.05, NO_COVER);
        }
    }
}

/// `entry` with its small picture for its cover, for where it is shown small.
pub(crate) fn small(entry: &Entry) -> Entry {
    Entry { image: if entry.thumb.is_empty() { entry.image.clone() } else { entry.thumb.clone() }, uri: entry.uri.clone(), ..Entry::default() }
}

fn thumb(canvas: &mut Canvas, covers: &Covers, entry: &Entry, x: i32, y: i32) {
    cover(canvas, covers, &Entry { uri: String::new(), ..small(entry) }, x, y, THUMB, 4.0);
}

/// The liked songs' cover: violet running to pale green, with a white heart.
fn liked(size: u32) -> RgbaImage {
    let side = size as f32;
    RgbaImage::from_fn(size, size, |x, y| {
        let along = (x as f32 + y as f32) / (2.0 * side);
        let mix = |from: f32, to: f32| (from + (to - from) * along) as u8;
        // Four looks at each pixel smooth the heart's edge.
        let inside = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().filter(|(dx, dy)| {
            let (hx, hy) = (((x as f32 + dx) / side - 0.5) * 4.6, (0.47 - (y as f32 + dy) / side) * 4.6);
            (hx * hx + hy * hy - 1.0).powi(3) - hx * hx * hy.powi(3) < 0.0
        });
        let heart = inside.count() as f32 / 4.0;
        let over = |under: u8| (f32::from(under) + (255.0 - f32::from(under)) * heart) as u8;
        image::Rgba([over(mix(69.0, 142.0)), over(mix(10.0, 200.0)), over(mix(245.0, 190.0)), 255])
    })
}

/// A picture that takes a while to work out, worked out once.
fn drawn_once(key: (&'static str, u32), draw: impl FnOnce() -> RgbaImage) -> Arc<RgbaImage> {
    static DRAWN: Mutex<Vec<((&str, u32), Arc<RgbaImage>)>> = Mutex::new(Vec::new());
    let mut drawn = DRAWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, image)) = drawn.iter().find(|(known, _)| *known == key) {
        return image.clone();
    }
    let image = Arc::new(draw());
    drawn.push((key, image.clone()));
    image
}

/// The station's own sign, or with the YouTube Music window as its source that one's.
pub(crate) fn sign(canvas: &mut Canvas, app: App, x: f32, y: f32, size: f32) {
    if crate::local::chosen() {
        return crate::local::draw_sign(canvas, x, y, size);
    }
    if app.is_window() || crate::ytmusic::chosen() { crate::ytmusic::draw_sign(canvas, x, y, size) } else { logo(canvas, x, y, size) }
}

/// A green disc with three level bars: the station's own sign.
pub(crate) fn logo(canvas: &mut Canvas, x: f32, y: f32, size: f32) {
    let image = drawn_once(("logo", size as u32), || {
        let mut own = Canvas::new(size as u32, size as u32);
        draw_logo(&mut own, 0.0, 0.0, size);
        RgbaImage::from_raw(own.width, own.height, own.pixels).unwrap_or_default()
    });
    for (column, row, pixel) in image.enumerate_pixels() {
        canvas.blend(x as i32 + column as i32, y as i32 + row as i32, pixel.0, 1.0);
    }
}

pub(crate) fn draw_logo(canvas: &mut Canvas, x: f32, y: f32, size: f32) {
    canvas.circle(x + size / 2.0, y + size / 2.0, size / 2.0, GREEN);
    let wide = size * 0.11;
    for (at, tall) in [(0.28, 0.24), (0.445, 0.5), (0.61, 0.14)] {
        let (left, top) = (x + size * at, y + size * (0.5 - tall / 2.0));
        canvas.round([left.round() as i32, top.round() as i32, wide.round() as i32, (size * tall).round() as i32], wide / 2.0, [18, 18, 18, 255]);
    }
}

/// "2026-01-02" as "Jan 2, 2026".
pub(crate) fn date(text: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<u32> = text.split('-').filter_map(|part| part.parse().ok()).collect();
    match parts[..] {
        [year, month, day] if (1..=12).contains(&month) => format!("{} {day}, {year}", MONTHS[month as usize - 1]),
        _ => text.to_string(),
    }
}

/// The frame as the game would draw it, over `under`: for the previews made without the game.
pub fn preview(under: &Canvas, layers: &[Layer], sprites: &[Sprite]) -> Canvas {
    let mut frame = under.clone();
    for sprite in sprites {
        frame.sprite(&layers[sprite.layer].canvas, sprite.area, sprite.color, sprite.part);
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{COVERS_SEEN, HOME_MOST, NEXT_EPISODES, WIDE_SEEN};

    #[test]
    fn a_rounded_piece_keeps_its_corners_and_covers_the_whole_area() {
        let sprites = nine(ROUND_AT, [100.0, 200.0, 300.0, 80.0], WHITE);
        assert_eq!(sprites.len(), 9);
        assert_eq!(sprites[0].area, [100.0, 200.0, 16.0, 16.0]);
        assert_eq!(sprites[4].area, [116.0, 216.0, 268.0, 48.0]);
        assert_eq!(sprites[8].area, [384.0, 264.0, 16.0, 16.0]);
        assert_eq!(nine(ROUND_AT, [0.0, 0.0, 12.0, 12.0], WHITE).len(), 4);
    }

    /// On every usual screen a pixel painted is a pixel shown, of the page, of the radio menu's and of the digits.
    #[test]
    fn on_a_screen_of_any_size_nothing_is_stretched() {
        let folder = std::env::temp_dir().join(format!("radio-sizes-{}", std::process::id()));
        let library = crate::library::Library::with(&crate::demo::lists());
        let mut screen = Screen::new(Arc::new(Covers::new(folder.clone()))).expect("a font");
        let (now, hints, look) = (crate::demo::first(), Hints::pad(), Look { ground: 205, accent: WHITE });
        for size in [[1280, 720], [1600, 900], [1920, 1200], [2560, 1440], [3840, 2160], [3440, 1440], [1920, 1080]] {
            assert!(screen.fit(size) && !screen.fit(size), "{size:?}");
            let to = sharp();
            let browser = Browser::on(crate::browse::PLAYLISTS, 9);
            for sprites in [screen.panel(&browser, &library, &now, &hints, &[], look), screen.bar(&now, false, &hints, "", look)] {
                let straight = |sprite: &&Sprite| [PAGE, BAR].contains(&sprite.layer) || (sprite.area[2] == DIGIT_SHOWN[0] && sprite.area[3] == DIGIT_SHOWN[1]);
                assert!(sprites.iter().filter(straight).count() > 1);
                for sprite in sprites.iter().filter(straight) {
                    let canvas = &screen.layers[sprite.layer].canvas;
                    let taken = [(sprite.part[2] - sprite.part[0]) * canvas.width as f32, (sprite.part[3] - sprite.part[1]) * canvas.height as f32];
                    for at in 0..2 {
                        assert!((taken[at] - sprite.area[2 + at] * to).abs() < 0.3, "{size:?} {sprite:?} {taken:?}");
                    }
                }
            }
        }
        // An unusual size is a fraction of a pixel off at most, and a tiny or a huge one is left at a bound.
        assert!(screen.fit([1366, 768]) && screen.fit([7680, 4320]) && sharp() == 2.0 && screen.fit([640, 360]) && sharp() == 0.5);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_panel_is_dragged_no_further_than_the_screens_edges() {
        assert_eq!(within([200.4, 150.6]), [200.0, 151.0]);
        assert_eq!(within([-300.0, -20.0]), [1.0, 1.0]);
        assert_eq!(within([5000.0, 5000.0]), [1920.0 - 1404.0, 1080.0 - 648.0]);
        assert_eq!(within(PANEL_AT), PANEL_AT);
        let [x, y] = place();
        assert!(holds([x + 40.0, y + 40.0]) && !holds([x - 2.0, y + 40.0]) && !holds([x + 40.0, y + 700.0]));
    }

    #[test]
    fn everything_fits_in_the_panel_and_the_panel_on_the_screen_and_a_date_reads_as_one() {
        let last = card_rect(GRID_ROWS * COLUMNS - 1);
        assert!(last[0] + last[2] <= RIGHT as f32 && last[1] + last[3] <= HINTS_TOP as f32);
        let row = row_rect(LIST_ROWS - 1);
        assert!(row[1] + row[3] <= HINTS_TOP as f32);
        assert_eq!(button_rect(1)[0] + BUTTON[0] as f32, RIGHT as f32);
        assert!(button_rect(0)[0] + (BUTTON[0] as f32) < button_rect(1)[0]);
        assert!(NOW[1] >= HINTS_TOP && NOW[1] + NOW[3] <= PANEL[1] as i32);
        let setting = setting_rect(2 + crate::prefs::ROWS - 1);
        assert!(setting[1] + setting[3] <= HINTS_TOP as f32 && setting_rect(0)[1] >= TAB_TOP as f32);
        let [x, y, w, h] = on_screen([0.0, 0.0, PANEL[0] as f32, PANEL[1] as f32]);
        assert!(x >= 32.0 && x + w <= CAR_WINDOW - 12.0 && y + h <= HEIGHT);
        // What the Spotify app plays, large: the clocks end with the cover, the line under it is clear of both it and the hints.
        let cover_foot = PLAYING_TOP + PLAYING_COVER as i32;
        assert!(PLAYING_BAR + 12 + DIGIT[1] as i32 <= cover_foot && cover_foot + 40 <= PLAYING_FOOT && PLAYING_FOOT + 20 <= HINTS_TOP && PLAYING_TEXT + 600 <= RIGHT);
        assert_eq!((state_of(&Now::default()), state_of(&Now { paused: true, ..Now::default() })), ("", "Paused"));
        assert_eq!(date("2026-01-02"), "Jan 2, 2026");
        assert_eq!(date("2026"), "2026");
    }

    #[test]
    fn home_fits_its_tiles_and_shelves_and_scrolls_a_part_at_a_time() {
        let cards = |count: usize| vec![Entry::default(); count];
        let shelves = [Shelf { title: "", cards: cards(TILE_COLUMNS * TILE_ROWS) }, Shelf { title: "One", cards: cards(HOME_MOST) }, Shelf { title: "Two", cards: cards(HOME_MOST) }, Shelf { title: "Three", cards: cards(2) }];
        // At the top: the tiles and the first shelf whole, the second beginning under them where there is room.
        let last_tile = home_rect(&shelves, 0, TILE_COLUMNS * TILE_ROWS - 1, 0);
        assert_eq!((last_tile[0] + last_tile[2], home_rect(&shelves, 0, 0, 0)[1]), ((LEFT + 4 * TILE[0] + 3 * TILE_GAP[0]) as f32, GRID_TOP as f32));
        let last_cover = home_rect(&shelves, 1, COVERS_SEEN - 1, 0);
        assert_eq!(last_cover[0] + last_cover[2], RIGHT as f32);
        assert_eq!((scrolled(&shelves, 0), scrolled(&shelves, 1)), (0, 0));
        // Wherever the listener is, their part is whole in view.
        for on in 0..shelves.len() {
            let theirs = home_rect(&shelves, on, 0, scrolled(&shelves, on));
            assert!(theirs[1] >= GRID_TOP as f32 && theirs[1] + theirs[3] <= VIEW_BOTTOM as f32, "{on}");
        }
        // A row slides only once the listener is past the last card in view.
        assert_eq!([0, 4, 5, 9].map(|slot| slid(&shelves[1], slot)), [0, 0, 1, 5]);
        assert_eq!(slid(&shelves[0], 7), 0);
        let next = [Shelf { title: NEXT_EPISODES, cards: cards(3) }];
        let second = home_rect(&next, 0, WIDE_SEEN - 1, 0);
        assert_eq!((second[0] + second[2], slid(&next[0], 2)), (RIGHT as f32, 1));
        assert!((DISC_AT[0] + DISC) as u32 <= PARTS[0] && DISC_AT[0] >= RING_AT[0] + SLICE && DISC_AT[1] + DISC <= DIGITS_AT[1]);
        let [red, green, blue] = tone(&RgbaImage::from_pixel(4, 4, image::Rgba([200, 40, 40, 255])));
        assert!((148..=150).contains(&red) && green == blue && green < 12);
    }
}
