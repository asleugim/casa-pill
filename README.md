# Casa Pill

[![CI](https://img.shields.io/github/actions/workflow/status/asleugim/casa-pill/conferir.yml?branch=main&label=CI&logo=github)](https://github.com/asleugim/casa-pill/actions/workflows/conferir.yml)
[![CodeQL](https://img.shields.io/github/actions/workflow/status/asleugim/casa-pill/codeql.yml?branch=main&label=CodeQL&logo=github)](https://github.com/asleugim/casa-pill/actions/workflows/codeql.yml)
[![Release](https://img.shields.io/github/v/release/asleugim/casa-pill?label=release)](https://github.com/asleugim/casa-pill/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/asleugim/casa-pill/casa-pill.exe?label=downloads)](https://github.com/asleugim/casa-pill/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue)](LICENSE-MIT)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
[![Smooth 0.7.1](https://img.shields.io/badge/Smooth-0.7.1-5b5bd6)](https://github.com/fursonek/smooth)
[![GitHub Sponsors](https://img.shields.io/badge/Sponsor-%E2%9D%A4-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/asleugim)

**A Home Assistant pill for the [Smooth](https://github.com/fursonek/smooth) taskbar on Windows 11.** Your lights, switches, TVs and sensors, one click away from the bar.

[Português](README.pt-BR.md)

<p align="center"><img src="docs/img/panel-en.png" width="404" alt="Casa Pill open next to the Smooth bar, with lights, switches and sensors of an example home"></p>

> Casa Pill is an independent project. It is not affiliated with, or endorsed by, Smooth, Home Assistant or the Open Home Foundation.

## What it does

- Sits to the left of the Smooth islands and follows its size, colors, glass and borders. Smooth itself is never modified.
- Turns lights, switches, fans and TVs on and off, with brightness and color for the lights that have them.
- Shows your sensors with the names, rooms, icons, precision and number format you use in Home Assistant.
- Follows changes live: rename something, move it to another room or replace its ID, and the pill keeps up.
- Can ask for a second click before turning something off. The padlock in the favorites screen does that for the plug your server is on.
- Speaks English and Portuguese, following the language chosen in Smooth.

<p align="center"><img src="docs/img/favorites-en.png" width="404" alt="The favorites screen, with a search field, tabs for each kind of item and a padlock on each line"></p>

## What you need

- Windows 11, 64-bit (x64).
- [Smooth](https://github.com/fursonek/smooth) running. Casa Pill was made with version **0.7.1**. It finds the islands from the outside, so a new version of Smooth may need an adjustment here.
- Home Assistant on your network. Signing in through the browser needs **2026.10 or newer**. With an older version, use a long-lived access token. So far it has only been tested with 2026.12.

## Install

1. Download `casa-pill.exe` from the [Releases](../../releases) page.
2. Open it and choose **Yes** to install, or **No** to just try it. It needs no administrator rights.
3. Click the pill. Homes found on your network show up in the list; you can also type the address.
4. Sign in on the Home Assistant page that opens in your browser.

The file is not digitally signed, so Windows may warn you the first time. To check that it is the file built by this repository, compare its hash with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\casa-pill.exe -Algorithm SHA256
```

With the [GitHub CLI](https://cli.github.com) you can also verify where it was built:

```powershell
gh attestation verify .\casa-pill.exe --repo asleugim/casa-pill
```

To see it with an example home, without connecting to anything:

```powershell
.\casa-pill.exe --demo
```

**Uninstall** in Settings → Apps → Installed apps. It asks whether to keep your favorites and your access for next time.

## Use

- **Click** the pill to open the panel, and the gear to pick favorites.
- **Right-click** it to change its shape (Summary, Icons or Discreet), start it with Windows, disconnect or quit.
- When a device does not report its state, it gets two buttons, on and off, as in Home Assistant.

Your choices are in `%USERPROFILE%\.casa-pill\config.toml`. The panel edits almost everything. The one thing to do by hand is giving an item another name, only here:

```toml
[nomes]
"light.pc_case_leds" = "PC lights"
```

## Privacy

- Casa Pill talks to your Home Assistant and to nothing else. No telemetry, no accounts, no update checks.
- **You type your password in the browser, on your own Home Assistant page. Casa Pill never sees it.**
- The access is stored encrypted by Windows for your user account, and is only ever sent to the home it belongs to.
- **Disconnect from Home Assistant** revokes that access on the server. In your Home Assistant profile it is listed as `http://127.0.0.1:…`.
- If your home's address starts with `http://`, the connection on your network is not encrypted. That is how Home Assistant works out of the box; use an `https://` address if you have one.

## Known limits

- One screen: the pill goes on the main one.
- Seen on a single computer so far, with the dark theme. Other screen scales and the light theme may have rough edges. [Tell us](../../issues/new/choose).
- Covers, climate, scenes and cameras are not controlled from here.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](SECURITY.md) for security problems. The code and its comments are in Portuguese; issues and pull requests are welcome in either language.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. The libraries and icons it contains are in [THIRD-PARTY.md](THIRD-PARTY.md).

Home Assistant is a trademark of the Open Home Foundation.
