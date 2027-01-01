# Build PhoneRadio

Two parts: the plugin (`plugin`, Rust) and the player (`player`, C#).

**Plugin.** Rust 1.101.0, in `plugin`:

```
cargo build --release --locked --lib
```

Rename `source\target\release\spotify_radio.dll` to `phone_radio.asi`.

**Player.** Put `Microsoft.Web.WebView2.Core.dll`, `Microsoft.Web.WebView2.WinForms.dll` and the x64 `WebView2Loader.dll` from the NuGet package `Microsoft.Web.WebView2` into `player` and run `build.ps1`. It uses the C# compiler in Windows and needs the Windows 10 SDK (10.0.19041.0). Put `PhoneRadio.exe` into a folder `PhoneRadio` beside `phone_radio.asi`.

The plugin is a changed version of [AuxVI](https://github.com/MenfaMAN/auxvi) 0.10.5 (commit of its release, AGPL-3.0). Main changes, made in January 2027: the player is PhoneRadio's own, a new layout and look, mouse, Thai, the page of the radio menu, the card and the words of songs; Spotify is not offered, and the updater is off.
