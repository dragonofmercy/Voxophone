# Changelog

All notable changes to Voxophone are listed here. The format follows [Keep a Changelog](https://keepachangelog.com) and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

- Several SIP accounts registered at once, with a default account for outgoing calls
- Registration status dot with the reason in plain French when it fails, and automatic retries
- Incoming and outgoing calls, hold, mute and DTMF keypad
- Blind and attended transfers
- BLF grid of watched extensions (free, in a call, ringing); click a ringing one to pick up its call. Asterisk reports a logged-off extension as free
- Discreet beep when a second call arrives during a call
- Windows notification and window brought to the front on incoming calls
- Recent calls, click to call back
- Microphone and speaker choice, optional local SIP port
- Microphone noise suppression (RNNoise), on by default, switchable in Settings > Audio
- Stays in the tray when the window is closed; optional start with Windows
- Passwords stored in Windows Credential Manager
- Registrations recover by themselves after a network change or sleep
- Automatic updates: a banner offers the new version when the window opens (never during a call)
