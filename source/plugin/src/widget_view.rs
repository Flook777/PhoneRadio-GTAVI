//! The small sign of what plays while driving, right on the game's map, in the stack of the game's own small windows
//! (`larp::hud`): the next turn, the car's name and the others go on top of it. The card of our first version: the
//! cover, the song, how loud it is and how far, dimmed while it is paused. Only to be looked at.
//! It holds one small picture of its own, let go with the rest when it is not shown. A part of `screen`.

use super::*;

/// Where the game's stack is not known: right of the map, on its foot.
pub const ELSEWHERE: [f32; 2] = [356.0, 1052.0];
/// As wide as the map and the game's windows on it.
const WIDE: i32 = 302;
const CARD_TALL: i32 = 88;
/// It is painted at twice its size, so that its small letters stay sharp on a larger screen.
const SCALE: i32 = 2;
pub(super) const WIDGET_SIZE: [u32; 2] = [1200, (CARD_TALL * SCALE + 8 + 56) as u32];
/// A title too long for its place, whole, to be slid through it.
const STRIP: i32 = CARD_TALL * SCALE + 10;
/// A plain white block under the picture, for the line of how far the song is.
const BLOCK_AT: [i32; 4] = [0, CARD_TALL * SCALE + 1, 16, 7];
/// Beside it pink going into orange, for the part that was heard.
const DUSK_LONG: i32 = 240;
const DUSK_LEFT: i32 = 24;
const CARD_COVER: u32 = 140;
/// Another volume stands out for this long.
const LOUD_FOR: Duration = Duration::from_millis(1600);
const COMES_IN: f32 = 0.25;
const PAUSED: f32 = 0.8;

/// What the widget was last shown for.
#[derive(Default)]
pub struct Widget {
    painted_for: String,
    song: String,
    /// The volume it was last shown with.
    volume: Option<u32>,
    louder: Option<Instant>,
    /// How wide the title is where it is too long, where its place begins and how wide that is, as painted.
    title: Option<[f32; 4]>,
    since: Option<Instant>,
}

impl Screen {
    /// The widget as it is at `at`: sprites laid out from its left edge and its foot. The first is its whole ground.
    pub fn widget(&mut self, now: &Now, look: Look, at: Instant) -> Vec<Sprite> {
        if now.uri.is_empty() {
            return Vec::new();
        }
        let song = format!("{} {}", now.uri, now.title);
        if self.widget.song != song {
            (self.widget.song, self.widget.since) = (song, Some(at));
        }
        if self.widget.volume.is_some_and(|volume| volume != now.volume) {
            self.widget.louder = Some(at);
        }
        self.widget.volume = Some(now.volume);
        let shown_for = self.widget.since.map_or(Duration::ZERO, |since| at.duration_since(since));
        let loud = self.widget.louder.is_some_and(|since| at.duration_since(since) < LOUD_FOR);
        let tall = CARD_TALL;
        let fresh = self.covers_due();
        let painted_for = format!("{loud} {} {} {} {} {} {} {:?}", look.ground, now.paused, now.title, now.by, now.cover, now.volume, look.accent);
        if painted_for != self.widget.painted_for || fresh || self.layers[WIDGET].canvas.rested() {
            self.widget.painted_for = painted_for;
            let Layer { canvas, version, .. } = &mut self.layers[WIDGET];
            let (fonts, covers) = (&self.fonts, &*self.covers);
            canvas.clear();
            canvas.fill(BLOCK_AT, WHITE);
            for column in 0..DUSK_LONG {
                let along = column as f32 / (DUSK_LONG - 1) as f32;
                let colour = [0, 1, 2].map(|channel| (f32::from(tube_view::RED[channel]) * (1.0 - along) + f32::from(PEACH[channel]) * along) as u8);
                canvas.fill([DUSK_LEFT + column, BLOCK_AT[1], 1, BLOCK_AT[3]], [colour[0], colour[1], colour[2], 255]);
            }
            let (wide, high) = (WIDE * SCALE, tall * SCALE);
            // The same ground as the panel's: solid, tinted, glass or clear.
            canvas.round([0, 0, wide, high], 24.0, [GROUND[0], GROUND[1], GROUND[2], look.ground.min(225)]);
            let playing = Entry { image: now.cover.clone(), ..Entry::default() };
            let title = cues::clean(&now.title);
            self.widget.title = None;
            // Too long for its place it is painted whole under the rest, and slid through there.
            let mut put = |canvas: &mut Canvas, size: f32, x: f32, baseline: f32, room: f32| {
                let whole = fonts.width(Face::Bold, size, &title);
                if whole <= room {
                    canvas.text(fonts, Face::Bold, size, x, baseline, WHITE, &title);
                } else {
                    let most = WIDGET_SIZE[0] as f32 - 4.0;
                    canvas.text_in(fonts, Face::Bold, size, 2.0, (STRIP + 40) as f32, most, WHITE, &title);
                    self.widget.title = Some([whole.min(most), x, baseline - 40.0, room]);
                }
            };
            cover(canvas, covers, &playing, 18, 18, CARD_COVER, 16.0);
            let (x, room) = (180.0, (wide - 180 - 28) as f32);
            put(canvas, 37.0, x, 58.0, room);
            // How loud it is: a speaker and the number at the right, pink while it changes.
            let (end, number) = (x + room, now.volume.to_string());
            let begins = end - fonts.width(Face::Bold, 30.0, &number);
            canvas.write(fonts, Face::Bold, 30.0, begins, 103.0, if loud { tube_view::RED } else { WHITE }, &number);
            canvas.write(fonts, Face::Regular, 34.0, end - 104.0, 110.0, look.accent, if now.volume == 0 { "\u{E74F}" } else { "\u{E767}" });
            let by = cues::clean(&now.by);
            let by = if now.paused { format!("{}  \u{2022}  {by}", crate::words::say("Paused")) } else { by.to_string() };
            canvas.text_in(fonts, Face::Regular, 30.0, x, 103.0, room - 120.0, GREY, &by);
            *version += 1;
        }
        let strength = if now.paused { PAUSED } else { (shown_for.as_secs_f32() / COMES_IN).clamp(0.0, 1.0) };
        let faint = |[r, g, b, a]: Color| [r, g, b, (f32::from(a) * strength) as u8];
        let size = WIDGET_SIZE.map(|side| side as f32);
        let top = -tall as f32;
        let piece = part(size, [2.0, (BLOCK_AT[1] + 2) as f32, 12.0, 3.0]);
        let done = if now.length > 0.0 { (now.seconds / now.length).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let line = [91.0, -22.0, (WIDE - 91 - 14) as f32, 4.0];
        let heard = part(size, [DUSK_LEFT as f32 + 1.0, (BLOCK_AT[1] + 2) as f32, (DUSK_LONG - 2) as f32 * done, 3.0]);
        let mut sprites = vec![
            Sprite { layer: WIDGET, area: [0.0, top, WIDE as f32, tall as f32], color: faint(WHITE), part: part(size, [0.0, 0.0, (WIDE * SCALE) as f32, (tall * SCALE) as f32]) },
            Sprite { layer: WIDGET, area: line, color: faint([255, 255, 255, 60]), part: piece },
            Sprite { layer: WIDGET, area: [line[0], line[1], line[2] * done, line[3]], color: faint(WHITE), part: heard },
        ];
        if let Some([whole, x, y, room]) = self.widget.title {
            let off = slide(whole - room, shown_for);
            let small = |value: f32| value / SCALE as f32;
            sprites.push(Sprite { layer: WIDGET, area: [small(x), top + small(y), small(room), small(54.0)], color: faint(WHITE), part: part(size, [2.0 + off, STRIP as f32, room, 54.0]) });
        }
        sprites
    }

    /// The widget has not been shown for a while: lets go of what it is painted on. Gives whether there was any.
    pub fn rest_widget(&mut self) -> bool {
        let held = !self.layers[WIDGET].canvas.rested();
        self.layers[WIDGET].canvas.rest();
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pictures to look at of what stands on the screen outside the panel: PHONERADIO_LOOK names the folder.
    #[test]
    fn pictures_of_the_card_and_of_the_radio_menu() {
        let Ok(out) = std::env::var("PHONERADIO_LOOK") else { return };
        crate::words::set_thai(true);
        let folder = std::env::temp_dir().join(format!("radio-look-{}", std::process::id()));
        let mut screen = Screen::new(Arc::new(Covers::new(folder.clone()))).expect("a font");
        let look = Look { ground: 236, accent: tube_view::RED };
        let song = |title: &str, by: &str, seed: u32| Entry { title: title.into(), by: by.into(), uri: format!("yt:track:{seed}"), image: format!("{}{seed}", crate::demo::COVER), thumb: format!("{}{seed}", crate::demo::COVER), ..Entry::default() };
        screen.player = Arc::new(crate::remote::View { before: Some(song("ตกใจหมด (Remix)", "M@Ki", 2)), queue: vec![song("ขึ้นใจ (3am call) (feat. BLVCKHEART)", "ศิลปินตัวอย่าง", 3)], from: "เพลงขับรถกลางคืน".into(), spot: (5, 23), version: 1, ..Default::default() });
        let now = Now { uri: "yt:track:1".into(), title: "FON (feat. YUNGTARR, SURIYA MQT)".into(), by: "YOUNGGU".into(), cover: format!("{}1", crate::demo::COVER), seconds: 83.0, length: 201.0, volume: 70, ..Now::default() };
        let hints = Hints::keyboard("\\".into(), ["PgUp".into(), "PgDn".into()], ["-".into(), "=".into()]);
        let (start, mut shots) = (Instant::now(), Vec::new());
        for turn in 0..8 {
            let card = screen.widget(&now, look, start + Duration::from_secs(turn));
            let card = card.into_iter().map(|sprite| Sprite { area: [sprite.area[0] + 40.0, sprite.area[1] + 800.0, sprite.area[2], sprite.area[3]], ..sprite });
            shots = screen.bar(&now, false, &hints, "", look).into_iter().chain(card).collect::<Vec<_>>();
            std::thread::sleep(Duration::from_millis(80));
        }
        let mut under = Canvas::new(1920, 1080);
        under.fill([0, 0, 1920, 1080], [92, 120, 128, 255]);
        let whole = preview(&under, &screen.layers, &shots);
        let picture = RgbaImage::from_raw(1920, 1080, whole.pixels).unwrap();
        image::imageops::crop_imm(&picture, 0, 270, 1920, 560).to_image().save(format!("{out}/outside.png")).unwrap();
        crate::words::set_thai(false);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_card_comes_in_says_how_loud_it_is_and_runs_on_without_being_painted_anew() {
        let folder = std::env::temp_dir().join(format!("radio-widget-{}", std::process::id()));
        let mut screen = Screen::new(Arc::new(Covers::new(folder.clone()))).expect("a font");
        let (look, start) = (Look { ground: 150, accent: [30, 215, 96, 255] }, Instant::now());
        let after = |seconds: f32| start + Duration::from_secs_f32(seconds);
        let now = crate::demo::first();
        assert!(screen.widget(&Now::default(), look, start).is_empty(), "nothing plays, nothing is shown");
        let first = screen.widget(&now, look, start);
        assert_eq!((first[0].area, first[0].color[3]), ([0.0, -88.0, 302.0, 88.0], 0), "it comes in, it does not jump in");
        let version = screen.layers[WIDGET].version;
        assert_eq!(screen.widget(&now, look, after(2.0))[0].color[3], 255);
        let later = Now { seconds: now.length / 2.0, ..now.clone() };
        let sprites = screen.widget(&later, look, after(9.0));
        assert_eq!((sprites[2].area[2], sprites[0].area[3], screen.layers[WIDGET].version), (98.5, 88.0, version));
        // Another volume is painted at once, and once more when it no longer stands out.
        let louder = Now { volume: now.volume.saturating_sub(5), ..later.clone() };
        assert_eq!(screen.widget(&louder, look, after(10.0))[0].color[3], 255);
        screen.widget(&louder, look, after(11.0));
        assert_eq!(screen.layers[WIDGET].version, version + 1);
        screen.widget(&louder, look, after(12.0));
        assert_eq!(screen.layers[WIDGET].version, version + 2);
        // Paused it is dimmed.
        assert_eq!(screen.widget(&Now { paused: true, ..louder }, look, after(14.0))[0].color[3], 204);
        let other = Now { uri: "spotify:track:other".into(), ..later };
        // A title too long for its place is slid through it after a while, to its end and back; a short one stands.
        assert_eq!(sprites.len(), 3);
        let long = Now { uri: "spotify:track:long".into(), title: "A Title That Is Much Too Long For The Widget To Hold At Once".into(), ..now.clone() };
        let left = |sprites: &[Sprite]| sprites[3].part[0];
        let (begins, rests) = (left(&screen.widget(&long, look, after(20.0))), left(&screen.widget(&long, look, after(22.0))));
        assert_eq!(begins, rests);
        assert!(left(&screen.widget(&long, look, after(24.0))) > begins);
        assert_eq!((slide(120.0, Duration::from_secs(4)), slide(120.0, Duration::from_secs(9))), (90.0, 0.0));
        // Let go, it is painted again when it is next shown.
        assert!(screen.rest_widget() && !screen.rest_widget());
        let version = screen.layers[WIDGET].version;
        screen.widget(&other, look, after(30.0));
        assert!(screen.layers[WIDGET].version > version);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
