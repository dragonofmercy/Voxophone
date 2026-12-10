# Voxophone

[![Latest release](https://badgen.net/github/release/dragonofmercy/voxophone/stable?icon=github)](https://github.com/dragonofmercy/voxophone/releases/latest)
[![License](https://badgen.net/github/license/dragonofmercy/voxophone)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?logo=windows&logoColor=white)](https://www.microsoft.com/windows)

A lightweight SIP softphone for Windows 10 and 11, built for an Asterisk server.

You pick an account, type a number and call. Your colleagues' extensions are shown below with their state, and clicking one that is ringing picks up the call. Closing the window does not hang anything up: Voxophone stays in the notification area and keeps receiving calls.

The interface is in French. The labels quoted below are the ones you will see in the app, with their meaning in parentheses.

## Features

- Several SIP accounts registered at the same time, one of them the default for outgoing calls. A dot shows the registration state (green, orange, red, grey), with the reason in plain words when it fails.
- Incoming and outgoing calls, hold, mute, DTMF keypad.
- Blind and attended transfer.
- Hotkeys in a four-column grid: supervised extensions (BLF) showing free, busy, ringing or unavailable; speed dials; feature codes with a light; titles to group them.
- Picking up a call ringing on a colleague's extension, with one click on its hotkey.
- A local ringback tone while an outgoing call rings, a busy sound when it is refused, and a short sound when a call ends.
- A discreet beep when a second call comes in during a call.
- Voicemail button with the number of new messages.
- Noise suppression on the microphone (RNNoise), can be turned off.
- A Windows notification and the window brought to front on every incoming call.
- Recent calls, with a right-click menu to call back or copy the number.
- Choice of microphone, speaker and ringtone, with separate volumes.
- Optional start with Windows, straight into the notification area.
- Automatic updates: when a new version is out, a banner offers to install it when you open the window. Nothing is installed without your click, and never during a call.

## Installation

Download the installer from the [releases page](https://github.com/dragonofmercy/voxophone/releases/latest): `Voxophone_<version>_x64-setup.exe`, or the `.msi` package for managed deployment. You need Windows 10 or 11 and the Microsoft Edge WebView2 runtime, which is already installed on Windows 11 and on an up-to-date Windows 10.

## First account

On first launch Voxophone has no account. Click **Ajouter un compte** (add an account) and fill in the form:

- **Nom affiché** (display name): optional, otherwise the account shows the extension number.
- **Poste** (extension): your internal number.
- **Mot de passe** (password): the SIP secret of the extension.
- **Serveur** (server): the address of your Asterisk server.

Save. The dot turns green once the server has accepted the account. If it stays red, the reason is shown just below (password refused, server unreachable) and Voxophone keeps retrying on its own.

The **Avancé** (advanced) part of the form holds the authentication user (the extension number by default), the pickup prefix and the voicemail number. The local SIP port is set in the **Avancé** section of the settings: by default Windows picks a free one, so another softphone can stay open on the same PC.

The password is stored in the Windows Credential Manager, never in a file.

## Hotkeys and extension supervision (BLF)

The **Hotkeys** grid of the account form holds the buttons shown in the main window, at the cell where you put them. Drag a button to move it, double-click it to edit it. A supervised extension shows its state with a coloured icon:

- white handset: free, a click calls it;
- red handset with an arrow: in a call, a click still calls it;
- yellow handset with waves and a blinking frame: ringing, a click picks up the call;
- greyed out: unavailable (no device registered on the extension) or unknown (no answer from the server yet, or supervision refused).

Pickup dials `**` followed by the extension, which is the directed pickup code of the server. The prefix can be changed under **Avancé** if another server uses a different code. Note that `*8` does not pick up a given extension: it is group pickup.

## Transfers

During a call, click **Transférer** (transfer), or a supervised extension in the grid.

- **Transfert direct** (blind transfer): the call goes straight to the chosen extension and you are free.
- **Transfert supervisé** (attended transfer): the caller is put on hold and you call the recipient first. Once they accept, **Terminer le transfert** connects them. **Annuler** hangs up the consultation call and takes you back to the caller.

## Server side

The server accepts only one registered device per extension (`max_contacts = 1` with `remove_existing = true`). As soon as Voxophone registers on an extension, the device that was registered there, XTelsio for example, is disconnected without warning and stops receiving calls. You cannot run both side by side on the same extension: each user switches at once, closing the old softphone when setting up Voxophone.

## Where the data lives

- Accounts, hotkeys and settings: `%APPDATA%\com.voxophone.app\accounts.json`
- Call history: `%APPDATA%\com.voxophone.app\history.json`
- Passwords: Windows Credential Manager, service `Voxophone`

An unreadable or hand-edited `accounts.json` is never overwritten: it is moved aside as `accounts.json.<timestamp>.bak` and Voxophone starts without accounts.

## Building from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org), Git, the Tauri CLI (`cargo install tauri-cli`) and Visual Studio Build Tools with the C++ workload (MSBuild and the Windows 10 SDK).

```
.\build.ps1
```

The script downloads and builds PJSIP and RNNoise (`scripts\build-pjsip.ps1`, once), installs the npm dependencies if needed, then runs `cargo tauri build`. The MSI and NSIS installers are written to `src-tauri\target\release\bundle\`.

PJSIP is built with the newest MSVC toolset installed (v143 for Visual Studio 2022, v145 for Visual Studio 18). To force another one: `.\scripts\build-pjsip.ps1 -Toolset v143`.

`build.ps1` signs the update files with the maintainer's key (`..\keys\updater.key`, outside the repository). Without that key, build without signing:

```
.\scripts\build-pjsip.ps1
cargo tauri build --config '{\"bundle\":{\"createUpdaterArtifacts\":false}}'
```

## AI disclosure

This application is developed with the help of [Claude Code](https://claude.com/claude-code), a coding assistant. I decide what gets built, review the changes, and test every feature by hand before releasing it.

## License

Voxophone is released under the GNU General Public License version 3 only (GPL-3.0-only). The full text is in `LICENSE`.

Voxophone uses [PJSIP](https://www.pjsip.org) (pjproject 2.18) by Teluu for all the SIP and audio work. PJSIP is dual-licensed under the GNU GPL version 2 or later, or a commercial license from Teluu. Voxophone uses it under the GPL: the PJSIP libraries are built from the official sources and linked statically into the executable, which is therefore itself covered by the GPL v3. The PJSIP source code is available at [github.com/pjsip/pjproject](https://github.com/pjsip/pjproject).

Noise suppression uses [RNNoise](https://github.com/xiph/rnnoise) (v0.2) by Xiph.Org, under the BSD-3-Clause license.

The default ringtone is "Téléphone fixe sonnerie" (ID 0063) from [La Sonothèque](https://lasonotheque.org), a royalty-free sound.
