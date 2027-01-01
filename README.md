# PhoneRadio for GTA VI (PC)

**English** | [ภาษาไทย](README.th.md)

YouTube Music on the car radio of GTA VI, picked and played inside the game. Version 0.7.0 beta.

> **Built on [AuxVI](https://github.com/MenfaMAN/auxvi) 0.10.5 by [MenfaMAN](https://github.com/MenfaMAN)** (AGPL-3.0). The station on the radio, the panel drawn by the game and the sound in the car come from AuxVI. Thank you! PhoneRadio is a changed version of it, not made or endorsed by AuxVI: please report its problems here, not there.

## What it does

- One new station on the radio wheel. The game's own stations stay.
- The music plays from the car and gets quieter as you walk away.
- Home, search, playlists, albums and podcasts in a panel drawn by the game, for mouse, keyboard and controller.
- Your own playlists when you sign in to YouTube. Signing in is optional.
- Open the radio: this song, the one before, the next one and the playlist.
- A card over the map while you drive, and the song's words at the foot of the screen (some songs have none).
- English and Thai. Painted for your screen's size, from 720p to 4K.
- Your phone as a remote control, off by default.

## What it looks like

**The card over the map while driving, in the game**

![The card over the map while driving, in the game](docs/images/driving.webp)

**Home**

![Home](docs/images/home.png)

**A playlist**

![A playlist](docs/images/playlist.png)

**Search, here in Thai**

![Search, here in Thai](docs/images/search.png)

**The radio menu: this song, the one before and the next (drawn with example songs, so without covers)**

![The radio menu: this song, the one before and the next (drawn with example songs, so without covers)](docs/images/radio-menu.png)

The panel pictures are from its test window, in Thai.

## What you need

- GTA VI on PC, build 1.0.2.1, single player
- A game runner with VISE turned on
- Windows 11

Played on Tequila 1.1.0 (Native mode) at 1920 x 1080. Other runners, Classic mode, other screen sizes and controllers have not been tried in the game.

## Install

Close the game and its launcher, and back up your saves first.

1. **Coming from 0.6 or older?** Use **REMOVE** in the launcher, then delete `plugins\phone_station.asi` if it is still there. Do not run PhoneRadio together with AuxVI or another custom radio mod.
2. Download [`PhoneRadio-GTAVI-v0.7.0-beta.zip`](download/PhoneRadio-GTAVI-v0.7.0-beta.zip) and extract it.
3. Copy `phone_radio.asi` and the folder `PhoneRadio` into the `plugins` folder of the mode you use:
   - Native: `tequila-win64\native\plugins`
   - Classic: `tequila-win64\plugins`
   - Other runners: the `plugins` folder next to `vise_core.dll`
4. Start the game. The player opens and closes with it.

## Use

Get in a car and turn the radio to the pink PhoneRadio station. Then press **Delete**.

| Key | Action |
|---|---|
| Delete | Open or close the panel |
| Q or Left arrow, held | The radio menu, with what plays now |
| Page Down / Page Up | Next / previous song |
| \ | Pause or play |
| = / - | Louder / quieter |
| Home | Move the open panel up or down |

- **Move the panel:** hold an empty part of it with the mouse and drag. It remembers the place.
- **Thai:** Settings > `Language / ภาษา`.
- **Sign in:** Settings > YouTube Music account. You sign in on Google's own page.
- **Without signing in, or without Premium, you may hear ads.**
- **Other keys:** edit `plugins\phone_radio.ini` while the game is closed.
- **Phone remote:** Settings > Phone remote, then open the address on a phone on the same Wi-Fi. Anyone with that address can control your music, so do not share it.

## Problems

- **No station:** check that VISE is on and the game is build 1.0.2.1.
- **The station is there but nothing plays:** the folder `PhoneRadio` is missing beside `phone_radio.asi`.
- **The game crashes at start:** delete `plugins\phone_radio.asi`.
- **Report a problem:** attach `vise.log` from the folder of the game runner. Read it first: it holds the names of the songs you played.

To remove it, delete `phone_radio.asi`, `phone_radio.ini` and the folders `PhoneRadio` and `phone_radio` from `plugins`. Your sign-in is in `%LOCALAPPDATA%\PhoneRadio`: delete it too, and never send that folder to anyone.

## Safety

- The files are not digitally signed, so Windows may warn you. The source is in [`source`](source).
- It contacts YouTube and Google, and lrclib.net (song title, artist and length, to find the words).
- While the panel is open, the mouse works the panel and not the game.
- Checksums are in [`SHA256.txt`](SHA256.txt).

## Build

See [`source/BUILD.md`](source/BUILD.md).

## Credits

- **[AuxVI](https://github.com/MenfaMAN/auxvi) by [MenfaMAN](https://github.com/MenfaMAN)**: the mod this one is built on.
- **VISE** by letilav0: what lets mods run in the game.
- **[LRCLIB](https://lrclib.net)** and its community: the words of the songs.
- **Microsoft WebView2**, inside the player: see [`THIRD-PARTY.txt`](THIRD-PARTY.txt).
- PhoneRadio is made by Flook777 with help from Claude.

Not affiliated with Rockstar Games, Google or YouTube. It may break those services' terms. Use it at your own risk.

## License

[GNU Affero General Public License v3.0](LICENSE). AuxVI: Copyright MenfaMAN. Changes: Copyright (C) 2027 Flook777. You may use, change and share it; if you share a changed version, share its source under the same license. No warranty.
