<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Voxophone" width="96" height="96">
</p>

<h1 align="center">Voxophone</h1>

<p align="center">A SIP softphone for Windows 10 and 11, made for an Asterisk/FreePBX server.</p>

<p align="center">
  <a href="https://www.microsoft.com/windows"><img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D7" alt="Windows 10 and 11, x64"></a>
  <a href="https://tauri.app/"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0-16a34a" alt="License: GPL-3.0"></a>
  <a href="https://github.com/dragonofmercy/Voxophone/stargazers"><img src="https://img.shields.io/github/stars/dragonofmercy/Voxophone?style=flat&color=eab308" alt="Stars"></a>
  <a href="https://ko-fi.com/dragonofmercy"><img src="https://img.shields.io/badge/Donate-Ko--fi-ff5e5b?logo=kofi&logoColor=white" alt="Donate on Ko-fi"></a>
</p>

![Voxophone main window](.github/screenshot.png)

Voxophone sits in the notification area, so closing the window hangs nothing up and calls keep coming in.

## What it does

### Calls

- 📞 Make and receive calls, with hold, mute and a DTMF keypad
- 🔀 Transfer a call directly, or speak to the other person first
- 🔔 Hear a short beep instead of the ringtone when a second call comes in during a call
- 💬 Get a Windows notification for each incoming call, with the window brought to the front if you want it
- 📬 See how many new voicemail messages you have, and listen to them with one button

### Accounts

- 👥 Use several accounts at once, and switch between them from the main window
- ⏸️ Disable an account you don't need for now, without losing its settings

### Hotkeys

- 🟢 See whether a colleague is free, in a call, ringing or unavailable, and pick up their call when it rings
- ⚡ Call a number or run a feature code in one click, with a status light for codes such as do not disturb
- 🧩 Arrange the buttons by drag and drop, with titles to group them

### Contacts and history

- 🔍 Find a contact by name or number while you dial
- 🏷️ See the name of your contacts on calls and in the call log
- 🔤 Show and sort contacts by first or last name
- 📥 Import contacts from a CSV file, such as an Outlook or Google export
- 📒 Keep one address book per account, or share it between all of them
- 🏢 Browse the contacts of your company's Exchange public folders, read only and updated every hour
- 🕘 Go back to the last 200 calls of each account, and right-click one to call back, copy the number or add it to the address book

### Sound

- 🎧 Choose your microphone, speaker and ringtone, and set their volumes separately
- 🔇 Reduce the noise around you during calls (can be turned off)

### Windows

- 🌍 Use it in French or English, following the language of Windows by default
- 🚀 Start it with Windows, and keep receiving calls with the window closed
- 🔄 Install updates from a banner in the main window, never during a call

## Installation

Download `Voxophone_<version>_x64-setup.exe` from the [releases page](https://github.com/dragonofmercy/voxophone/releases), or the `.msi` for managed deployment. Voxophone needs the Microsoft Edge WebView2 runtime, which Windows 11 and an up-to-date Windows 10 already have.

On first launch the settings open on the Accounts section. Add an account with your extension, its SIP password and the server address. The dot next to the account turns green once the server accepts it; if it stays red, the reason is shown below it and Voxophone keeps retrying.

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

The other scripts in `scripts\` each do one step:

- `dev.ps1` makes a debug build and runs it with its logs in the terminal, after closing the Voxophone already open.
- `build.ps1` makes the optimized `src-tauri\target\release\voxophone.exe`, without installer.
- `installer.ps1` packages that exe and signs the update files. It needs the maintainer's key, which is not in the repository.

## AI disclosure

This application is developed with the help of [Claude Code](https://claude.com/claude-code), a coding assistant. I decide what gets built, review the changes, and test every feature by hand before releasing it.

## Support

If this project helps to increase your productivity, you can give me a cup of coffee :)

<a href="https://ko-fi.com/dragonofmercy"><img src="https://cdn.ko-fi.com/cdn/kofi2.png?v=3" alt="Donate" width="160"></a>

## License

Voxophone is released under the GNU General Public License version 3 only (GPL-3.0-only), see `LICENSE`.

All the SIP and audio work is done by [PJSIP](https://github.com/pjsip/pjproject) by Teluu, available under the GPL version 2 or later. Its libraries are built from the official sources and linked statically, so the Voxophone executable is covered by the GPL v3. Noise suppression uses [RNNoise](https://github.com/xiph/rnnoise) by Xiph.Org (BSD-3-Clause). The default ringtone is "Téléphone fixe sonnerie" (ID 0063) from [La Sonothèque](https://lasonotheque.org), a royalty-free sound.
