//! The foot of the panel: with the menu held open, how to go in; inside, what the buttons do on the page (those of
//! what plays stand beside their controls: `controls_view`). A part of
//! `screen`, kept in a file of its own.

use super::*;
use crate::stay::Foot;

/// The small line under the line of buttons.
const NOTE_BASE: i32 = HINTS_TOP - 24;
const NOTE_SIZE: f32 = 14.0;
const NOTE_LEFT: f32 = 28.0;

/// `take` and `back` are what A and B do where the listener is.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(canvas: &mut Canvas, fonts: &Fonts, foot: &Foot, hints: &Hints, take: &str, back: &str, episode: bool, on_song: bool) {
    if !hints.said.is_empty() {
        let said: String = hints.said.chars().take(SAID_LETTERS).collect();
        // On a plate over the foot of what is shown.
        let (wide, middle) = (fonts.width(Face::Bold, 18.0, &said) + 48.0, (LEFT + RIGHT) as f32 / 2.0);
        canvas.round([(middle - wide / 2.0) as i32, HINTS_TOP - 60, wide as i32, 44], PLATE_ROUND, [66, 36, 118, 250]);
        canvas.text_mid(fonts, Face::Bold, 18.0, middle, (HINTS_TOP - 32) as f32, WHITE, &said);
    }
    // A pad's buttons are told; with keyboard and mouse one quiet line is enough.
    if matches!(foot, Foot::Inside { pad: false, .. }) {
        canvas.text_in(fonts, Face::Regular, NOTE_SIZE, NOTE_LEFT, NOTE_BASE as f32, SIDE_END as f32 - NOTE_LEFT - 8.0, [170, 156, 190, 255], "Hold Backspace to close");
        canvas.text_in(fonts, Face::Regular, NOTE_SIZE, NOTE_LEFT, (NOTE_BASE - 20) as f32, SIDE_END as f32 - NOTE_LEFT - 8.0, [170, 156, 190, 255], "Drag to move, or Home");
    } else {
        // One under the other, under the kinds.
        let entries = entries(foot, hints, take, back, episode, on_song);
        for (at, entry) in entries.iter().enumerate() {
            line(canvas, fonts, std::slice::from_ref(entry), HINTS_TOP - 20 - 34 * (entries.len() - at) as i32);
        }
    }
}

fn note(foot: &Foot) -> String {
    match foot {
        Foot::Peek { pad: true } => "Keep Left held and press the right stick to go in. Let go of Left and this goes away.".into(),
        Foot::Peek { pad: false } => "Press the Down arrow to go in. Let go of the Left arrow and this goes away.".into(),
        Foot::Inside { pad: true, .. } => "Let go of D-pad Left to close.".into(),
        Foot::Inside { pad: false, lasts } => {
            let by_itself = lasts.map(|seconds| format!(" It closes by itself after {seconds} s without a press.")).unwrap_or_default();
            format!("Hold Backspace to close from anywhere.{by_itself}")
        }
    }
}

/// A button's part of the line: what is held with it, the buttons, what they do.
type Entry3 = (String, Vec<String>, String);

fn entries(foot: &Foot, hints: &Hints, take: &str, back: &str, episode: bool, on_song: bool) -> Vec<Entry3> {
    let track = if episode { "episode" } else { "track" };
    let one = |name: &str| vec![name.to_string()];
    let alone = |names: Vec<String>, does: &str| (String::new(), names, does.to_string());
    let pad = match foot {
        Foot::Peek { pad } => {
            let next = if *pad { "Y" } else { &hints.track[1] };
            return vec![alone(one(if *pad { "RS" } else { "\u{2193}" }), "Browse"), alone(one(&hints.pause), "Pause / play"), alone(one(next), &format!("Next {track}"))];
        }
        Foot::Inside { pad, .. } => *pad,
    };
    let (a, b) = if pad { ("A", "B") } else { ("Enter", "Backspace") };
    let mut entries = vec![alone(one(if pad { "R-stick" } else { "Arrows" }), "Move"), alone(one(a), take), alone(one(b), back)];
    if on_song {
        entries.push((a.to_string(), Vec::new(), "Add to queue".to_string()));
    }
    entries
}

/// The line of buttons, as the usual foot draws it. Gives where it ends.
fn line(canvas: &mut Canvas, fonts: &Fonts, entries: &[Entry3], top: i32) -> f32 {
    let (top, baseline) = (top as f32, (top + 20) as f32);
    let mut x = NOTE_LEFT;
    for (hold, names, does) in entries {
        if !hold.is_empty() {
            x = canvas.text(fonts, Face::Regular, 16.0, x, baseline, GREY, "Hold") + 8.0;
            key(canvas, fonts, hold, x, top);
            x += key_width(fonts, hold) + 6.0;
            if !names.is_empty() {
                x = canvas.text(fonts, Face::Bold, 16.0, x, baseline, GREY, "+") + 6.0;
            }
        }
        for name in names {
            key(canvas, fonts, name, x, top);
            x += key_width(fonts, name) + 6.0;
        }
        x = canvas.text(fonts, Face::Bold, 17.0, x + 4.0, baseline, WHITE, does) + 34.0;
    }
    x - 34.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_foot_fits_the_panel_with_a_pads_names_and_with_a_keyboards() {
        let fonts = Fonts::load().expect("a font");
        let mut canvas = Canvas::new(PANEL[0], PANEL[1]);
        let room = PANEL[0] as f32 - 40.0;
        let keyboard = Hints::keyboard("P".into(), ["PgUp".into(), "PgDn".into()], ["[".into(), "]".into()]);
        for (pad, hints) in [(true, Hints::pad()), (false, keyboard)] {
            for foot in [Foot::Peek { pad }, Foot::Inside { pad, lasts: Some(20) }, Foot::Inside { pad, lasts: None }] {
                for (take, back) in [("Select", "Back"), ("Change", "Close")] {
                    let end = line(&mut canvas, &fonts, &entries(&foot, &hints, take, back, true, true), 0);
                    assert!(end <= room, "{foot:?}: {end}");
                }
                assert!(NOTE_LEFT + fonts.width(Face::Regular, NOTE_SIZE, &note(&foot)) <= room);
            }
        }
        assert!(NOTE_BASE + 6 <= PANEL[1] as i32);
    }
}
