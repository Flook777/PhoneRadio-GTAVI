//! What plays and the buttons for it, each with its key beside it: the small bar that stands under the radio
//! menu until the listener goes in, and the same controls inside the panel. A part of `screen`.

use super::*;
use crate::glass::skip_sign;

/// The bar on the screen: where the panel begins, and as wide.
/// (With the rest of its sheet a whole number of pixels on every usual screen.)
pub(super) const BAR_SIZE: [u32; 2] = [1242, 234];
/// In the middle, under the radio menu.
const BAR_AT: [f32; 2] = [340.0, 296.0];
const BAR_COVER: u32 = 188;
/// Under the bar on its picture: a title too long for its place, whole, to be slid through it.
const BAR_STRIP: i32 = BAR_SIZE[1] as i32 + 2;
pub(super) const BAR_SHEET: [u32; 2] = [BAR_SIZE[0], BAR_SIZE[1] + 54 + STATIONS[3] as u32 + 2];
/// The strip under the game's row of stations with its LB, its line and its RB, on the 1920 x 1080 screen. In the
/// panel LB and RB turn the panel's pages, and the game goes on drawing its own: this is laid over them.
const STATIONS: [i32; 4] = [800, 163, 320, 34];
const STATIONS_AT: i32 = BAR_SIZE[1] as i32 + 54;
const TWICE: &str = "2\u{d7}";
const BAR_TEXT: i32 = 236;
const BAR_ROOM: i32 = 560;
/// The songs before and after, at the right.
const BAR_BESIDE: i32 = 852;
const BAR_SMALL: u32 = 56;
/// The line of how far the song is, under its name.
const BAR_LINE: i32 = 144;
const BAR_KEYS: i32 = 188;
/// The controls in the panel, from the top of the block of what plays: the middles of the three buttons, and where
/// the row of the volume begins.
const BUTTONS_AT: i32 = 650;
const BUTTONS: [i32; 3] = [720, 790, 860];
const VOLUME_AT: i32 = 649;
/// The volume: its sign, and its line from here to there.
const VOLUME: [i32; 3] = [1266, 1304, 1478];
const BUTTON_WIDE: i32 = 66;
const BUTTON_TALL: i32 = 48;
const TRACK: Color = [255, 255, 255, 60];

/// The names of the keys that go with the controls.
pub(super) struct Keys {
    /// Pressed twice for the previous track; or the previous track's own key.
    pub before: (bool, String),
    pub pause: String,
    pub next: String,
    /// Held with the two of the volume, on a pad.
    pub with: Option<String>,
    pub volume: [String; 2],
}

pub(super) fn keys(pad: bool, hints: &Hints) -> Keys {
    if pad {
        Keys { before: (true, "Y".into()), pause: "X".into(), next: "Y".into(), with: Some("B".into()), volume: ["LT".into(), "RT".into()] }
    } else {
        Keys { before: (false, hints.track[0].clone()), pause: hints.pause.clone(), next: hints.track[1].clone(), with: None, volume: hints.volume.clone() }
    }
}

/// The volume: its two keys at the ends of a line that is as full as the volume. Gives where it ends.
pub(super) fn volume(canvas: &mut Canvas, fonts: &Fonts, keys: &Keys, volume: u32, x: f32, y: i32, line: i32) -> f32 {
    let mut x = x;
    if let Some(with) = &keys.with {
        key(canvas, fonts, with, x, y as f32);
        x = canvas.text(fonts, Face::Bold, 17.0, x + key_width(fonts, with) + 6.0, (y + 19) as f32, GREY, "+") + 6.0;
    }
    key(canvas, fonts, &keys.volume[0], x, y as f32);
    x += key_width(fonts, &keys.volume[0]) + 10.0;
    canvas.round([x as i32, y + 10, line, 6], 3.0, TRACK);
    let full = line * volume.min(100) as i32 / 100;
    if full > 0 {
        canvas.round([x as i32, y + 10, full.max(6), 6], 3.0, WHITE);
    }
    x += line as f32 + 10.0;
    key(canvas, fonts, &keys.volume[1], x, y as f32);
    x + key_width(fonts, &keys.volume[1])
}

/// How wide `volume` is.
pub(super) fn volume_width(fonts: &Fonts, keys: &Keys, line: i32) -> f32 {
    let with = keys.with.as_ref().map_or(0.0, |with| key_width(fonts, with) + 12.0 + fonts.width(Face::Bold, 17.0, "+"));
    with + key_width(fonts, &keys.volume[0]) + key_width(fonts, &keys.volume[1]) + 20.0 + line as f32
}

/// The key of the track before with its middle at `middle`: on a pad "2x Y".
pub(super) fn before_key(canvas: &mut Canvas, fonts: &Fonts, (twice, name): &(bool, String), middle: f32, y: f32) {
    let wide = key_width(fonts, name);
    if *twice {
        let word = fonts.width(Face::Bold, 15.0, TWICE) + 6.0;
        let left = middle - (word + wide) / 2.0;
        canvas.text(fonts, Face::Bold, 15.0, left, y + 19.0, GREY, TWICE);
        key(canvas, fonts, name, left + word, y);
    } else {
        key(canvas, fonts, name, middle - wide / 2.0, y);
    }
}

/// The three buttons and the volume, inside the panel under what plays.
/// Where the three buttons are for the mouse, and the two halves of the volume.
pub(super) fn places() -> [[f32; 4]; 5] {
    let button = |middle: i32| [(middle - BUTTON_WIDE / 2) as f32, (BUTTONS_AT - BUTTON_TALL / 2 - 2) as f32, BUTTON_WIDE as f32, (BUTTON_TALL + 4) as f32];
    let half = (VOLUME[2] - VOLUME[0]) as f32 / 2.0;
    let volume = |at: f32| [VOLUME[0] as f32 + at, (VOLUME_AT - 4) as f32, half, 34.0];
    [button(BUTTONS[0]), button(BUTTONS[1]), button(BUTTONS[2]), volume(0.0), volume(half)]
}

pub(super) fn paint(canvas: &mut Canvas, fonts: &Fonts, now: &Now, keys: &Keys) {
    for (at, middle) in BUTTONS.into_iter().enumerate() {
        let (x, y) = (middle as f32, BUTTONS_AT as f32);
        match at {
            0 | 2 => skip_sign(canvas, x, y, 24, at == 2, WHITE),
            _ if now.paused => canvas.play_sign(x - 14.0, y - 16.0, 32.0, WHITE),
            _ => canvas.pause_sign(x - 14.0, y - 14.0, 28.0, WHITE),
        }
    }
    // How loud: a line with its sign. The names of the keys are in the settings, not under every button.
    let _ = keys;
    let (from, wide) = (VOLUME[1], VOLUME[2] - VOLUME[1]);
    canvas.text(fonts, Face::Regular, 19.0, VOLUME[0] as f32, (VOLUME_AT + 22) as f32, GREY, "\u{E767}");
    canvas.round([from, VOLUME_AT + 11, wide, 4], 2.0, TRACK);
    canvas.round([from, VOLUME_AT + 11, (wide * now.volume.min(100) as i32 / 100).max(4), 4], 2.0, WHITE);
}

/// The keys that work while the menu is open, in a row with what they do. Gives where it ends.
fn bar_keys(canvas: &mut Canvas, fonts: &Fonts, keys: &Keys, paused: bool, volume: u32, accent: Color) -> f32 {
    let (mut x, y) = (BAR_TEXT as f32, BAR_KEYS as f32);
    for (name, does) in [(&keys.before.1, "Previous"), (&keys.pause, if paused { "Play" } else { "Pause" }), (&keys.next, "Next")] {
        if does == "Previous" && keys.before.0 {
            x = canvas.text(fonts, Face::Bold, 15.0, x, y + 19.0, GREY, TWICE) + 5.0;
        }
        key(canvas, fonts, name, x, y);
        x = canvas.text(fonts, Face::Bold, 17.0, x + key_width(fonts, name) + 8.0, y + 19.0, WHITE, does) + 20.0;
    }
    if let Some(with) = &keys.with {
        key(canvas, fonts, with, x, y);
        x = canvas.text(fonts, Face::Bold, 15.0, x + key_width(fonts, with) + 4.0, y + 19.0, GREY, "+") + 4.0;
    }
    key(canvas, fonts, &keys.volume[0], x, y);
    x += key_width(fonts, &keys.volume[0]) + 8.0;
    canvas.write(fonts, Face::Regular, 18.0, x, y + 23.0, accent, if volume == 0 { "\u{E74F}" } else { "\u{E767}" });
    x = canvas.write(fonts, Face::Bold, 17.0, x + 24.0, y + 19.0, WHITE, &volume.to_string()) + 8.0;
    key(canvas, fonts, &keys.volume[1], x, y);
    x + key_width(fonts, &keys.volume[1])
}

impl Screen {
    /// The menu is held open on the station: what plays, what can be done to it from here, and how to go in.
    /// `idle` is said where nothing plays.
    pub fn bar(&mut self, now: &Now, pad: bool, hints: &Hints, idle: &str, look: Look) -> Vec<Sprite> {
        let fresh = self.covers_due();
        let playing = !now.uri.is_empty();
        let painted_for = format!("{pad} {hints:?} {idle} {:?} {} {} {} {:?} {}", (&now.uri, &now.title, &now.by), now.paused, now.cover, now.volume, look.accent, self.player.version);
        if self.bar_song != now.title || self.bar_at.is_none_or(|at| at.elapsed() > Duration::from_millis(500)) {
            (self.bar_song, self.bar_since) = (now.title.clone(), Instant::now());
        }
        self.bar_at = Some(Instant::now());
        if painted_for != self.bar_for || fresh {
            self.bar_for = painted_for;
            let Layer { canvas, version, .. } = &mut self.layers[BAR];
            let (fonts, covers) = (&self.fonts, &*self.covers);
            canvas.clear();
            let (title, by) = if playing {
                cover(canvas, covers, &Entry { image: now.cover.clone(), ..Entry::default() }, 24, 24, BAR_COVER, 12.0);
                (cues::clean(&now.title), cues::clean(&now.by))
            } else {
                canvas.round([24, 24, BAR_COVER as i32, BAR_COVER as i32], 12.0, PLATE);
                sun(canvas, 24 + 44, 24 + 44, 100);
                (idle.to_string(), "Everything else is inside".to_string())
            };
            let (x, room) = (BAR_TEXT as f32, BAR_ROOM as f32);
            let player = &self.player;
            // The list it is from, and which of it this is.
            if playing && player.spot.1 > 1 {
                let spot = format!("{} / {}", player.spot.0, player.spot.1);
                let wide = fonts.width(Face::Bold, 16.0, &spot);
                canvas.write(fonts, Face::Regular, 17.0, x, 44.0, TEAL, "\u{E8FD}");
                canvas.text_in(fonts, Face::Bold, 17.0, x + 28.0, 42.0, room - wide - 48.0, TEAL, &cues::clean(if player.from.is_empty() { "Playlist" } else { &player.from }));
                canvas.write(fonts, Face::Bold, 16.0, x + room - wide, 42.0, GREY, &spot);
            }
            let whole = fonts.width(Face::Bold, 34.0, &title);
            self.bar_title = if whole > room { whole.min(BAR_SHEET[0] as f32 - 4.0) } else { 0.0 };
            if whole > room {
                canvas.text_in(fonts, Face::Bold, 34.0, 2.0, (BAR_STRIP + 36) as f32, BAR_SHEET[0] as f32 - 4.0, WHITE, &title);
            } else {
                canvas.text(fonts, Face::Bold, 34.0, x, 88.0, WHITE, &title);
            }
            // What was just done is said in the place of the artist for a moment.
            let (colour, line) = if hints.said.is_empty() { (GREY, by) } else { (WHITE, cues::clean(&hints.said)) };
            canvas.text_in(fonts, Face::Regular, 21.0, x, 121.0, room, colour, &line);
            if playing {
                bar_keys(canvas, fonts, &keys(pad, hints), now.paused, now.volume, look.accent);
                let next = player.queue.first();
                for (top, says, song, none) in [(24, "Previous song", player.before.as_ref(), "This is the first song"), (106, "Next song", next, "This is the last song")] {
                    let (left, words) = (BAR_BESIDE, (BAR_BESIDE + BAR_SMALL as i32 + 14) as f32);
                    let room = BAR_SIZE[0] as f32 - 24.0 - words;
                    if let Some(song) = song {
                        cover(canvas, covers, &small(song), left, top, BAR_SMALL, 8.0);
                        canvas.text(fonts, Face::Regular, 13.0, words, (top + 13) as f32, GREY, says);
                        canvas.text_in(fonts, Face::Bold, 18.0, words, (top + 34) as f32, room, WHITE, &cues::clean(&song.title));
                        canvas.text_in(fonts, Face::Regular, 14.0, words, (top + 53) as f32, room, GREY, &cues::clean(&song.by));
                    } else {
                        canvas.round([left, top, BAR_SMALL as i32, BAR_SMALL as i32], 8.0, PLATE);
                        canvas.text(fonts, Face::Regular, 13.0, words, (top + 13) as f32, GREY, says);
                        canvas.text_in(fonts, Face::Regular, 16.0, words, (top + 35) as f32, room, GREY, none);
                    }
                }
                canvas.fill([BAR_BESIDE - 28, 24, 1, BAR_SIZE[1] as i32 - 48], [255, 255, 255, 26]);
            }
            // The way in, at the right end of the foot, where the eye goes last.
            let inward = if pad { "RS" } else { "\u{2193}" };
            let wide = key_width(fonts, inward) + 10.0 + fonts.width(Face::Bold, 18.0, "Open the panel") + 28.0;
            let open = [(BAR_SIZE[0] as f32 - 24.0 - wide) as i32, BAR_KEYS - 6, wide as i32, 38];
            canvas.round(open, PLATE_ROUND, tube_view::RED);
            key(canvas, fonts, inward, (open[0] + 14) as f32, BAR_KEYS as f32);
            canvas.text(fonts, Face::Bold, 18.0, (open[0] + 14) as f32 + key_width(fonts, inward) + 10.0, (BAR_KEYS + 19) as f32, INK, "Open the panel");
            // What is laid over the game's LB and RB once the listener is in the panel.
            let [_, _, wide, tall] = STATIONS;
            canvas.round([0, STATIONS_AT, wide, tall], 10.0, [GROUND[0], GROUND[1], GROUND[2], 255]);
            let says = "Back to the radio";
            let hold = fonts.width(Face::Regular, 16.0, "Hold");
            let mut x = (wide as f32 - hold - 14.0 - key_width(fonts, "B") - fonts.width(Face::Bold, 16.0, says)) / 2.0;
            let baseline = (STATIONS_AT + 22) as f32;
            x = canvas.text(fonts, Face::Regular, 16.0, x, baseline, GREY, "Hold") + 6.0;
            key(canvas, fonts, "B", x, (STATIONS_AT + 4) as f32);
            canvas.text(fonts, Face::Bold, 16.0, x + key_width(fonts, "B") + 8.0, baseline, WHITE, says);
            *version += 1;
        }
        let area = [BAR_AT[0], BAR_AT[1], BAR_SIZE[0] as f32, BAR_SIZE[1] as f32];
        let mut sprites = nine(ROUND_AT, area, [GROUND[0], GROUND[1], GROUND[2], look.ground]);
        let sheet = BAR_SHEET.map(|side| side as f32);
        sprites.push(Sprite { layer: BAR, area, color: WHITE, part: part(sheet, [0.0, 0.0, area[2], area[3]]) });
        if self.bar_title > 0.0 {
            let (room, off) = (BAR_ROOM as f32, slide(self.bar_title - BAR_ROOM as f32, self.bar_since.elapsed()));
            sprites.push(Sprite { layer: BAR, area: [area[0] + BAR_TEXT as f32, area[1] + 54.0, room, 48.0], color: WHITE, part: part(sheet, [2.0 + off, BAR_STRIP as f32 + 2.0, room, 48.0]) });
        }
        if playing {
            let done = if now.length > 0.0 { (now.seconds / now.length).clamp(0.0, 1.0) as f32 } else { 0.0 };
            let line = [area[0] + BAR_TEXT as f32, area[1] + BAR_LINE as f32, BAR_ROOM as f32, 4.0];
            sprites.push(block(line, TRACK));
            if done > 0.0 {
                sprites.push(Sprite { layer: PIECES, area: [line[0], line[1], line[2] * done, line[3]], color: WHITE, part: part(PIECES_SIZE, [DUSK_AT[0] + 1.0, DUSK_AT[1] + 2.0, (DUSK_AT[2] - 2.0) * done, DUSK_AT[3] - 4.0]) });
            }
            // Where it is, and how long it is, under the line's ends.
            let (elapsed, length) = (clock(now.seconds), clock(now.length));
            sprites.extend(digits(&elapsed, line[0], line[1] + 9.0));
            sprites.extend(digits(&length, line[0] + line[2] - length.len() as f32 * DIGIT_SHOWN[0], line[1] + 9.0));
        }
        sprites
    }
}

impl Screen {
    /// In the panel with a pad: over the game's own LB and RB, which do nothing for its stations there. Painted with
    /// the bar, which a pad always comes through.
    pub fn over_the_stations(&self) -> Option<Sprite> {
        let sheet = BAR_SHEET.map(|side| side as f32);
        let [x, y, w, h] = STATIONS.map(|side| side as f32);
        (!self.layers[BAR].canvas.rested()).then(|| Sprite { layer: BAR, area: [x, y, w, h], color: WHITE, part: part(sheet, [0.0, STATIONS_AT as f32, w, h]) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_controls_fit_their_places_with_a_pads_names_and_with_a_keyboards() {
        let fonts = Fonts::load().expect("a font");
        let keyboard = Hints::keyboard("P".into(), ["PgUp".into(), "PgDn".into()], ["[".into(), "]".into()]);
        for (pad, hints) in [(true, Hints::pad()), (false, keyboard)] {
            let keys = keys(pad, &hints);
            assert!(volume_width(&fonts, &keys, 110) <= (NOW[2] - 2 * NOW_PAD) as f32);
            // Under the radio menu: the row of keys ends where the songs beside it begin.
            let mut sheet = Canvas::new(BAR_SIZE[0], BAR_SIZE[1]);
            let end = bar_keys(&mut sheet, &fonts, &keys, false, 100, WHITE);
            assert!(end <= (BAR_BESIDE - 28) as f32, "{end}");
        }
        // Along the foot: what plays, the buttons over the line of how far it is with its clocks, the volume.
        let [x, y, wide] = PROGRESS;
        assert!((NOW[0] + NOW[2]) as f32 + 60.0 <= x && x + wide + 60.0 <= VOLUME[0] as f32 && VOLUME[2] < RIGHT);
        assert!(HINTS_TOP <= BUTTONS_AT - BUTTON_TALL / 2 && (BUTTONS_AT + BUTTON_TALL / 2) as f32 + 4.0 <= y && y + 14.0 <= PANEL[1] as f32);
    }
}
