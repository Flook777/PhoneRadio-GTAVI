//! The panel's own words in the listener's language: English as they are written in the code, or Thai. Only what
//! is ours is looked up here; names of songs, artists and playlists are shown as they come.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static THAI: AtomicBool = AtomicBool::new(false);

pub fn set_thai(on: bool) {
    THAI.store(on, Ordering::Relaxed);
}

pub fn thai() -> bool {
    THAI.load(Ordering::Relaxed)
}

/// One of our own labels, as the listener reads it.
pub fn say(text: &str) -> Cow<'_, str> {
    if thai() { in_thai(text).map_or(Cow::Borrowed(text), Cow::Owned) } else { Cow::Borrowed(text) }
}

/// The same for a place that shows names too: a song called "Home" stays "Home", so only whole sentences count.
pub fn say_sentence(text: &str) -> Cow<'_, str> {
    if text.split(' ').count() >= 3 { say(text) } else { Cow::Borrowed(text) }
}

fn in_thai(text: &str) -> Option<String> {
    static TABLE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let table = TABLE.get_or_init(|| WORDS.iter().copied().collect());
    if let Some(said) = table.get(text) {
        return Some((*said).to_string());
    }
    // "36 hits • 1 h 43 min": how many there are, and how long that is.
    if let Some((count, long)) = text.split_once(" \u{2022} ")
        && count.starts_with(|first: char| first.is_ascii_digit())
        && let Some(count) = in_thai(count)
    {
        return Some(format!("{count} \u{2022} {}", long.replace(" minutes", " นาที").replace(" h ", " ชม. ").replace(" min", " นาที")));
    }
    if let Some((count, kind)) = text.split_once(' ')
        && count.chars().all(|letter| letter.is_ascii_digit())
        && let Some(kind) = table.get(format!("# {kind}").as_str())
    {
        return Some(format!("{count} {kind}"));
    }
    if let Some(rest) = text.strip_prefix("Hold Backspace to close from anywhere.") {
        let seconds: String = rest.chars().filter(char::is_ascii_digit).collect();
        return Some(if seconds.is_empty() { "กด Backspace ค้างเพื่อปิด".to_string() } else { format!("กด Backspace ค้างเพื่อปิด ไม่กดอะไร {seconds} วินาทีก็ปิดเอง") });
    }
    if let Some(address) = text.strip_prefix("On your phone open  ") {
        return Some(format!("เปิดในมือถือ  {address}"));
    }
    if let Some(volume) = text.strip_prefix("Volume ") {
        return Some(format!("เสียง {volume}"));
    }
    // Sentences that name the button which takes: "Enter" on the keyboard, "A" or a sign of its own on a pad.
    ["Enter", "A", "Cross"].iter().find_map(|key| {
        let asked = text.split(' ').map(|word| if word == *key { "{}" } else { word }).collect::<Vec<_>>().join(" ");
        (asked != text).then(|| table.get(asked.as_str()).map(|said| said.replace("{}", key)))?
    })
}

const WORDS: &[(&str, &str)] = &[
    ("Home", "หน้าแรก"), ("Playlists", "เพลย์ลิสต์"), ("Podcasts", "พอดแคสต์"), ("Albums", "อัลบั้ม"), ("Settings", "ตั้งค่า"), ("Search", "ค้นหา"), ("Songs", "เพลง"),
    ("Playlist", "เพลย์ลิสต์"), ("Album", "อัลบั้ม"), ("Podcast", "พอดแคสต์"), ("Artist", "ศิลปิน"),
    ("# song", "เพลง"), ("# songs", "เพลง"), ("# episode", "ตอน"), ("# episodes", "ตอน"),
    ("Listen again", "ฟังอีกครั้ง"), ("Recents", "เพิ่งฟัง"), ("Jump back in", "ฟังต่อจากเดิม"), ("Your playlists", "เพลย์ลิสต์ของคุณ"), ("Your albums", "อัลบั้มของคุณ"), ("Your podcasts", "พอดแคสต์ของคุณ"), ("Your shows", "รายการของคุณ"),
    ("More playlists", "เพลย์ลิสต์อื่นๆ"), ("Even more playlists", "เพลย์ลิสต์เพิ่มเติม"), ("More of your playlists", "เพลย์ลิสต์ของคุณเพิ่มเติม"), ("Playlists for you", "เพลย์ลิสต์แนะนำ"), ("New albums", "อัลบั้มใหม่"), ("Your favourite artists", "ศิลปินที่คุณชอบ"),
    ("Play", "เล่น"), ("Pause", "หยุด"), ("Pause / play", "หยุด / เล่น"), ("Shuffle", "สุ่ม"), ("Shuffle on", "สุ่มอยู่"), ("Repeat", "เล่นซ้ำ"), ("Repeat all", "ซ้ำทั้งหมด"), ("Repeat one", "ซ้ำเพลงเดียว"), ("Repeat off", "ไม่เล่นซ้ำ"), ("Devices", "อุปกรณ์"),
    ("Next", "ถัดไป"), ("Next up", "เพลงถัดไป"), ("Next song", "เพลงถัดไป"), ("Next episode", "ตอนถัดไป"), ("Track", "เปลี่ยนเพลง"), ("Volume", "เสียง"), ("Move", "เลื่อน"), ("Select", "เลือก"), ("Back", "ย้อนกลับ"), ("Close", "ปิด"), ("Open", "เปิด"), ("Done", "เสร็จ"), ("Change", "เปลี่ยน"), ("Choose", "เลือก"), ("Hold", "กดค้าง"), ("Queue", "เข้าคิว"), ("Add to queue", "เพิ่มเข้าคิว"), ("Browse", "เลือกเพลง"), ("Letters", "แป้นพิมพ์"), ("Delete", "ลบ"), ("Up / down", "ขึ้น / ลง"), ("Music", "Music"),
    ("Back to the radio", "กลับไปที่วิทยุ"), ("Everything else is inside", "อย่างอื่นอยู่ข้างใน"), ("Now playing", "กำลังเล่น"), ("Paused", "หยุดอยู่"), ("Nothing is playing", "ยังไม่ได้เล่นเพลง"), ("Previous", "ก่อนหน้า"), ("Previous song", "เพลงก่อนหน้า"), ("This is the first song", "เพลงนี้เป็นเพลงแรก"), ("This is the last song", "เพลงนี้เป็นเพลงสุดท้าย"), ("Open the panel", "เปิดแผง"), ("Drag to move, or Home", "ลากย้ายได้ หรือกด Home"), ("Hold Backspace to close", "กด Backspace ค้างเพื่อปิด"), ("Starting: an advert may come first", "กำลังเริ่ม อาจมีโฆษณาก่อน"), ("Pick something on the right", "เลือกเพลงทางขวา"),
    ("Keep Left held and press the right stick to go in. Let go of Left and this goes away.", "กดซ้ายค้างไว้ แล้วกดก้านขวาเพื่อเข้า ปล่อยซ้ายแล้วแผงจะหายไป"),
    ("Press the Down arrow to go in. Let go of the Left arrow and this goes away.", "กดลูกศรลงเพื่อเข้า ปล่อยลูกศรซ้ายแล้วแผงจะหายไป"),
    ("Let go of D-pad Left to close.", "ปล่อยปุ่มซ้ายเพื่อปิด"),
    ("Loading...", "กำลังโหลด..."), ("Searching...", "กำลังค้นหา..."), ("Nothing here yet", "ยังไม่มีอะไรตรงนี้"), ("Nothing in here", "ในนี้ว่าง"), ("Nothing in here can be played", "ในนี้ไม่มีอะไรเล่นได้"), ("What is in this one did not come", "โหลดรายการนี้ไม่ได้"), ("YouTube Music did not answer: look at your connection", "YouTube Music ไม่ตอบ เช็กเน็ตดู"),
    ("Search songs, albums, artists, podcasts", "ค้นหาเพลง อัลบั้ม ศิลปิน พอดแคสต์"), ("What do you want to play?", "อยากฟังอะไร"), ("Search for music", "ค้นหาเพลง"), ("No answer", "ไม่มีคำตอบ"), ("Nothing found", "ไม่เจออะไร"), ("Pick letters above: songs, albums, playlists and podcasts appear here as you type.", "เลือกตัวอักษรด้านบน ผลค้นหาจะขึ้นตรงนี้"), ("Change the words to ask again.", "เปลี่ยนคำแล้วลองใหม่"),
    ("Where does your music come from?", "จะฟังเพลงจากไหน"), ("You can change it any time in Settings, under Music from.", "เปลี่ยนทีหลังได้ใน ตั้งค่า > แหล่งเพลง"), ("Connect", "เชื่อมต่อ"), ("Use free", "ใช้แบบฟรี"),
    ("Your library, playlists and search in the game.", "คลังเพลง เพลย์ลิสต์ และค้นหาในเกม"), ("Needs Premium. No Spotify app has to be open.", "ต้องมี Premium ไม่ต้องเปิดแอป Spotify"), ("Ready-made playlists, and your own by their link.", "เพลย์ลิสต์สำเร็จรูป หรือใส่ลิงก์ของคุณเอง"), ("No Premium: you sign in once. Ads may play.", "ไม่ต้องมี Premium ล็อกอินครั้งเดียว อาจมีโฆษณา"), ("Your own playlists and liked songs, no ads.", "เพลย์ลิสต์และเพลงที่ชอบของคุณ"), ("You sign in to YouTube once.", "ล็อกอิน YouTube ครั้งเดียว"), ("Search and play anything, right away.", "ค้นหาแล้วเล่นได้ทันที"), ("No account. YouTube's ads may play.", "ไม่ต้องมีบัญชี อาจมีโฆษณา YouTube"),
    ("Is it working?", "ใช้งานได้ไหม?"),
    ("Subtitles", "เนื้อเพลงและซับ"), ("Podcasts and songs", "พอดแคสต์และเพลง"), ("Off", "ปิด"), ("On", "เปิด"), ("Volume boost", "เร่งเสียง"), ("Panel", "แผง"), ("Colour", "สี"), ("Closes by itself", "ปิดเอง"), ("Until closed", "จนกว่าจะปิด"), ("Music from", "แหล่งเพลง"), ("CPU and RAM", "CPU และแรม"), ("Driving widget", "การ์ดเพลงตอนขับ"),
    ("Green", "เขียว"), ("Blue", "ฟ้า"), ("Pink", "ชมพู"), ("Orange", "ส้ม"), ("Gold", "ทอง"), ("White", "ขาว"), ("Lowest", "ต่ำสุด"), ("Low", "ต่ำ"), ("Quick to resume", "เล่นต่อไว"),
    ("Podcast episodes you have a subtitle file for. With songs: their lyrics in time, asked of lrclib.net by title and artist.", "เปิดกับเพลง: เนื้อเพลงวิ่งตามจังหวะ หาจาก lrclib.net ด้วยชื่อเพลงกับศิลปิน"),
    ("Makes the music louder beside the game's own stations.", "ทำให้เพลงดังขึ้นเทียบกับช่องของเกม"), ("How much of the game shows through this panel.", "แผงโปร่งแค่ไหน"), ("The colour of what is chosen, playing or switched on.", "สีของสิ่งที่เลือก กำลังเล่น หรือเปิดอยู่"),
    ("With a keyboard: how long this panel stays without a press. On a controller it stays while you hold Left.", "คีย์บอร์ด: แผงอยู่นานแค่ไหนถ้าไม่กดอะไร จอย: อยู่ตราบที่กดซ้ายค้าง"),
    ("Spotify or YouTube, with Premium or free: opens the four to choose from.", "Spotify หรือ YouTube แบบ Premium หรือฟรี"), ("Shows the song above the map while you drive on this station.", "โชว์เพลงเหนือแผนที่ตอนขับรถฟังช่องนี้"),
    ("The words of this panel: English or Thai. Names of songs stay as they are.", "ภาษาของแผง อังกฤษหรือไทย ชื่อเพลงแสดงตามเดิม"),
    ("Closes the player after 15 s of pause; a song then takes some seconds to start.", "ปิดตัวเล่นหลังหยุด 15 วินาที เริ่มเพลงใหม่จะรอสักครู่"),
    ("Closes the player after 90 s of pause.", "ปิดตัวเล่นหลังหยุด 90 วินาที"),
    ("Keeps the player for 10 minutes of pause; it holds more memory.", "เปิดตัวเล่นค้างไว้ 10 นาทีหลังหยุด เล่นต่อไวสุด"),
    ("Solid", "ทึบ"),
    ("Glass", "กระจก"),
    ("Clear", "ใส"),
    ("Artists", "ศิลปิน"), ("# hit", "เพลงฮิต"), ("# hits", "เพลงฮิต"),
    ("Good morning", "สวัสดีตอนเช้า"), ("Good afternoon", "สวัสดีตอนบ่าย"), ("Good evening", "สวัสดีตอนเย็น"), ("Good night", "ดึกแล้วนะ"), ("PhoneRadio", "PhoneRadio"),
    ("Tinted", "เข้ม"), ("results", "รายการ"), ("No answer: change the words to ask again", "ไม่มีคำตอบ เปลี่ยนคำแล้วลองใหม่"), ("Pick letters: songs, albums, playlists and podcasts appear here", "พิมพ์ชื่อเพลง ศิลปิน หรืออัลบั้มได้เลย ผลจะขึ้นตรงนี้"), ("5 s", "5 วิ"), ("10 s", "10 วิ"), ("20 s", "20 วิ"),
    ("+ Add playlist", "+ เพิ่มเพลย์ลิสต์"), ("Copy its link first", "ก๊อปลิงก์มาก่อน"), ("Lyrics", "เนื้อเพลง"), ("Lyrics: on", "เปิดเนื้อเพลงแล้ว"), ("Lyrics: off", "ปิดเนื้อเพลงแล้ว"), ("PLAYLIST", "เพลย์ลิสต์"), ("ALBUM", "อัลบั้ม"), ("PODCAST", "พอดแคสต์"), ("ARTIST", "ศิลปิน"), ("Nothing queued", "ยังไม่มีเพลงในคิว"), ("Type a song, an artist or an album: what is found appears here.", "พิมพ์ชื่อเพลง ศิลปิน หรืออัลบั้ม ผลจะขึ้นตรงนี้"), ("What is in this one is not listed. Play still starts it.", "โหลดรายการนี้ไม่ได้ แต่กดเล่นได้"), ("Nothing saved here yet", "ยังไม่ได้บันทึกอะไรไว้"),
    ("UP NEXT", "เพลงถัดไป"), ("Nothing is playing: pick something above", "ยังไม่ได้เล่นเพลง เลือกด้านบนได้เลย"),
    ("YouTube Music account", "บัญชี YouTube Music"), ("Signed in", "ล็อกอินแล้ว"), ("Not signed in", "ยังไม่ล็อกอิน"), ("Ready", "พร้อม"),
    ("Your own playlists, albums and liked songs are shown. {} opens the window to sign in again.", "แสดงเพลย์ลิสต์ อัลบั้ม และเพลงที่ชอบของคุณ กด {} เพื่อล็อกอินใหม่"),
    ("You can play everything without. For your own playlists: {} opens a window to sign in, once.", "ไม่ล็อกอินก็ฟังได้ ถ้าอยากเห็นเพลย์ลิสต์ตัวเอง กด {} เพื่อล็อกอินครั้งเดียว"),
    ("Phone remote", "รีโมตมือถือ"), ("Phone remote: On", "เปิดรีโมตมือถือแล้ว"), ("Phone remote: Off", "ปิดรีโมตมือถือแล้ว"), ("Pick songs from a phone on the same Wi-Fi. {} switches it on.", "เลือกเพลงจากมือถือที่ต่อ Wi-Fi เดียวกัน กด {} เพื่อเปิด"),
    ("Sign in in the window that opens, then come back to the game", "ล็อกอินในหน้าต่างที่เปิด เสร็จแล้วกลับมาที่เกมได้เลย"), ("Fetching your music...", "กำลังโหลดเพลงของคุณ..."), ("Fetching your music again. Press once more to sign in anew", "กำลังโหลดเพลงใหม่ กดอีกทีถ้าจะล็อกอินใหม่"), ("This list comes when no song plays", "รายการนี้โหลดได้ตอนไม่ได้เล่นเพลง"), ("Open it and hold on a song to queue that one", "เปิดเข้าไป แล้วกดค้างที่เพลงเพื่อเข้าคิว"), ("Adding the playlist...", "กำลังเพิ่มเพลย์ลิสต์..."), ("That playlist is here already", "มีเพลย์ลิสต์นี้แล้ว"), ("That playlist does not exist, or it is private", "ไม่มีเพลย์ลิสต์นี้ หรือตั้งเป็นส่วนตัว"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_words_are_found_and_names_are_left_alone() {
        assert_eq!(in_thai("Settings").as_deref(), Some("ตั้งค่า"));
        assert_eq!(in_thai("12 songs").as_deref(), Some("12 เพลง"));
        assert_eq!(in_thai("36 hits \u{2022} 1 h 43 min").as_deref(), Some("36 เพลงฮิต \u{2022} 1 ชม. 43 นาที"));
        assert_eq!(in_thai("Volume 70").as_deref(), Some("เสียง 70"));
        for row in crate::ytmusic::rows(false, "Enter").iter().chain(&crate::ytmusic::rows(true, "A")) {
            assert!(in_thai(&row.about).is_some(), "{}", row.about);
        }
        for (what, row) in crate::prefs::Prefs::first(true, 1.0).rows().iter().enumerate() {
            assert!(row.title.contains('/') || in_thai(row.title).is_some() && in_thai(row.about).is_some() || row.title == "Volume boost", "{what} {} {}", row.title, row.about);
        }
        assert_eq!(in_thai("A Song of Mine"), None);
        assert_eq!(WORDS.iter().map(|(english, _)| english).collect::<std::collections::HashSet<_>>().len(), WORDS.len());
    }
}
