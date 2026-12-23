# Security policy

## Supported versions

Security fixes go into the latest release only. Voxophone offers new versions in a banner when its window opens, so install the update before reporting a problem.

## Reporting a vulnerability

Please do not open a public issue. Use [private vulnerability reporting](https://github.com/dragonofmercy/Voxophone/security/advisories/new) on GitHub, which only the maintainer can read.

Include the Voxophone version, the Windows version, the steps to reproduce the problem and what an attacker could do with it. Remove passwords, phone numbers and server addresses from any log or capture you attach.

Voxophone is maintained by one person in their spare time, so there is no guaranteed response time. Once a fix is released, the advisory is published and credits you, unless you prefer to stay anonymous.

## Known limitations

These are already known and do not need a report:

- SIP runs over UDP without TLS, and the audio is not encrypted (no SRTP). Anyone able to capture the traffic can see who calls whom and listen to the calls. Use Voxophone on a trusted network or through a VPN.
- The call history, the address book and the copy of the Exchange contacts are plain-text files in `%APPDATA%\com.voxophone.app`, readable by any program running under the same Windows account. Passwords are kept in the Windows Credential Manager.

## Third-party components

A vulnerability in [PJSIP](https://github.com/pjsip/pjproject/security) or [RNNoise](https://github.com/xiph/rnnoise) should be reported to that project. If it affects Voxophone, report it here too: both are linked statically, so the fix needs a new Voxophone release.
