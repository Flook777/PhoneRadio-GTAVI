# PhoneRadio for GTA VI (PC)

**English** | [ภาษาไทย](README.th.md)

Plays YouTube Music through the car radio in GTA VI on PC. Version 0.6 beta. The mod itself is in English and Thai.

> **Credit:** inspired by [AuxVI](https://github.com/MenfaMAN/auxvi) by [MenfaMAN](https://github.com/MenfaMAN), the mod that puts Spotify in GTA VI's radio. Thank you!

## What it does

- Adds one new station at the end of the radio wheel. All of the game's own stations stay.
- Search for songs, playlists, albums and artists inside the game.
- Shows the song, cover and lyrics on screen (some songs have no lyrics).
- Music gets quieter as you walk away from the car.
- Optional playlists for police chases and for night.
- Optional remote control from your phone, off by default.

## What you need

- GTA VI PC, build 1.0.2.1, single player
- A game runner with VISE turned on
- Windows 11

Earlier versions were played on Tequila 1.1.0 (Native mode) with VISE 1.2.0. **Version 0.6 has only been tested outside the game so far.** Classic mode and other runners are untested.

## Install

Close the game and back up your saves first.

1. Download [`PhoneRadio-GTAVI-v0.6-beta.zip`](download/PhoneRadio-GTAVI-v0.6-beta.zip) and extract it.
2. In the launcher: **MODS > INSTALL MOD**, choose `1-INSTALL-MOD.zip`. It must say **Enabled**. Close the launcher.
3. Copy the `PhoneRadio` folder from `2-COPY-THIS-FOLDER` into the `plugins` folder of the mode you use:
   - Native: `tequila-win64\native\plugins`
   - Classic: `tequila-win64\plugins`
   - Other runners: the `plugins` folder next to `vise_core.dll`
4. Start the game as usual. The player opens and closes with the game.

You copy the folder yourself because the launcher does not install `.exe` files.

## Use

Get in a car, turn the radio to the last station (pink logo), park and press **Delete**. Signing in to YouTube is optional; without it you may hear ads.

| Key | Action |
|---|---|
| Delete | Open or close the music panel |
| Page Down / Page Up | Next / previous song |
| \ | Pause or play |
| = / - | Louder / quieter |

Change keys and language in the panel under **Settings** (`ภาษา / Language`).

Phone remote: **Settings > Phone remote > On**, then open the address shown on a phone on the same Wi-Fi. Anyone with that address can control your music, so do not share it.

## Problems

- **No new station:** check that VISE is on and the game is build 1.0.2.1.
- **Station is there but Delete does nothing:** step 3 is missing or the folder is in the wrong place.
- **Game crashes at start:** delete `plugins\phone_station.asi`.
- **Report a problem:** attach `plugins\phone_station.log`.

To remove it, use **REMOVE** in the launcher and delete `plugins\PhoneRadio`. Your sign-in and settings are in `%LOCALAPPDATA%\PhoneRadio`; delete that folder too, and never send it to anyone.

## Safety

- The files are not digitally signed, so Windows may warn you. The source is in [`source`](source).
- It contacts only YouTube/Google and lrclib.net (song title and artist, to find lyrics).
- It changes the station list in the game's memory only, not the game's files.
- Checksums are in [`SHA256.txt`](SHA256.txt). Check with `Get-FileHash .\PhoneRadio-GTAVI-v0.6-beta.zip`.

## Build

- `source\build.ps1` uses the C# compiler in Windows and needs the Windows 10 SDK (10.0.19041.0). Put `Microsoft.Web.WebView2.Core.dll`, `Microsoft.Web.WebView2.WinForms.dll` and the x64 `WebView2Loader.dll` from the NuGet package `Microsoft.Web.WebView2` next to it.
- The plugin, with Zig 0.15.1, in `source\station`:
  `zig build-lib -dynamic -O ReleaseSafe -target x86_64-windows-gnu -fstrip --name phone_station station.zig -luser32 -ladvapi32`, then rename the `.dll` to `.asi`.

## Credits and notice

**[AuxVI](https://github.com/MenfaMAN/auxvi) by [MenfaMAN](https://github.com/MenfaMAN)** gave this mod its idea, and its published source (AGPL-3.0) is where the knowledge of the game's radio list comes from. PhoneRadio is a separate project and is not made or endorsed by AuxVI.

Thanks also to the VISE documentation (letilav0). Written with help from Claude. WebView2 is by Microsoft, see [`THIRD-PARTY.txt`](THIRD-PARTY.txt).

Not affiliated with Rockstar Games, Google or YouTube. It may break those services' terms. Use at your own risk.

## License

Copyright (C) 2027 Flook777. PhoneRadio is free software under the [GNU Affero General Public License v3.0](LICENSE). You may use, change and share it, but if you share a changed version you must share its source under the same license. It comes with no warranty. The WebView2 files keep Microsoft's own license.
