# Changelog

All notable changes to Voxophone are listed here. The format follows [Keep a Changelog](https://keepachangelog.com) and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

- Several SIP accounts registered at once, with a default account for outgoing calls; an account can be disabled without deleting it
- Registration status dot with the reason in plain words when it fails, and automatic retries
- Incoming and outgoing calls, hold, mute and DTMF keypad
- Blind and attended transfers
- Hotkey grid per account, arranged by drag and drop: watched extensions (BLF), speed dials, feature codes with a status light, and titles
- Watched extensions show as free, in a call, ringing or unavailable (logged off); click a ringing one to pick up its call
- Voicemail button with the number of new messages
- Discreet beep when a second call arrives during a call
- Windows notification on incoming calls, and window brought to the front (can be turned off)
- Sounds for the call progress: ringback, busy or declined, hang-up, keypad tones
- Custom ringtone, and separate volumes for the microphone, the speaker and the ringtone
- Call history per account (last 200 calls each), with a right-click menu to call back, copy the number or remove the entry
- Address book with search while dialing, CSV import, caller names and deletion of several contacts at once, separate per account or shared
- Contact names shown and sorted by first or last name
- Directory tab with the contacts of Exchange public folders, chosen per account, with a local copy
- Microphone and speaker choice, optional local SIP port
- Microphone noise suppression (RNNoise), on by default, switchable in Settings > Audio
- Stays in the tray when the window is closed (can be turned off); optional start with Windows
- Interface in French or English, following Windows by default
- Passwords stored in Windows Credential Manager
- Registrations recover by themselves after a network change or sleep
- Automatic updates: a banner offers the new version when the window opens (never during a call)
