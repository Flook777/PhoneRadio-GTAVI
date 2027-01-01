//! A Thai letter with the signs over and under it, joined the way Windows joins them (Leelawadee UI through
//! GDI+), as one picture. fontdue draws letters one by one and knows nothing of where a sign belongs.

use std::sync::OnceLock;

use windows::Win32::Graphics::GdiPlus::*;
use windows::core::w;

/// Drawn this many times larger, then made small: smoother than GDI+ alone.
const FINE: usize = 4;

pub struct Joined {
    pub width: usize,
    pub height: usize,
    /// From the pen to the picture's left edge.
    pub left: i32,
    /// From the baseline up to its top.
    pub top: i32,
    pub coverage: Vec<u8>,
}

/// Where the words of a song are on the screen of 1920 x 1080: across its foot, as in our first version.
pub const WORDS_AT: [f32; 4] = [285.0, 984.0, 1350.0, 90.0];

/// A line of a song as our first version wrote it: large, white, with a dark edge around every letter, in the
/// middle and as low as it goes; a long one takes two rows. Its width, its height and its pixels (RGBA), as large as
/// `WORDS_AT` is on a screen of which one of its pixels takes `sharp`.
pub fn sung(text: &str, sharp: f32) -> Option<(u32, u32, Vec<u8>)> {
    if !started() {
        return None;
    }
    let (wide, tall) = ((WORDS_AT[2] * sharp).round() as usize, (WORDS_AT[3] * sharp).round() as usize);
    let letters: Vec<u16> = text.encode_utf16().collect();
    let mut pixels = vec![0u8; wide * tall * 4];
    // SAFETY: as in `joined`.
    let drawn = unsafe {
        let mut family = std::ptr::null_mut();
        if GdipCreateFontFamilyFromName(w!("Leelawadee UI"), std::ptr::null_mut(), &mut family).0 != 0 {
            return None;
        }
        let (mut path, mut format, mut bitmap, mut graphics, mut brush, mut pen) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let room = RectF { X: 0.0, Y: 0.0, Width: wide as f32, Height: tall as f32 - 4.0 * sharp };
        let done = GdipCreatePath(FillMode(0), &mut path).0 == 0
            && GdipCreateStringFormat(0, 0, &mut format).0 == 0
            && GdipSetStringFormatAlign(format, StringAlignmentCenter).0 == 0
            && GdipSetStringFormatLineAlign(format, StringAlignmentFar).0 == 0
            && GdipSetStringFormatTrimming(format, StringTrimmingEllipsisWord).0 == 0
            && GdipAddPathString(path, windows::core::PCWSTR(letters.as_ptr()), letters.len() as i32, family, 1, 23.0 * sharp, &room, format).0 == 0
            && GdipCreateBitmapFromScan0(wide as i32, tall as i32, (wide * 4) as i32, 0x0026_200A, Some(pixels.as_mut_ptr()), &mut bitmap).0 == 0
            && GdipGetImageGraphicsContext(bitmap.cast(), &mut graphics).0 == 0
            && GdipSetSmoothingMode(graphics, SmoothingMode(4)).0 == 0
            && GdipCreatePen1(0xD700_0000, 4.0 * sharp, UnitWorld, &mut pen).0 == 0
            && GdipSetPenLineJoin(pen, LineJoinRound).0 == 0
            && GdipCreateSolidFill(0xFFFF_FFFF, &mut brush).0 == 0
            && GdipDrawPath(graphics, pen, path).0 == 0
            && GdipFillPath(graphics, brush.cast(), path).0 == 0
            && GdipFlush(graphics, FlushIntention(1)).0 == 0;
        if !pen.is_null() { GdipDeletePen(pen); }
        if !brush.is_null() { GdipDeleteBrush(brush.cast()); }
        if !graphics.is_null() { GdipDeleteGraphics(graphics); }
        if !bitmap.is_null() { GdipDisposeImage(bitmap.cast()); }
        if !format.is_null() { GdipDeleteStringFormat(format); }
        if !path.is_null() { GdipDeletePath(path); }
        GdipDeleteFontFamily(family);
        done
    };
    if !drawn {
        return None;
    }
    // GDI+ has blue first.
    pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
    Some((wide as u32, tall as u32, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_has_letters_as_wide_as_they_are_tall() {
        let fonts = crate::paint::Fonts::load().expect("a font");
        let wide = fonts.width(crate::paint::Face::Bold, 20.0, "アイドル夜");
        assert!((wide - 100.0).abs() < 0.5, "{wide}");
        assert!(eastern('夜', true, 20.0).is_some_and(|drawn| drawn.width > 10 && drawn.height > 10));
    }

    #[test]
    fn a_line_of_a_song_is_white_with_a_dark_edge_and_a_long_one_takes_two_rows() {
        let wide = WORDS_AT[2] as usize;
        let rows = |pixels: &[u8]| pixels.chunks(wide * 4).filter(|row| row.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0)).count();
        let (short, long) = (sung("เนื้อเพลงทดสอบ ที่นี่ น้ำ ปั๊ม กู่", 1.0).unwrap().2, sung(&"ไม่ได้ยินเหรอ สิ่งที่เธอทำ ".repeat(8), 1.0).unwrap().2);
        assert_eq!(sung("ก", 2.0).map(|(wide, tall, pixels)| (wide, tall, pixels.len())), Some((2700, 180, 2700 * 180 * 4)));
        assert!(short.as_chunks::<4>().0.contains(&[255; 4]) && short.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0 && pixel[3] > 200));
        assert!(rows(&short) > 15 && rows(&long) > rows(&short) + 15, "{} {}", rows(&short), rows(&long));
        // To look at: PHONERADIO_SHOT names the folder.
        if let std::result::Result::Ok(folder) = std::env::var("PHONERADIO_SHOT") {
            for (name, line) in [("words1", short), ("words2", long)] {
                let mut screen = image::RgbaImage::from_pixel(1920, 1080, image::Rgba([92, 120, 128, 255]));
                let line = image::RgbaImage::from_raw(WORDS_AT[2] as u32, WORDS_AT[3] as u32, line).unwrap();
                image::imageops::overlay(&mut screen, &line, WORDS_AT[0] as i64, WORDS_AT[1] as i64);
                image::imageops::crop_imm(&screen, 0, 680, 1920, 400).to_image().save(format!("{folder}/{name}.png")).unwrap();
            }
        }
    }
}

fn started() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
        let mut token = 0usize;
        // SAFETY: both are ours and outlive the call. GDI+ stays until the game ends.
        unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()).0 == 0 }
    })
}

/// `text` (a letter and its signs) at `size`; None when this PC cannot.
pub fn joined(text: &str, bold: bool, size: f32) -> Option<Joined> {
    shaped(w!("Leelawadee UI"), text, bold, size)
}

/// A Japanese or Chinese letter: none of the fonts read here has them, and theirs are too large to be read for a few.
pub fn eastern(letter: char, bold: bool, size: f32) -> Option<Joined> {
    let text = letter.to_string();
    [w!("Yu Gothic UI"), w!("Microsoft YaHei UI"), w!("Malgun Gothic")].into_iter().find_map(|family| shaped(family, &text, bold, size))
}

/// Whether `letter` is one of those: all as wide as they are tall.
pub fn is_eastern(letter: char) -> bool {
    matches!(letter, '\u{3001}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{FF01}'..='\u{FF60}')
}

fn shaped(family_name: windows::core::PCWSTR, text: &str, bold: bool, size: f32) -> Option<Joined> {
    if !started() {
        return None;
    }
    let side = size.ceil() as usize;
    // Room around the letter: signs reach out of it on every side.
    let (width, height, pad) = (side * 3, side * 3, side);
    let (wide, tall) = (width * FINE, height * FINE);
    let style = i32::from(bold);
    let letters: Vec<u16> = text.encode_utf16().collect();
    let mut pixels = vec![0u8; wide * tall * 4];
    // SAFETY: every object made here is used only while it lives and is let go at the end; `pixels` outlives the bitmap.
    let drawn = unsafe {
        let mut family = std::ptr::null_mut();
        if GdipCreateFontFamilyFromName(family_name, std::ptr::null_mut(), &mut family).0 != 0 {
            return None;
        }
        let (mut em, mut ascent) = (0u16, 0u16);
        GdipGetEmHeight(family, style, &mut em);
        GdipGetCellAscent(family, style, &mut ascent);
        let (mut path, mut format, mut bitmap, mut graphics, mut brush) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let large = size * FINE as f32;
        let at = RectF { X: (pad * FINE) as f32, Y: (pad * 2 * FINE) as f32 - large * f32::from(ascent) / f32::from(em.max(1)), Width: 0.0, Height: 0.0 };
        let done = GdipCreatePath(FillMode(1), &mut path).0 == 0
            && GdipStringFormatGetGenericTypographic(&mut format).0 == 0
            && GdipAddPathString(path, windows::core::PCWSTR(letters.as_ptr()), letters.len() as i32, family, style, large, &at, format).0 == 0
            && GdipCreateBitmapFromScan0(wide as i32, tall as i32, (wide * 4) as i32, 0x0026_200A, Some(pixels.as_mut_ptr()), &mut bitmap).0 == 0
            && GdipGetImageGraphicsContext(bitmap.cast(), &mut graphics).0 == 0
            && GdipSetSmoothingMode(graphics, SmoothingMode(4)).0 == 0
            && GdipCreateSolidFill(0xFFFF_FFFF, &mut brush).0 == 0
            && GdipFillPath(graphics, brush.cast(), path).0 == 0
            && GdipFlush(graphics, FlushIntention(1)).0 == 0;
        if !brush.is_null() { GdipDeleteBrush(brush.cast()); }
        if !graphics.is_null() { GdipDeleteGraphics(graphics); }
        if !bitmap.is_null() { GdipDisposeImage(bitmap.cast()); }
        if !path.is_null() { GdipDeletePath(path); }
        GdipDeleteFontFamily(family);
        done
    };
    if !drawn {
        return None;
    }
    let small: Vec<u8> = (0..width * height)
        .map(|at| {
            let (x, y) = (at % width * FINE, at / width * FINE);
            let sum: u32 = (0..FINE * FINE).map(|part| u32::from(pixels[((y + part / FINE) * wide + x + part % FINE) * 4 + 3])).sum();
            (sum / (FINE * FINE) as u32) as u8
        })
        .collect();
    // Only the part with anything in it is kept.
    let rows: Vec<usize> = (0..height).filter(|y| small[y * width..(y + 1) * width].iter().any(|value| *value > 0)).collect();
    let columns: Vec<usize> = (0..width).filter(|x| (0..height).any(|y| small[y * width + x] > 0)).collect();
    let (top, foot) = (*rows.first()?, *rows.last()?);
    let (left, right) = (*columns.first()?, *columns.last()?);
    let coverage = (top..=foot).flat_map(|y| small[y * width + left..=y * width + right].iter().copied()).collect();
    Some(Joined { width: right - left + 1, height: foot - top + 1, left: left as i32 - pad as i32, top: (pad * 2) as i32 - top as i32, coverage })
}
