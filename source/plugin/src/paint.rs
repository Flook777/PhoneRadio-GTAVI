//! Painting pictures of ours in memory: rounded shapes, covers, and words in a font of the PC. What is
//! painted here is handed to the game as a texture and drawn by the game.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use fontdue::{Font, FontSettings};
use image::RgbaImage;

use crate::mem::Holder;

/// Red, green, blue, alpha.
pub type Color = [u8; 4];

pub const WHITE: Color = [255, 255, 255, 255];
pub const CLEAR: Color = [0, 0, 0, 0];

const FONT_FOLDER: &str = r"C:\Windows\Fonts";
const REGULAR: [&str; 2] = ["segoeui.ttf", "arial.ttf"];
const BOLD: [&str; 2] = ["segoeuib.ttf", "arialbd.ttf"];
/// Letters Segoe UI has no shapes of: Thai and Korean are drawn with the fonts Windows has for them.
/// Windows' own signs (shuffle, repeat and the like) are letters of a font too.
const OTHERS: [Other; 3] = [
    Other { first: 0xE700, last: 0xF8FF, files: ["segmdl2.ttf", "segmdl2.ttf"] },
    Other { first: 0x0E00, last: 0x0E7F, files: ["LeelawUI.ttf", "LeelaUIb.ttf"] },
    Other { first: 0xAC00, last: 0xD7A3, files: ["malgun.ttf", "malgunbd.ttf"] },
];
const ELLIPSIS: &str = "...";

struct Other {
    first: u32,
    last: u32,
    /// Regular and bold.
    files: [&'static str; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Bold,
}

/// The PC's fonts and the letters drawn with them. Read once: whoever paints shares the one set.
#[derive(Clone)]
pub struct Fonts {
    shared: Arc<Shared>,
}

struct Shared {
    faces: Mutex<Faces>,
    /// Letters already drawn, by face, letter and size in quarter pixels.
    drawn: Mutex<HashMap<(Face, char, u32), Glyph>>,
    /// Thai letters with their signs, each drawn as one; None: this PC cannot.
    joined: Mutex<HashMap<(Face, String, u32), Option<Glyph>>>,
}

/// Letters come in blocks of this many. A font is read with the blocks asked for so far, not whole: read
/// whole, the two fonts of Windows hold 26 MB of shapes for some 9000 letters of every script, of which
/// a listener sees a few hundred.
const BLOCK: u32 = 256;
/// Read from the start: plain letters and digits, the accented letters of western Europe, dashes and quotes.
const FIRST_BLOCKS: [u32; 2] = [0, 0x2000 / BLOCK];

/// The two fonts as they are read now.
struct Faces {
    regular: Font,
    bold: Font,
    files: [PathBuf; 2],
    /// The blocks of letters the fonts were read with, in order; None: whole.
    blocks: Option<Vec<u32>>,
    /// The blocks either font has any letter of: for a letter of another block (most of the world's
    /// scripts, and every emoji) nothing is read again, as there is no shape to be had.
    known: Vec<u32>,
    /// The fonts of `OTHERS` that were needed so far, by their place there and face; None: this PC has none.
    others: HashMap<(usize, Face), Option<(Font, Vec<u32>)>>,
    /// What the two fonts hold of the heap, as measured while they were read.
    bytes: isize,
}

impl Faces {
    /// Before `letter` is drawn: a letter of a block not read yet has the fonts read again with that
    /// block added. Some milliseconds, once for a kind of letters.
    fn have(&mut self, letter: char) {
        let block = letter as u32 / BLOCK;
        if !self.known.contains(&block) {
            return;
        }
        let Some(blocks) = self.blocks.as_mut().filter(|blocks| !blocks.contains(&block)) else {
            return;
        };
        blocks.push(block);
        blocks.sort_unstable();
        let (started, blocks) = (Instant::now(), blocks.clone());
        let ((), bytes) = crate::mem::measured(|| {
            if let (Some(regular), Some(bold)) = (read(&self.files[0], Some(&blocks)), read(&self.files[1], Some(&blocks))) {
                (self.regular, self.bold) = (regular, bold);
            }
        });
        self.bytes += bytes;
        crate::mem::hold_more(Holder::Fonts, bytes, 0);
        crate::vicehook::log(&format!("Spotify: letters from U+{:04X} on are drawn for the first time: the fonts were read again in {:.1} ms and hold {:.2} MB now", block * BLOCK, started.elapsed().as_secs_f64() * 1000.0, self.bytes as f64 / 1_048_576.0));
    }
}

impl Faces {
    /// The font `letter` is drawn with.
    fn of(&mut self, face: Face, letter: char) -> &Font {
        let code = letter as u32;
        if let Some(place) = OTHERS.iter().position(|other| (other.first..=other.last).contains(&code)) {
            let block = code / BLOCK;
            let entry = self.others.entry((place, face)).or_insert_with(|| None);
            if entry.as_ref().is_none_or(|(_, blocks)| !blocks.contains(&block)) {
                let mut blocks = entry.as_ref().map_or_else(Vec::new, |(_, blocks)| blocks.clone());
                blocks.push(block);
                blocks.sort_unstable();
                let file = Path::new(FONT_FOLDER).join(OTHERS[place].files[usize::from(face == Face::Bold)]);
                let (font, bytes) = crate::mem::measured(|| read(&file, Some(&blocks)));
                self.bytes += bytes;
                crate::mem::hold_more(Holder::Fonts, bytes, 0);
                if let Some(font) = font {
                    *entry = Some((font, blocks));
                }
            }
            if self.others.get(&(place, face)).is_some_and(Option::is_some) {
                return &self.others[&(place, face)].as_ref().expect("looked at just now").0;
            }
        }
        self.have(letter);
        if face == Face::Bold { &self.bold } else { &self.regular }
    }
}

/// A Thai sign that stands over or under the letter before it and takes no room of its own.
fn rides(letter: char) -> bool {
    matches!(letter, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')
}

/// Tone marks and the silencing sign: they stand on top of whatever is over the letter already.
fn tone(letter: char) -> bool {
    matches!(letter, '\u{0E48}'..='\u{0E4C}')
}

/// Letters whose right leg reaches up to where the signs over a letter stand.
fn tall(letter: char) -> bool {
    matches!(letter, 'ป' | 'ฝ' | 'ฟ' | 'ฬ')
}

/// The font in `file`, with the letters of `blocks` (None: all of them).
fn read(file: &Path, blocks: Option<&[u32]>) -> Option<Font> {
    let whole = std::fs::read(file).ok()?;
    // Letters are drawn one by one, so what a font says about joining letters is never asked for: it
    // is not read either.
    let settings = FontSettings { load_substitutions: blocks.is_none(), ..FontSettings::default() };
    let bytes = match blocks.and_then(|blocks| only(&whole, blocks)) {
        Some(part) => part,
        None => whole,
    };
    Font::from_bytes(bytes, settings).ok()
}

/// The blocks the font in `file` has any letter of.
fn blocks_in(file: &Path) -> Vec<u32> {
    let mut blocks = Vec::new();
    if let Ok(bytes) = std::fs::read(file)
        && let Ok(face) = ttf_parser::Face::parse(&bytes, 0)
        && let Some(table) = face.tables().cmap
    {
        for list in table.subtables.into_iter().filter(|list| list.is_unicode()) {
            list.codepoints(|code| {
                if blocks.last() != Some(&(code / BLOCK)) {
                    blocks.push(code / BLOCK);
                }
            });
        }
    }
    blocks.sort_unstable();
    blocks.dedup();
    blocks
}

/// The font file `file` with its list of letters cut down to those of `blocks`: the shapes all stay in
/// the file, and whoever reads it works out only the listed ones. None for a file that is not one font
/// with a table of letters.
fn only(file: &[u8], blocks: &[u32]) -> Option<Vec<u8>> {
    if file.get(..4)? == b"ttcf" {
        return None;
    }
    let face = ttf_parser::Face::parse(file, 0).ok()?;
    // Runs of letters whose shapes follow one another: first letter, last letter, first shape.
    let mut runs: Vec<[u32; 3]> = Vec::new();
    for code in blocks.iter().flat_map(|block| block * BLOCK..(block + 1) * BLOCK) {
        let Some(shape) = char::from_u32(code).and_then(|letter| face.glyph_index(letter)).map(|shape| u32::from(shape.0)).filter(|shape| *shape != 0) else {
            continue;
        };
        match runs.last_mut() {
            Some([first, last, first_shape]) if *last + 1 == code && *first_shape + (code - *first) == shape => *last = code,
            _ => runs.push([code, code, shape]),
        }
    }
    // A table of letters with one list in it, of the kind that holds runs (format 12).
    let mut table: Vec<u8> = Vec::with_capacity(28 + runs.len() * 12);
    for (value, wide) in [(0u32, false), (1, false), (3, false), (10, false), (12, true), (12, false), (0, false), (16 + runs.len() as u32 * 12, true), (0, true), (runs.len() as u32, true)] {
        if wide { table.extend(value.to_be_bytes()) } else { table.extend((value as u16).to_be_bytes()) }
    }
    runs.iter().flatten().for_each(|value| table.extend(value.to_be_bytes()));
    // The file's list of tables is told where the new one is: at the end.
    let tables = usize::from(u16::from_be_bytes(file.get(4..6)?.try_into().ok()?));
    let record = (0..tables).map(|table| 12 + table * 16).find(|at| file.get(*at..*at + 4) == Some(b"cmap"))?;
    let mut part = file.to_vec();
    part.resize(part.len().next_multiple_of(4), 0);
    let at = part.len() as u32;
    part.get_mut(record + 8..record + 16)?.copy_from_slice(&[at.to_be_bytes(), (table.len() as u32).to_be_bytes()].concat());
    part.extend(table);
    Some(part)
}

impl Drop for Shared {
    fn drop(&mut self) {
        let letters = self.drawn.lock().map_or((0, 0), |drawn| (drawn.values().map(Glyph::weight).sum::<usize>(), drawn.len()));
        crate::mem::hold_more(Holder::Fonts, -self.faces.lock().map_or(0, |faces| faces.bytes), -2);
        crate::mem::hold_more(Holder::Letters, -(letters.0 as isize), -(letters.1 as isize));
    }
}

#[derive(Clone)]
struct Glyph {
    width: usize,
    height: usize,
    left: i32,
    /// From the baseline up to the top of the letter's picture.
    top: i32,
    advance: f32,
    coverage: std::sync::Arc<Vec<u8>>,
}

impl Glyph {
    /// What a drawn letter holds of the heap, about: its picture and its place in the list.
    fn weight(&self) -> usize {
        self.coverage.len() + size_of::<Glyph>() + 48
    }
}

impl Fonts {
    /// The PC's fonts; None when it has none of the ones we know.
    pub fn load() -> Option<Fonts> {
        static LOADED: Mutex<Weak<Shared>> = Mutex::new(Weak::new());
        let cuts = crate::mem::cuts();
        let mut loaded = LOADED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // The panel and the phone's page draw with the same two fonts: they are read once.
        if cuts && let Some(shared) = loaded.upgrade() {
            return Some(Fonts { shared });
        }
        let blocks = cuts.then(|| FIRST_BLOCKS.to_vec());
        let first = |names: &[&str]| names.iter().map(|name| PathBuf::from(format!("{FONT_FOLDER}\\{name}"))).find_map(|file| Some((read(&file, blocks.as_deref())?, file)));
        let (fonts, bytes) = crate::mem::measured(|| Some((first(&REGULAR)?, first(&BOLD)?)));
        let ((regular, regular_file), (bold, bold_file)) = fonts?;
        crate::mem::hold_more(Holder::Fonts, bytes, 2);
        let mut known = blocks_in(&regular_file);
        known.extend(blocks_in(&bold_file));
        let shared = Arc::new(Shared { faces: Mutex::new(Faces { regular, bold, files: [regular_file, bold_file], blocks, known, others: HashMap::new(), bytes }), drawn: Mutex::default(), joined: Mutex::default() });
        *loaded = Arc::downgrade(&shared);
        Some(Fonts { shared })
    }

    fn glyph(&self, face: Face, letter: char, size: f32) -> Glyph {
        let key = (face, letter, (size * 4.0) as u32);
        let mut drawn = self.shared.drawn.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(glyph) = drawn.get(&key) {
            return glyph.clone();
        }
        if crate::thai::is_eastern(letter) {
            let drawn_now = crate::thai::eastern(letter, face == Face::Bold, size);
            let glyph = drawn_now.map_or_else(|| Glyph { width: 0, height: 0, left: 0, top: 0, advance: size, coverage: std::sync::Arc::default() }, |one| Glyph { width: one.width, height: one.height, left: one.left, top: one.top, advance: size, coverage: std::sync::Arc::new(one.coverage) });
            crate::mem::hold_more(Holder::Letters, glyph.weight() as isize, 1);
            drawn.insert(key, glyph.clone());
            return glyph;
        }
        let mut faces = self.shared.faces.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let font = faces.of(face, letter);
        // A letter the font does not have takes no room, rather than showing as an empty box.
        let (metrics, coverage) = if font.lookup_glyph_index(letter) == 0 && !letter.is_whitespace() { (fontdue::Metrics::default(), Vec::new()) } else { font.rasterize(letter, size) };
        let glyph = Glyph { width: metrics.width, height: metrics.height, left: metrics.xmin, top: metrics.ymin + metrics.height as i32, advance: metrics.advance_width, coverage: std::sync::Arc::new(coverage) };
        crate::mem::hold_more(Holder::Letters, glyph.weight() as isize, 1);
        drawn.insert(key, glyph.clone());
        glyph
    }

    /// A Thai letter and the signs on it as one picture.
    fn joined(&self, face: Face, text: &str, size: f32) -> Option<Glyph> {
        let key = (face, text.to_string(), (size * 4.0) as u32);
        if let Some(known) = self.shared.joined.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&key) {
            return known.clone();
        }
        let advance = text.chars().filter(|letter| !rides(*letter)).map(|letter| self.glyph(face, letter, size).advance).sum();
        let glyph = crate::thai::joined(text, face == Face::Bold, size).map(|drawn| Glyph { width: drawn.width, height: drawn.height, left: drawn.left, top: drawn.top, advance, coverage: std::sync::Arc::new(drawn.coverage) });
        self.shared.joined.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(key, glyph.clone());
        glyph
    }

    /// Where every letter of `text` stands, Thai letters joined with their signs by Windows where it can.
    fn laid(&self, face: Face, size: f32, text: &str) -> (Vec<(Glyph, f32, i32)>, f32) {
        let sign = |letter: char| rides(letter) || letter == '\u{0E33}';
        if !text.chars().any(sign) {
            return self.laid_apart(face, size, text);
        }
        let (mut out, mut pen) = (Vec::new(), 0.0f32);
        let mut letters = text.chars().peekable();
        while let Some(first) = letters.next() {
            let mut piece = String::from(first);
            while let Some(next) = letters.next_if(|letter| sign(*letter)) {
                piece.push(next);
            }
            let one = (piece.chars().nth(1).is_some()).then(|| self.joined(face, &piece, size)).flatten();
            if let Some(glyph) = one {
                let at = pen;
                pen += glyph.advance;
                out.push((glyph, at, 0));
            } else {
                let (apart, wide) = self.laid_apart(face, size, &piece);
                out.extend(apart.into_iter().map(|(glyph, at, raised)| (glyph, pen + at, raised)));
                pen += wide;
            }
        }
        (out, pen)
    }

    /// Where every letter of `text` stands, from a pen at 0: its picture, the pen, and how far it is raised;
    /// and where the pen ends. Thai signs are put over and under their letters here, as fontdue only draws
    /// letters one by one and does not know how they join.
    fn laid_apart(&self, face: Face, size: f32, text: &str) -> (Vec<(Glyph, f32, i32)>, f32) {
        let mut letters: Vec<char> = Vec::with_capacity(text.len());
        for letter in text.chars() {
            if letter == '\u{0E33}' {
                // Sara am is a ring over the letter, under its tone mark, and a sara aa after it.
                let marks = letters.iter().rev().take_while(|letter| tone(**letter)).count();
                letters.insert(letters.len() - marks, '\u{0E4D}');
                letters.push('\u{0E32}');
            } else {
                letters.push(letter);
            }
        }
        let gap = (size / 16.0).round().max(1.0) as i32;
        let (mut out, mut pen, mut base, mut roof) = (Vec::with_capacity(letters.len()), 0.0f32, ' ', None);
        for letter in letters {
            let glyph = self.glyph(face, letter, size);
            if !rides(letter) {
                let at = pen;
                pen += glyph.advance;
                (base, roof) = (letter, None);
                out.push((glyph, at, 0));
                continue;
            }
            let under = matches!(letter, '\u{0E38}'..='\u{0E3A}');
            let back = if tall(base) && !under { size * 0.1 } else { 0.0 };
            let mut raised = 0;
            if tone(letter) {
                let floor = roof.unwrap_or_else(|| self.glyph(face, 'ก', size).top) + gap;
                raised = floor - (glyph.top - glyph.height as i32);
            }
            if !under {
                roof = Some(glyph.top + raised);
            }
            let at = pen - glyph.advance - back;
            out.push((glyph, at, raised));
        }
        (out, pen)
    }

    /// How wide our words `text` are at `size`, in the listener's language.
    pub fn width(&self, face: Face, size: f32, text: &str) -> f32 {
        self.wide(face, size, &crate::words::say(text))
    }

    /// How wide `text` is at `size`, as it stands.
    fn wide(&self, face: Face, size: f32, text: &str) -> f32 {
        if text.chars().any(|letter| (0x0E00..0x0E80).contains(&(letter as u32))) {
            return self.laid(face, size, text).1;
        }
        text.chars().map(|letter| self.glyph(face, letter, size).advance).sum()
    }

    /// `text`, or its start with dots, in `room` pixels.
    pub fn fit(&self, face: Face, size: f32, text: &str, room: f32) -> String {
        let text: &str = &crate::words::say_sentence(text);
        if self.wide(face, size, text) <= room {
            return text.to_string();
        }
        let dots = self.wide(face, size, ELLIPSIS);
        let (mut used, mut kept) = (0.0, String::new());
        for letter in text.chars() {
            // A sign over or under a letter stays with it.
            if !rides(letter) {
                used += self.glyph(face, letter, size).advance;
            }
            if used + dots > room {
                break;
            }
            kept.push(letter);
        }
        format!("{}{ELLIPSIS}", kept.trim_end())
    }
}

/// A picture being painted: `width` x `height` pixels, rows from the top, alpha not multiplied in.
#[derive(Clone, PartialEq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// What is painted is given in the page's own measure; the picture has this many pixels for each. A page is
    /// painted as large as it is shown: made smaller by the game, its letters were blurred.
    pub zoom: f32,
}

/// `image` at another size, kept: a page is painted again and again with the same covers.
fn sized(image: &Arc<RgbaImage>, w: u32, h: u32) -> Arc<RgbaImage> {
    type Kept = (std::sync::Weak<RgbaImage>, [u32; 2], Arc<RgbaImage>);
    static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, _, small)) = kept.iter().find(|(of, size, _)| *size == [w, h] && std::ptr::eq(of.as_ptr(), Arc::as_ptr(image))) {
        return small.clone();
    }
    kept.retain(|(of, _, _)| of.strong_count() > 0);
    let small = Arc::new(image::imageops::resize(image.as_ref(), w, h, image::imageops::FilterType::CatmullRom));
    kept.push((Arc::downgrade(image), [w, h], small.clone()));
    small
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Canvas {
        Canvas { width, height, pixels: vec![0; width as usize * height as usize * 4], zoom: 1.0 }
    }

    /// A page of `width` by `height` in its own measure, painted at `zoom`.
    pub fn zoomed(width: u32, height: u32, zoom: f32) -> Canvas {
        Canvas { zoom, ..Canvas::new((width as f32 * zoom - 0.01).ceil() as u32, (height as f32 * zoom - 0.01).ceil() as u32) }
    }

    /// The same place in pixels, its edges on whole ones.
    fn area(&self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        if self.zoom == 1.0 {
            return [x, y, w, h];
        }
        let at = |value: i32| (value as f32 * self.zoom).round() as i32;
        // Rows painted one by one meet without lying over each other: now and then one has no pixel of its own.
        [at(x), at(y), at(x + w) - at(x), at(y + h) - at(y)]
    }

    /// Empties the picture. One whose pixels were let go (`rest`) has them back here: every painting of
    /// a page begins with this.
    pub fn clear(&mut self) {
        if crate::brush::takes(self, || crate::brush::Stroke::Clear) {
            return;
        }
        let whole = self.width as usize * self.height as usize * 4;
        if self.pixels.len() == whole {
            self.pixels.fill(0);
        } else {
            self.pixels = vec![0; whole];
        }
    }

    /// Lets the pixels go while the picture is not shown. Nothing may be painted on it before `clear`.
    pub fn rest(&mut self) {
        self.pixels = Vec::new();
    }

    pub fn rested(&self) -> bool {
        self.pixels.is_empty()
    }

    /// Lays `color` over the pixel, as much as `coverage` (0 to 1) says.
    pub fn blend(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        if crate::brush::takes(self, || crate::brush::Stroke::Dot(x, y, color, coverage)) {
            return;
        }
        if self.zoom == 1.0 {
            return self.lay(x, y, color, coverage);
        }
        // A dot shares itself among the pixels it lies on.
        let (left, top) = (x as f32 * self.zoom, y as f32 * self.zoom);
        for row in top.floor() as i32..(top + self.zoom).ceil() as i32 {
            for column in left.floor() as i32..(left + self.zoom).ceil() as i32 {
                let across = (left + self.zoom).min(column as f32 + 1.0) - left.max(column as f32);
                let down = (top + self.zoom).min(row as f32 + 1.0) - top.max(row as f32);
                self.lay(column, row, color, coverage * across.max(0.0) * down.max(0.0));
            }
        }
    }

    /// The same, within the strokes here.
    fn lay(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let over = f32::from(color[3]) / 255.0 * coverage.clamp(0.0, 1.0);
        if over <= 0.0 {
            return;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let under = f32::from(self.pixels[at + 3]) / 255.0 * (1.0 - over);
        let alpha = over + under;
        for channel in 0..3 {
            self.pixels[at + channel] = ((f32::from(color[channel]) * over + f32::from(self.pixels[at + channel]) * under) / alpha).round() as u8;
        }
        self.pixels[at + 3] = (alpha * 255.0).round() as u8;
    }

    pub fn fill(&mut self, [x, y, w, h]: [i32; 4], color: Color) {
        if crate::brush::takes(self, || crate::brush::Stroke::Fill([x, y, w, h], color)) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, w, h]);
        for row in y.max(0)..(y + h).min(self.height as i32) {
            for column in x.max(0)..(x + w).min(self.width as i32) {
                self.put(column, row, color);
            }
        }
    }

    /// Lays `color` over the pixel; one that hides what is under it is simply written.
    fn put(&mut self, x: i32, y: i32, color: Color) {
        if color[3] == 255 {
            let at = (y as usize * self.width as usize + x as usize) * 4;
            self.pixels[at..at + 4].copy_from_slice(&color);
        } else {
            self.lay(x, y, color, 1.0);
        }
    }

    /// A rectangle with its corners rounded by `radius`.
    pub fn round(&mut self, [x, y, w, h]: [i32; 4], radius: f32, color: Color) {
        if crate::brush::takes(self, || crate::brush::Stroke::Round([x, y, w, h], radius, color)) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, w, h]);
        let radius = radius * self.zoom;
        let edge = radius.min(w as f32 / 2.0).min(h as f32 / 2.0).ceil() as i32 + 1;
        for row in y.max(0)..(y + h).min(self.height as i32) {
            for column in x.max(0)..(x + w).min(self.width as i32) {
                // Only the corners are rounded: the rest is simply filled.
                let (from_left, from_top) = (column - x, row - y);
                if (from_left >= edge && from_left < w - edge) || (from_top >= edge && from_top < h - edge) {
                    self.put(column, row, color);
                    continue;
                }
                let depth = rounded(from_left as f32 + 0.5, from_top as f32 + 0.5, w as f32, h as f32, radius);
                if depth > -0.5 {
                    self.lay(column, row, color, depth + 0.5);
                }
            }
        }
    }

    /// A piece of the dark border a display has along its edge: the band `thick` wide along the inside of a
    /// rounded rectangle (`page` wide and tall, grown by `out` on every side, its corners rounded by
    /// `radius`), soft over `feather` at its outer edge. The piece painted at `x`, `y` (`w` by `h`) is the
    /// part of that band whose top left is at `origin` of the page.
    #[allow(clippy::too_many_arguments)]
    pub fn rim(&mut self, [x, y, w, h]: [i32; 4], origin: [f32; 2], page: [f32; 2], radius: f32, out: f32, thick: f32, feather: f32, color: Color) {
        for row in 0..h {
            for column in 0..w {
                let (px, py) = (origin[0] + column as f32 + 0.5 + out, origin[1] + row as f32 + 0.5 + out);
                let depth = rounded(px, py, page[0] + 2.0 * out, page[1] + 2.0 * out, radius + out);
                let cover = (depth / feather).clamp(0.0, 1.0) * (thick - depth + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.lay(x + column, y + row, color, cover);
                }
            }
        }
    }

    /// `color` over the rectangle, as strong as `alpha` at its top and thinning to nothing at its foot, the
    /// top corners rounded by `radius`: the tint Spotify's pages have behind their heads.
    pub fn wash(&mut self, [x, y, w, h]: [i32; 4], radius: f32, color: [u8; 3], alpha: u8) {
        if crate::brush::takes(self, || crate::brush::Stroke::Wash([x, y, w, h], radius, color, alpha)) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, w, h]);
        let radius = radius * self.zoom;
        for row in y.max(0)..(y + h).min(self.height as i32) {
            let strength = (1.0 - (row - y) as f32 / h as f32).powf(1.6) * f32::from(alpha);
            for column in x.max(0)..(x + w).min(self.width as i32) {
                // Taller than it is, so that only the top corners are rounded.
                let depth = rounded((column - x) as f32 + 0.5, (row - y) as f32 + 0.5, w as f32, h as f32 + radius * 4.0, radius);
                if depth > -0.5 {
                    self.lay(column, row, [color[0], color[1], color[2], strength.round() as u8], depth + 0.5);
                }
            }
        }
    }

    /// Takes away what is in the rectangle.
    pub fn erase(&mut self, [x, y, w, h]: [i32; 4]) {
        if crate::brush::takes(self, || crate::brush::Stroke::Erase([x, y, w, h])) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, w, h]);
        for row in y.max(0)..(y + h).min(self.height as i32) {
            let (from, to) = (x.clamp(0, self.width as i32) as usize, (x + w).clamp(0, self.width as i32) as usize);
            let line = row as usize * self.width as usize * 4;
            self.pixels[line + from * 4..line + to * 4].fill(0);
        }
    }

    /// Thins what is in the rectangle out towards its foot, to nothing: what goes on below the view.
    pub fn fade(&mut self, [x, y, w, h]: [i32; 4]) {
        if crate::brush::takes(self, || crate::brush::Stroke::Fade([x, y, w, h])) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, w, h]);
        for row in y.max(0)..(y + h).min(self.height as i32) {
            let keep = 1.0 - (row - y + 1) as f32 / h as f32;
            for column in x.max(0)..(x + w).min(self.width as i32) {
                let at = (row as usize * self.width as usize + column as usize) * 4 + 3;
                self.pixels[at] = (f32::from(self.pixels[at]) * keep) as u8;
            }
        }
    }

    /// The outline, `thick` pixels inwards, of a rectangle with rounded corners.
    pub fn ring(&mut self, [x, y, w, h]: [i32; 4], radius: f32, thick: f32, color: Color) {
        if crate::brush::takes(self, || crate::brush::Stroke::Ring([x, y, w, h], radius, thick, color)) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, w, h]);
        let (radius, thick) = (radius * self.zoom, thick * self.zoom);
        self.shape([x, y, w, h], color, |px, py| {
            let outer = rounded(px, py, w as f32, h as f32, radius);
            outer.min(thick - outer)
        });
    }

    pub fn circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        if crate::brush::takes(self, || crate::brush::Stroke::Circle([cx, cy, radius], color)) {
            return;
        }
        let [cx, cy, radius] = [cx, cy, radius].map(|value| value * self.zoom);
        let side = (radius * 2.0).ceil() as i32 + 2;
        let (x, y) = ((cx - radius).floor() as i32 - 1, (cy - radius).floor() as i32 - 1);
        self.shape([x, y, side, side], color, |px, py| radius - ((px + x as f32 - cx).powi(2) + (py + y as f32 - cy).powi(2)).sqrt());
    }

    /// A PlayStation pad's sign around `(cx, cy)`, drawn as lines two pixels wide.
    pub fn pad_sign(&mut self, name: &str, cx: f32, cy: f32) {
        type Line = [(f32, f32); 2];
        let (color, lines): (Color, &[Line]) = match name {
            "Cross" => ([124, 178, 232, 255], &[[(-5.5, -5.5), (5.5, 5.5)], [(-5.5, 5.5), (5.5, -5.5)]]),
            "Square" => ([235, 140, 200, 255], &[[(-5.5, -5.5), (5.5, -5.5)], [(5.5, -5.5), (5.5, 5.5)], [(5.5, 5.5), (-5.5, 5.5)], [(-5.5, 5.5), (-5.5, -5.5)]]),
            "Triangle" => ([64, 226, 160, 255], &[[(0.0, -7.5), (6.8, 4.5)], [(6.8, 4.5), (-6.8, 4.5)], [(-6.8, 4.5), (0.0, -7.5)]]),
            _ => ([255, 102, 102, 255], &[]),
        };
        for y in (cy - 13.0) as i32..=(cy + 13.0) as i32 {
            for x in (cx - 13.0) as i32..=(cx + 13.0) as i32 {
                let (px, py) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let away = lines.iter().map(|[(ax, ay), (bx, by)]| {
                    let (dx, dy) = (bx - ax, by - ay);
                    let along = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                    (px - ax - along * dx).hypot(py - ay - along * dy)
                });
                let away = if lines.is_empty() { (px.hypot(py) - 6.5).abs() } else { away.fold(f32::MAX, f32::min) };
                let coverage = (1.6 - away).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    self.blend(x, y, color, coverage);
                }
            }
        }
    }

    /// A triangle pointing right (the play sign), in the square of `side` at `x`, `y`.
    pub fn play_sign(&mut self, x: f32, y: f32, side: f32, color: Color) {
        if crate::brush::takes(self, || crate::brush::Stroke::Play([x, y, side], color)) {
            return;
        }
        let [x, y, side] = [x, y, side].map(|value| value * self.zoom);
        let (left, tip) = (side * 0.16, side * 0.94);
        let slope = side / 2.0 / (tip - left);
        let norm = (1.0 + slope * slope).sqrt();
        self.shape([x as i32, y as i32, side as i32 + 1, side as i32 + 1], color, |px, py| {
            let (px, py) = (px + x.floor() - x, py + y.floor() - y);
            let along = (px - left) * slope;
            (px - left).min((py - along) / norm).min((side - along - py) / norm)
        });
    }

    /// Two upright bars (the pause sign), in the square of `side` at `x`, `y`.
    pub fn pause_sign(&mut self, x: f32, y: f32, side: f32, color: Color) {
        if crate::brush::takes(self, || crate::brush::Stroke::Pause([x, y, side], color)) {
            return;
        }
        let bar = (side * 0.3).round() as i32;
        self.fill([(x + side * 0.12) as i32, y as i32, bar, side as i32], color);
        self.fill([(x + side * 0.88) as i32 - bar, y as i32, bar, side as i32], color);
    }

    /// Paints where `inside` (given a pixel's middle, from the rectangle's corner) is positive; its value
    /// within a pixel of the edge is how far inside the middle is, which smooths the edge.
    fn shape(&mut self, [x, y, w, h]: [i32; 4], color: Color, inside: impl Fn(f32, f32) -> f32) {
        for row in y.max(0)..(y + h).min(self.height as i32) {
            for column in x.max(0)..(x + w).min(self.width as i32) {
                let depth = inside((column - x) as f32 + 0.5, (row - y) as f32 + 0.5);
                if depth > -0.5 {
                    self.lay(column, row, color, depth + 0.5);
                }
            }
        }
    }

    /// `image` as it is, its corners rounded by `radius`, its top left at `x`, `y`.
    pub fn image(&mut self, image: &Arc<RgbaImage>, x: i32, y: i32, radius: f32) {
        if crate::brush::takes(self, || crate::brush::Stroke::Image(image.clone(), x, y, radius)) {
            return;
        }
        let [x, y, w, h] = self.area([x, y, image.width() as i32, image.height() as i32]);
        let radius = radius * self.zoom;
        let fitted;
        let image = if self.zoom == 1.0 { image } else { fitted = sized(image, w as u32, h as u32); &fitted };
        let (w, h) = image.dimensions();
        let edge = radius.ceil() as u32 + 1;
        for (column, row, pixel) in image.enumerate_pixels() {
            let (px, py) = (x + column as i32, y + row as i32);
            if px < 0 || py < 0 || px >= self.width as i32 || py >= self.height as i32 {
                continue;
            }
            // Only the corners are rounded: the rest is laid down as it is.
            let in_corner = radius > 0.0 && (column < edge || column >= w.saturating_sub(edge)) && (row < edge || row >= h.saturating_sub(edge));
            if !in_corner {
                self.put(px, py, pixel.0);
                continue;
            }
            let depth = rounded(column as f32 + 0.5, row as f32 + 0.5, w as f32, h as f32, radius);
            if depth > -0.5 {
                self.lay(px, py, pixel.0, depth + 0.5);
            }
        }
    }

    /// Writes our words `text`, in the listener's language, from `x`, with the baseline at `baseline`. Gives where it ended.
    pub fn text(&mut self, fonts: &Fonts, face: Face, size: f32, x: f32, baseline: f32, color: Color, text: &str) -> f32 {
        self.write(fonts, face, size, x, baseline, color, &crate::words::say(text))
    }

    /// Writes `text` as it stands.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write(&mut self, fonts: &Fonts, face: Face, size: f32, x: f32, baseline: f32, color: Color, text: &str) -> f32 {
        if crate::brush::takes(self, || crate::brush::Stroke::Text(fonts.clone(), face, size, [x, baseline], color, text.to_string())) {
            return x + fonts.wide(face, size, text);
        }
        let (sharp, zoom) = (self.zoom != 1.0, self.zoom);
        // The same end as when the stroke is only noted.
        let end = x + fonts.wide(face, size, text);
        let (size, x, baseline) = (size * zoom, x * zoom, baseline * zoom);
        let (letters, _) = fonts.laid(face, size, text);
        for (glyph, at, raised) in letters {
            let (left, top) = ((x + at).round() as i32 + glyph.left, baseline.round() as i32 - glyph.top - raised);
            for row in 0..glyph.height {
                for column in 0..glyph.width {
                    let coverage = glyph.coverage[row * glyph.width + column];
                    if coverage > 0 {
                        // Small light letters on a dark page look thin: their edges are laid a little stronger.
                        let coverage = f32::from(coverage) / 255.0;
                        self.lay(left + column as i32, top + row as i32, color, if sharp { coverage.powf(if face == Face::Bold { 0.92 } else { 0.78 }) } else { coverage });
                    }
                }
            }
        }
        end
    }

    /// `text` in `room` pixels at most, cut with dots when longer.
    pub fn text_in(&mut self, fonts: &Fonts, face: Face, size: f32, x: f32, baseline: f32, room: f32, color: Color, text: &str) -> f32 {
        self.write(fonts, face, size, x, baseline, color, &fonts.fit(face, size, text, room))
    }

    /// `text` with its middle at `middle`.
    pub fn text_mid(&mut self, fonts: &Fonts, face: Face, size: f32, middle: f32, baseline: f32, color: Color, text: &str) {
        self.text(fonts, face, size, middle - fonts.width(face, size, text) / 2.0, baseline, color, text);
    }

    /// `lay` in full for a pixel known to be within, without its divisions: a whole screen is put together so.
    fn over(&mut self, x: i32, y: i32, color: Color) {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        match color[3] {
            0 => {}
            255 => self.pixels[at..at + 4].copy_from_slice(&color),
            alpha if self.pixels[at + 3] == 255 => {
                let (much, rest) = (u32::from(alpha), 255 - u32::from(alpha));
                for channel in 0..3 {
                    self.pixels[at + channel] = ((u32::from(color[channel]) * much + u32::from(self.pixels[at + channel]) * rest + 127) / 255) as u8;
                }
            }
            _ => self.lay(x, y, color, 1.0),
        }
    }

    /// The colour between the four pixels around a point, tinted.
    fn between(&self, x: f32, y: f32, tint: Color) -> Color {
        let (x, y) = (x.clamp(0.0, self.width as f32 - 1.0), y.clamp(0.0, self.height as f32 - 1.0));
        let (left, top) = (x as usize, y as usize);
        let (right, foot) = ((left + 1).min(self.width as usize - 1), (top + 1).min(self.height as usize - 1));
        let (tx, ty) = (x - left as f32, y - top as f32);
        let at = |x: usize, y: usize, channel: usize| f32::from(self.pixels[(y * self.width as usize + x) * 4 + channel]);
        [0, 1, 2, 3].map(|channel| {
            let upper = at(left, top, channel) * (1.0 - tx) + at(right, top, channel) * tx;
            let lower = at(left, foot, channel) * (1.0 - tx) + at(right, foot, channel) * tx;
            ((upper * (1.0 - ty) + lower * ty) * f32::from(tint[channel]) / 255.0).round() as u8
        })
    }

    /// Lays `part` (left, top, right, bottom, 0 to 1) of `other` into `area` of this picture, tinted with
    /// `color`: what the game does with a sprite. For the previews made without the game.
    pub fn sprite(&mut self, other: &Canvas, [x, y, w, h]: [f32; 4], color: Color, part: [f32; 4]) {
        let (x0, y0, x1, y1) = (x.round() as i32, y.round() as i32, (x + w).round() as i32, (y + h).round() as i32);
        // What is stretched is smoothed, as the game does it.
        let smooth = w > (part[2] - part[0]) * other.width as f32 * 1.2;
        for row in y0.max(0)..y1.min(self.height as i32) {
            for column in x0.max(0)..x1.min(self.width as i32) {
                let u = part[0] + (part[2] - part[0]) * ((column - x0) as f32 + 0.5) / (x1 - x0) as f32;
                let v = part[1] + (part[3] - part[1]) * ((row - y0) as f32 + 0.5) / (y1 - y0) as f32;
                if smooth {
                    self.over(column, row, other.between(u * other.width as f32 - 0.5, v * other.height as f32 - 0.5, color));
                    continue;
                }
                let sx = ((u * other.width as f32) as usize).min(other.width as usize - 1);
                let sy = ((v * other.height as f32) as usize).min(other.height as usize - 1);
                let at = (sy * other.width as usize + sx) * 4;
                if other.pixels[at + 3] == 0 {
                    continue;
                }
                let pixel: Color = [other.pixels[at], other.pixels[at + 1], other.pixels[at + 2], other.pixels[at + 3]];
                let tinted = if color == WHITE { pixel } else { [0, 1, 2, 3].map(|channel| (u16::from(pixel[channel]) * u16::from(color[channel]) / 255) as u8) };
                self.over(column, row, tinted);
            }
        }
    }
}

/// How far inside a rectangle of `w` x `h` with corners rounded by `radius` the point is (negative: outside).
fn rounded(px: f32, py: f32, w: f32, h: f32, radius: f32) -> f32 {
    let radius = radius.min(w / 2.0).min(h / 2.0);
    let (dx, dy) = ((px - w / 2.0).abs() - (w / 2.0 - radius), (py - h / 2.0).abs() - (h / 2.0 - radius));
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    radius - outside - dx.max(dy).min(0.0)
}

/// "3:07", "1:02:45"
pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    if seconds >= 3600 { format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60) } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_read_in_part_draws_its_letters_just_as_the_whole_font_does() {
        let file = Path::new(FONT_FOLDER).join(REGULAR[0]);
        let cyrillic = 0x0400 / BLOCK;
        let blocks = [0, 1, cyrillic, 0x2000 / BLOCK];
        let (whole, whole_bytes) = crate::mem::measured(|| read(&file, None).expect("a font"));
        let (part, part_bytes) = crate::mem::measured(|| read(&file, Some(&blocks)).expect("a font"));
        for letter in "AgjQ@ 0\u{e9}\u{df}\u{f1}\u{416}\u{44f}\u{2013}\u{2026}\u{2019}".chars() {
            assert!(part.lookup_glyph_index(letter) != 0 || letter == ' ', "{letter}");
            for size in [13.0, 22.0, 40.0] {
                let (metrics, coverage) = whole.rasterize(letter, size);
                let (part_metrics, part_coverage) = part.rasterize(letter, size);
                assert!(metrics == part_metrics && coverage == part_coverage, "{letter} at {size}");
            }
        }
        // A letter of a block that was not read has no shape (the plugin reads its block first), and
        // the part holds a small share of what the whole font holds.
        assert!(whole.lookup_glyph_index('\u{3a9}') != 0 && part.lookup_glyph_index('\u{3a9}') == 0);
        assert!(part_bytes * 6 < whole_bytes, "{part_bytes} of {whole_bytes}");
    }

    #[test]
    fn letters_of_a_kind_not_read_yet_are_read_when_they_are_first_drawn() {
        let fonts = Fonts::load().expect("a font");
        let whole = read(&Path::new(FONT_FOLDER).join(BOLD[0]), None).expect("a font");
        // Armenian: nothing else in the tests draws it.
        let letter = '\u{531}';
        let before = fonts.shared.faces.lock().unwrap().blocks.clone().expect("read in part");
        assert!(!before.contains(&(letter as u32 / BLOCK)));
        let wide = fonts.width(Face::Bold, 20.0, "\u{531}");
        assert!(wide > 0.0 && wide == whole.metrics(letter, 20.0).advance_width);
        let after = fonts.shared.faces.lock().unwrap().blocks.clone().expect("read in part");
        assert!(after.contains(&(letter as u32 / BLOCK)) && after.is_sorted() && after.len() == before.len() + 1);
        // A letter neither font has (most scripts, every emoji) has nothing read for it.
        assert_eq!(fonts.width(Face::Regular, 20.0, "\u{12000}\u{1f600}"), 0.0);
        assert_eq!(fonts.shared.faces.lock().unwrap().blocks.as_ref(), Some(&after));
        // Whoever loads the fonts again shares the same ones.
        assert!(Arc::ptr_eq(&Fonts::load().expect("a font").shared, &fonts.shared));
    }

    #[test]
    fn a_canvas_let_go_holds_nothing_and_is_whole_again_when_it_is_cleared() {
        let mut canvas = Canvas::new(40, 30);
        canvas.fill([0, 0, 40, 30], WHITE);
        canvas.rest();
        assert!(canvas.rested() && canvas.pixels.capacity() == 0);
        canvas.clear();
        assert!(!canvas.rested() && canvas.pixels.len() == 40 * 30 * 4 && canvas.pixels.iter().all(|byte| *byte == 0));
        canvas.fill([0, 0, 40, 30], WHITE);
        canvas.clear();
        assert!(canvas.pixels.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn a_rounded_rectangle_is_full_in_the_middle_and_empty_in_its_corners() {
        let mut canvas = Canvas::new(40, 20);
        canvas.round([0, 0, 40, 20], 8.0, [10, 20, 30, 255]);
        let alpha = |x: usize, y: usize| canvas.pixels[(y * 40 + x) * 4 + 3];
        assert_eq!(alpha(20, 10), 255);
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(39, 19), 0);
        assert_eq!(alpha(0, 10), 255);
        assert_eq!(&canvas.pixels[(10 * 40 + 20) * 4..][..3], &[10, 20, 30]);
    }

    #[test]
    fn colour_laid_over_colour_mixes_by_its_alpha() {
        let mut canvas = Canvas::new(1, 1);
        canvas.fill([0, 0, 1, 1], [0, 0, 0, 255]);
        canvas.fill([0, 0, 1, 1], [255, 255, 255, 128]);
        assert_eq!(canvas.pixels, [128, 128, 128, 255]);
        assert_eq!(clock(187.4), "3:07");
        assert_eq!(clock(3765.0), "1:02:45");
    }
}

#[cfg(test)]
mod thai_tests {
    use super::*;

    #[test]
    fn thai_signs_take_no_room_and_stand_apart() {
        let fonts = Fonts::load().expect("a font");
        for face in [Face::Regular, Face::Bold] {
            for size in [14.0, 20.0, 34.0] {
                let plain = fonts.width(face, size, "กน");
                assert!(plain > 0.0, "no Thai font");
                assert!((fonts.width(face, size, "กี่น้") - plain).abs() < 0.01);
                // A vowel over the letter and a tone over the vowel: none of their rows touch.
                let (letters, _) = fonts.laid_apart(face, size, "ที่");
                let feet: Vec<i32> = letters.iter().map(|(glyph, _, raised)| glyph.top + raised - glyph.height as i32).collect();
                let tops: Vec<i32> = letters.iter().map(|(glyph, _, raised)| glyph.top + raised).collect();
                assert!(feet[2] > tops[1] && feet[1] > 0, "{feet:?} {tops:?}");
            }
        }
        // Sara am: ring, then tone over the ring, then the long vowel.
        assert_eq!(fonts.laid_apart(Face::Regular, 20.0, "น้ำ").0.len(), 4);
        // Joined by Windows, a letter and its signs are one picture, as wide as the letter is.
        let (joined, wide) = fonts.laid(Face::Regular, 20.0, "น้ำที่ก");
        assert_eq!(joined.len(), 3);
        assert!((wide - fonts.laid_apart(Face::Regular, 20.0, "น้ำที่ก").1).abs() < 0.6, "{wide}");
        // What is cut never ends between a letter and its signs.
        let cut = fonts.fit(Face::Regular, 20.0, "ที่ที่ที่ที่ที่ที่ที่", 60.0);
        assert!(cut.trim_end_matches("...").ends_with('่'), "{cut}");
        assert!(fonts.width(Face::Regular, 20.0, "사랑") > 20.0);
    }

    /// A picture to look at: PHONERADIO_SHOT names the file.
    #[test]
    fn a_picture_of_thai() {
        let Ok(file) = std::env::var("PHONERADIO_SHOT") else { return };
        let fonts = Fonts::load().expect("a font");
        let mut canvas = Canvas::new(900, 470);
        canvas.fill([0, 0, 900, 470], [18, 18, 18, 255]);
        let mut y = 50.0;
        for (face, size, words) in [(Face::Bold, 34.0, "เพลย์ลิสต์ของฉัน ที่ชอบ น้ำ ปั๊ม กู่"), (Face::Regular, 24.0, "ป่าป้าปี่ปื้นฝั่งฟ้าฟื้น ผู้ใหญ่ ญาติ ฐาน กฎ"), (Face::Regular, 18.0, "ค้นหาเพลง ศิลปิน อัลบั้ม พอดแคสต์ ตั้งค่า เล่นทั้งหมด สุ่ม"), (Face::Bold, 18.0, "ร้อยบาร์ (Remix) - 1MILL • ไม่ได้ยินเหรอ สิ่งที่เธอทำ"), (Face::Regular, 15.0, "ซึ้ง จำได้ ต่ำ ค่ำ ช้ำ ย้ำ เข้มแข็ง เก็บ เป็น อักษรไทยตัวเล็ก"), (Face::Bold, 24.0, "LISA 사랑 (Love) ก๋วยเตี๋ยว")] {
            canvas.text(&fonts, face, size, 20.0, y, WHITE, words);
            y += 74.0;
        }
        let mut picture = RgbaImage::new(900, 470);
        picture.copy_from_slice(&canvas.pixels);
        picture.save(file).expect("saved");
    }
}
