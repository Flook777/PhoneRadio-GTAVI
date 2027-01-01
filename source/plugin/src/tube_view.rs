//! The mouse on the panel: what every part of the page is, and what a press on it means. The same for the game
//! and for the test window. A part of `screen`, which lays the page out.

use super::*;
use crate::browse::SEARCH;
use crate::search::CELLS;

/// PhoneRadio's pink.
pub(crate) const RED: Color = [255, 46, 136, 255];

/// A part of the page a press of the mouse means something on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zone {
    Kind(usize),
    Skip(bool),
    Pause,
    Louder(bool),
    /// Shuffle, repeat, and the words of songs.
    Chip(usize),
    /// The line of how far the song is.
    Line,
    Button(usize),
    Back,
    Song(usize),
    Check,
    CheckPage,
    Setting(usize),
    /// Where the words of the search stand.
    Field,
    Letter(usize),
    Found(usize),
    Card(usize),
}

/// Every part of the page as it stands, the ones on top first. `settings`: how many rows those have. `pad`: LB and
/// RB stand beside the kinds.
pub fn zones(fonts: &Fonts, browser: &Browser, library: &Library, settings: usize, pad: bool) -> Vec<([f32; 4], Zone)> {
    if browser.choosing.is_some() || browser.device.is_some() {
        return Vec::new();
    }
    let mut zones: Vec<([f32; 4], Zone)> = (0..crate::modes::CHIPS).map(|chip| (crate::modes::chip_rect(chip), Zone::Chip(chip))).collect();
    let [before, pause, next, quieter, louder] = controls_view::places();
    zones.extend([(before, Zone::Skip(false)), (pause, Zone::Pause), (next, Zone::Skip(true)), (quieter, Zone::Louder(false)), (louder, Zone::Louder(true))]);
    let [x, y, wide] = PROGRESS;
    zones.push(([x, y - 10.0, wide, 24.0], Zone::Line));
    // The kinds stand at the left whatever is opened at the right.
    zones.extend(browser.kinds.iter().map(|kind| (tab_rect(browser.kinds, *kind), Zone::Kind(*kind))));
    if let Some(detail) = &browser.detail {
        let count = library.get(&detail.source).rows.len();
        if count > 0 && detail.kind != Kind::Show {
            zones.extend([(button_rect(0), Zone::Button(0)), (button_rect(1), Zone::Button(1))]);
        }
        zones.push((back_rect(), Zone::Back));
        zones.extend((detail.first..count.min(detail.first + LIST_ROWS)).map(|row| (row_rect(row - detail.first), Zone::Song(row))));
        return zones;
    }
    if browser.check == At::Page {
        zones.push(([LEFT as f32, TAB_TOP as f32, (RIGHT - LEFT) as f32, (VIEW_BOTTOM - TAB_TOP) as f32], Zone::CheckPage));
        return zones;
    }
    match browser.tab {
        SETTINGS => {
            zones.push((check_view::chip_rect(fonts), Zone::Check));
            zones.extend((0..settings).map(|row| (setting_rect(row), Zone::Setting(row))));
        }
        SEARCH => {
            zones.push((search_view::field(), Zone::Field));
            zones.extend((0..CELLS).filter(|_| pad).map(|cell| (search_view::cell_rect(cell), Zone::Letter(cell))));
            let found = browser.search.found(library).0;
            zones.extend(found.places().into_iter().enumerate().map(|(at, (column, row))| (search_view::found_rect(column, row), Zone::Found(at))));
        }
        HOME => {
            let shelves = home(library);
            let count = shelves.iter().map(|shelf| shelf.cards.len()).sum::<usize>();
            let (on_shelf, on_slot) = shelf_of(&shelves, browser.at().min(count.saturating_sub(1)));
            let scroll = scrolled(&shelves, on_shelf);
            let (tops, mut first) = (shelf_tops(&shelves), 0);
            for (number, shelf) in shelves.iter().enumerate() {
                let top = GRID_TOP + tops[number] - scroll;
                let gone = if number == on_shelf { slid(shelf, on_slot) } else { 0 };
                let seen = if shelf.title.is_empty() { shelf.cards.len() } else { shelf.seen() };
                for slot in 0..seen.min(shelf.cards.len().saturating_sub(gone)) {
                    let [x, y, w, h] = home_rect(&shelves, number, slot, scroll);
                    // What thins out at the foot is pressed on the part that is seen.
                    let seen = (VIEW_BOTTOM as f32 - y).min(h);
                    if top >= GRID_TOP && seen > 30.0 {
                        zones.push(([x, y, w, seen], Zone::Card(first + gone + slot)));
                    }
                }
                first += shelf.cards.len();
            }
        }
        _ => {
            let (first, count) = (browser.first_row() * COLUMNS, browser.cards(library).len());
            zones.extend((first..count.min(first + GRID_ROWS * COLUMNS)).map(|card| (card_rect(card - first), Zone::Card(card))));
        }
    }
    zones
}

/// What is left to do for a press of the mouse, once the listener was brought to where it was.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pressed {
    Nothing,
    /// What the listener is on now is taken, as with the key that takes.
    Take,
    Skip(bool),
    Louder(bool),
    Pause,
    Chip(usize),
    /// The song goes on from there: how far along its line the mouse is, the caller knows.
    Seek,
}

/// The mouse pressed `zone`.
pub fn press(browser: &mut Browser, library: &Library, zone: Zone) -> Pressed {
    match zone {
        Zone::Skip(forward) => return Pressed::Skip(forward),
        Zone::Louder(up) => return Pressed::Louder(up),
        Zone::Pause => return Pressed::Pause,
        Zone::Chip(chip) => return Pressed::Chip(chip),
        Zone::Line => return Pressed::Seek,
        Zone::Kind(_) | Zone::Field => {
            let to = if let Zone::Kind(kind) = zone { kind } else { SEARCH };
            // The one in view is turned to as well: what is opened in it is closed.
            browser.detail = None;
            browser.on_now = false;
            for _ in 0..browser.kinds.len() {
                if browser.tab == to {
                    break;
                }
                crate::grid::turn(browser, library, true);
            }
            (browser.on_now, browser.chip, browser.check) = (false, None, At::Elsewhere);
            // On the letters straight away: whoever presses the field wants to type.
            browser.tabs = to != SEARCH;
            browser.search.in_results = false;
            return Pressed::Nothing;
        }
        Zone::Button(button) => {
            let Some(detail) = &mut browser.detail else {
                return Pressed::Nothing;
            };
            detail.button = Some(button);
        }
        Zone::Song(row) => {
            let Some(detail) = &mut browser.detail else {
                return Pressed::Nothing;
            };
            (detail.at, detail.button) = (row, None);
        }
        Zone::Back => {
            (browser.on_now, browser.chip) = (false, None);
            crate::grid::back(browser);
            return Pressed::Nothing;
        }
        Zone::Check => browser.check = At::Chip,
        Zone::CheckPage => {}
        Zone::Setting(row) => (browser.setting, browser.check) = (row, At::Elsewhere),
        Zone::Letter(cell) => browser.search.point_at(cell),
        Zone::Found(at) => (browser.search.in_results, browser.search.at) = (true, at),
        Zone::Card(card) => browser.point_at(card),
    }
    (browser.on_now, browser.tabs, browser.chip) = (false, false, None);
    Pressed::Take
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a row shows is what a press on it changes, by key and by mouse; and every part is reached by its middle.
    #[test]
    fn the_settings_shown_are_the_settings_changed() {
        let (rows, prefs) = (crate::prefs::TUBE_ROWS, crate::prefs::Prefs::first(true, 3.0));
        let account = crate::ytmusic::rows(true, "Enter");
        let lines = crate::screen::lines_of(&account, &prefs, &rows);
        assert_eq!(lines.len(), account.len() + rows.len());
        for (at, row) in rows.iter().enumerate() {
            assert_eq!(lines[account.len() + at].title, prefs.rows()[*row].title);
            let mut changed = prefs;
            changed.step(*row);
            assert_ne!(crate::screen::lines_of(&account, &changed, &rows)[account.len() + at].value, lines[account.len() + at].value, "{}", lines[account.len() + at].title);
        }
        assert!(lines[account.len()].title.contains("Language") && !lines.iter().any(|line| line.title == "Music from"));
        let fonts = Fonts::load().expect("a font");
        for tab in [SETTINGS, SEARCH, HOME] {
            let mut browser = Browser::on(tab, lines.len());
            browser.enter();
            let zones = zones(&fonts, &browser, &Library::none(), lines.len(), false);
            for (area, zone) in &zones {
                let middle = [area[0] + area[2] / 2.0, area[1] + area[3] / 2.0];
                let hit = zones.iter().find(|(area, _)| middle[0] >= area[0] && middle[0] < area[0] + area[2] && middle[1] >= area[1] && middle[1] < area[1] + area[3]);
                assert_eq!(hit.map(|(_, zone)| zone), Some(zone));
                assert!(area[0] >= 0.0 && area[0] + area[2] <= PANEL[0] as f32 && area[1] + area[3] <= PANEL[1] as f32, "{zone:?} {area:?}");
            }
            assert!(zones.iter().filter(|(_, zone)| matches!(zone, Zone::Kind(_))).count() == browser.kinds.len());
        }
    }
}
