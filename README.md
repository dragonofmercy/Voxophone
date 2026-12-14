# Voxophone

[![License](https://badgen.net/github/license/dragonofmercy/voxophone)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?logo=windows&logoColor=white)](https://www.microsoft.com/windows)
[![Donate](https://img.shields.io/badge/Donate-Ko--fi-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/dragonofmercy)

Voxophone is a SIP softphone for Windows 10 and 11, made for an Asterisk/FreePBX server.

![Voxophone main window](.github/screenshot.png)

It sits in the notification area, so closing the window hangs nothing up and calls keep coming in. The interface is in French.

## What it does

You can register several accounts at once and pick one as the default for outgoing calls. Calls support hold, mute, the DTMF keypad, and blind or attended transfer. When a second call comes in during a call, you hear a short beep instead of the ringtone.

The main window has a grid of hotkeys. A hotkey can watch a colleague's extension (BLF) and show whether it is free, in a call, ringing or unavailable; clicking it while it rings picks up the call. Other hotkeys dial a number, run a feature code with a status light, or act as a title to group the others.

The address book is searched while you type a number and gives its names to calls. It imports CSV files and is kept per account or shared. A directory tab can also show the contacts of Exchange public folders, read only and updated every hour.

There is also a voicemail button with the count of new messages, noise suppression on the microphone (RNNoise, can be turned off), a call history with a right-click menu, and a choice of microphone, speaker and ringtone with separate volumes. Voxophone can start with Windows, and it updates itself: a banner offers the new version when you open the window, and the install never runs during a call.

## Installation

Download `Voxophone_<version>_x64-setup.exe` from the [releases page](https://github.com/dragonofmercy/voxophone/releases), or the `.msi` for managed deployment. Voxophone needs the Microsoft Edge WebView2 runtime, which Windows 11 and an up-to-date Windows 10 already have.

On first launch the settings open on the Comptes section. Add an account with your extension, its SIP password and the server address. The dot next to the account turns green once the server accepts it; if it stays red, the reason is shown below it and Voxophone keeps retrying.

Before switching, note that many FreePBX setups allow only one registered device per extension. In that case, registering Voxophone disconnects the softphone that was on the extension, without warning.

## Data and privacy

Accounts, hotkeys and settings are in `%APPDATA%\com.voxophone.app\accounts.json`, and the call history in `history.json` next to it. The address book is in `contacts.json`, and `directories.json` holds a plain-text local copy of the contacts read from Exchange public folders. Passwords, those of the directories included, go to the Windows Credential Manager (service `Voxophone`) and never to a file. If `accounts.json` cannot be read, Voxophone moves it aside as `accounts.json.<timestamp>.bak` instead of overwriting it.

## Building from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org), Git, the Tauri CLI (`cargo install tauri-cli`) and Visual Studio Build Tools with the C++ workload.

```
.\scripts\build-pjsip.ps1
npm ci
cargo tauri build --config '{\"bundle\":{\"createUpdaterArtifacts\":false}}'
```

The first script clones and builds PJSIP 2.18 and RNNoise v0.2 into `third_party\`, with the newest MSVC toolset installed (`-Toolset v143` forces Visual Studio 2022). It does nothing on later runs unless the pinned versions or the PJSIP config change. The installers end up in `src-tauri\target\release\bundle\`.

`scripts\build.ps1` does the same and also signs the update files, but it needs the maintainer's key, which is not in the repository.

## AI disclosure

This application is developed with the help of [Claude Code](https://claude.com/claude-code), a coding assistant. I decide what gets built, review the changes, and test every feature by hand before releasing it.

## Support

If this project helps to increase your productivity, you can give me a cup of coffee :)

<a href="https://ko-fi.com/dragonofmercy"><img src="https://cdn.ko-fi.com/cdn/kofi2.png?v=3" alt="Donate" width="160"></a>

## License

Voxophone is released under the GNU General Public License version 3 only (GPL-3.0-only), see `LICENSE`.

All the SIP and audio work is done by [PJSIP](https://github.com/pjsip/pjproject) by Teluu, available under the GPL version 2 or later. Its libraries are built from the official sources and linked statically, so the Voxophone executable is covered by the GPL v3. Noise suppression uses [RNNoise](https://github.com/xiph/rnnoise) by Xiph.Org (BSD-3-Clause). The default ringtone is "Téléphone fixe sonnerie" (ID 0063) from [La Sonothèque](https://lasonotheque.org), a royalty-free sound.
