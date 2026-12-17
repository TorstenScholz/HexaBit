<img src="assets/icon/hexabit-256.png" alt="HexaBit icon" width="96" align="right">

# HexaBit

Converts between **decimal, hexadecimal, binary and octal**, either **signed** (two's complement) or **unsigned**, for **8, 16, 32 and 64 bit**.
Individual bits can be toggled with a click. The user interface is available in **English and German**, and the app runs on **Windows, Linux and macOS**.

![Main window (light)](docs/screenshots/main_light.png)

## Contents

- [Acknowledgements](#acknowledgements)
- [Features](#features)
- [Input formats](#input-formats)
- [Download and installation](#download-and-installation)
  - [Security warning on the first start](#security-warning-on-the-first-start)
  - [Checking a download](#checking-a-download)
  - [Try it first, keep it later](#try-it-first-keep-it-later)
  - [Privacy](#privacy)
- [Web version (PWA)](#web-version-pwa)
  - [On iPhone and iPad](#on-iphone-and-ipad)
  - [Updates and offline use](#updates-and-offline-use)
  - [Building the web version](#building-the-web-version)
- [Building from source](#building-from-source)
- [Tests](#tests)
- [Publishing a new version](#publishing-a-new-version)
- [Project structure](#project-structure)
- [License](#license)
  - [Third-party components](#third-party-components)

## Acknowledgements

HexaBit is a modern reinterpretation of **“HEX-DEZ-BIN” (2008) by André Räppel**, a small Windows tool for converting between hexadecimal, decimal and binary, signed and unsigned.
It has been rebuilt from the ground up in Rust. With sincere thanks for the idea and the original!
The same credit appears in the app under *Help → About HexaBit*. HexaBit contains no code or assets of the original program.

## Features

| | |
|---|---|
| **Bit width** | 8, 16, 32 or 64 bit |
| **Sign** | unsigned or signed (two's complement). Switching keeps the bit pattern and only changes its interpretation. |
| **Input fields** | Decimal, hexadecimal, binary and octal. Every input updates all other fields immediately. |
| **Bit matrix** | 64 clickable bits, grouped by bytes and nibbles, neatly aligned and always with a clear gap between neighbouring bits. Bits above the bit width are greyed out. |
| **Errors** | No popups: the field gets a red outline and the status line shows the reason, e.g. “Decimal: Value out of range 0 … 255”. Leaving the field restores the last valid value. |
| **Copy** | Copies any value to the clipboard with a prefix (`0x…`, `0b…`, `0o…`) |
| **Operations** | NOT, negation (−x), `<< 1`, `>> 1` (arithmetic when signed), swap bytes (endianness), clear |
| **Extra info** | Value range, number of set bits, IEEE 754 float value (32/64 bit) and ASCII character (8 bit) |
| **Language** | English or German (*View → Language*). The default follows the operating system language. |
| **Theme** | Follow system, light or dark – via the toggle at the far right of the menu bar (💻 → ☀ → 🌙) or *View → Theme* |
| **Window** | The first start opens the window exactly as large as the content, with the same margin on all sides. Afterwards the app remembers the last window position and size. |
| **Scaling** | The whole interface scales with the window size and adapts to changes of the display resolution or scaling factor. Resizing keeps the aspect ratio, so the margins stay even: on Windows live while dragging, on Linux and macOS the window snaps to it after resizing. The window cannot be made smaller than its content. While dragging, the finished image is only scaled, so resizing stays smooth; once you stop, it is redrawn sharply. |
| **Remembers** | the last value, bit width and sign, the language, the theme and the window position and size |
| **Start menu** | *File → Add to Start menu* (Linux: application menu, macOS: Applications folder) keeps the app permanently – see [Try it first, keep it later](#try-it-first-keep-it-later) |
| **Help menu** | Link to the project on GitHub, update check and about dialog; the installed version is shown at the right of the menu bar |
| **Fonts** | [Inter Tight](https://github.com/rsms/inter-tight) Regular for the interface, [Martian Mono](https://github.com/evilmartians/mono) for the number fields and the bit matrix |

### Dark theme, 64 bit

![Main window (dark, 64 bit)](docs/screenshots/main_dark.png)

### German user interface

![German user interface](docs/screenshots/main_de.png)

### Error message for invalid input

![Error message](docs/screenshots/error.png)

### Menus

| File: add to the Start menu | View: language and theme | Help: GitHub, updates, about |
|---|---|---|
| ![File menu](docs/screenshots/file_menu.png) | ![View menu](docs/screenshots/view_menu.png) | ![Help menu](docs/screenshots/menu.png) |

### About dialog

![About dialog with credits](docs/screenshots/about.png)

## Input formats

Spaces and `_` may be used as separators. Upper and lower case are both accepted.

| Field | Examples | Notes |
|---|---|---|
| Decimal | `255`, `-1`, `+42`, `1_000_000` | A minus sign is only allowed when *signed*. |
| Hexadecimal | `FF`, `0xff`, `DEAD BEEF` | Describes the bit pattern directly: `80` at 8 bit signed is −128. |
| Binary | `1010`, `0b1010_0101`, `1000 0000` | |
| Octal | `377`, `0o377` | |

Values that do not fit into the selected bit width are rejected, never silently truncated.
Reducing the bit width, on the other hand, deliberately cuts off the upper bits (e.g. `0x1234` becomes `0x34` at 8 bit).

## Download and installation

Ready-to-use builds for all platforms are on the [**Releases** page](https://github.com/TorstenScholz/HexaBit/releases).
Unpack the archive and start the program; no installation is needed
(you can still [add it to the Start menu](#try-it-first-keep-it-later) later):

- **Windows:** `hexabit.exe`
- **Linux:** `hexabit` (run `chmod +x hexabit` first if needed)
- **macOS:** `hexabit` (Apple Silicon: `aarch64-apple-darwin`, Intel: `x86_64-apple-darwin`)

Besides the program, each archive contains this README and a folder `licenses/` with all license texts (`LICENSE`, `THIRD_PARTY_LICENSES.txt`, `*-OFL.txt`).

### Security warning on the first start

HexaBit is not code-signed (a signing certificate costs money every year, HexaBit is free).
Your system therefore warns once before the first start – that is expected:

- **Windows (SmartScreen):** *Windows protected your PC* → click **More info** → **Run anyway**.
- **macOS (Gatekeeper):** *“hexabit” cannot be opened* → open **System Settings → Privacy & Security**,
  scroll down and click **Open Anyway** (on older macOS: right-click the file in Finder → *Open*).
  Alternatively in the Terminal: `xattr -d com.apple.quarantine hexabit`.
- **Linux:** no warning; just make the file executable (see above).

### Checking a download

Every release contains a file `SHA256SUMS` with the checksums of all archives, and GitHub stores a
signed proof that the archives were built from this repository by its release workflow:

```sh
sha256sum -c SHA256SUMS --ignore-missing                                  # Linux (macOS: shasum -a 256 -c …)
gh attestation verify hexabit-v1.0.2-x86_64-pc-windows-msvc.zip --repo TorstenScholz/HexaBit
```

On Windows (PowerShell): `Get-FileHash hexabit-….zip` and compare the value with the one in `SHA256SUMS`.

### Try it first, keep it later

There is no installer. Just download HexaBit and start it straight from the download folder to try it out –
nothing is installed and nothing is changed on your system (apart from the settings, see below).

If you like it and want to keep it, choose **File → Add to Start menu**. HexaBit then copies itself to a
permanent place in your user account and creates a menu entry – no administrator rights needed.
Afterwards you can start it from the menu like any other app, and the downloaded file can be deleted.

| System | Menu entry | Program copy |
|---|---|---|
| Windows | *File → Add to Start menu* | `%LOCALAPPDATA%\Programs\HexaBit\hexabit.exe`, shortcut in the Start menu |
| Linux | *File → Add to application menu* | `~/.local/bin/hexabit`, plus `~/.local/share/applications/hexabit.desktop` and the icon |
| macOS | *File → Add to Applications folder* | the app bundle `~/Applications/HexaBit.app` (shows up in Launchpad) |

The same menu then offers **Remove from Start menu**, which – after a confirmation – deletes the menu entry and the program copy again.
HexaBit only ever deletes what it created itself: if another program of the same name occupies these places, it is left untouched.
If you remove it from the copy that is currently running, Windows deletes the program file as soon as you close HexaBit.
To update a kept copy, start the new version from the download, remove the old entry and add it again.

*Help → Check for updates* tells you whether a newer version has been published.

### Privacy

HexaBit works completely offline and collects no data – no telemetry, no tracking, no account.
The only network access is *Help → Check for updates*, and only when you click it: HexaBit then asks the
GitHub API for the latest release. As with any web request, GitHub sees your IP address
(see the [GitHub privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)).
Nothing is downloaded or installed automatically.

Settings are stored per user (settings of the former name *HexBinCalc* are taken over automatically): `%APPDATA%\HexaBit\data` on Windows, `~/.local/share/hexabit` on Linux and `~/Library/Application Support/HexaBit` on macOS.

## Web version (PWA)

HexaBit also runs in the browser, mainly for iPhone and iPad:
**<https://torstenscholz.github.io/HexaBit/>**

It is the same program, compiled to WebAssembly – same conversions, same checks, same languages and themes.
What differs:

- **The layout follows the screen width**, not the device. Below about 600 points (phones in portrait) the
  layout is narrow: compact ☰ menu, the four fields fixed at the top, below them the bit matrix with one
  byte per row (only the bytes of the selected bit width). Wider screens (tablets, browser windows) show the
  desktop layout with two or four bytes per row, so every bit stays big enough to tap.
- **On touch screens the fields are display-only.** Tap a field to open the on-screen keypad (0–9, A–F, ±, ⌫);
  only the digits of that number system are active, ± only for signed decimal values. The first digit
  replaces the value, invalid or out-of-range input is shown with a red frame and in the status line, just
  like typed input. Close the keypad with *× close* or by tapping anywhere else. The system keyboard never appears.
- **With mouse and keyboard** (desktop browsers) the fields stay normal text fields.
- **Phones in landscape** show a hint to turn the device upright.
- *Add to Start menu* and *Check for updates* do not exist in the browser – see below for updates.
- The language follows the browser, settings are kept in the browser's local storage.

### On iPhone and iPad

Open the address in Safari, tap *Share* → *Add to Home Screen*. HexaBit then starts like an app, full screen and
without the browser bar. The display respects the notch and the home indicator, and zooming by double tap or
pinch is switched off so that fast taps on the bits do not zoom.

### Updates and offline use

A service worker keeps all files of the web version on the device: after the first visit HexaBit works offline.
When a new version has been published, it is downloaded in the background on the next start; a button
*New version available – update* then appears below the menu bar. Tap it to switch to the new version.
GitHub Pages caches files for about 10 minutes, so a new version can take a little while to show up.

The web version makes no network requests of its own and collects no data. Loading the page from GitHub Pages
is an ordinary web request (see the [GitHub privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)).

### Building the web version

Requirements: the WebAssembly target and [Trunk](https://trunkrs.dev/):

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
```

```sh
trunk serve                                    # development server on http://127.0.0.1:8080/
trunk build --release --public-url /HexaBit/   # what GitHub Pages publishes, in dist/
```

Trunk downloads `wasm-bindgen` and `wasm-opt` itself. After each build a hook writes the version from
`Cargo.toml` and a hash of the built files into the service worker (`web/stamp-sw.sh`, on Windows
`web/stamp-sw.ps1`), so every build is recognised as an update. Note that service worker and clipboard only work
over HTTPS or on `localhost`, not via a plain LAN address.

The workflow `.github/workflows/pages.yml` builds the web version and publishes it on GitHub Pages.

## Building from source

### Requirements

- [Rust](https://rustup.rs/) **1.95** or newer, plus the WebAssembly target for the web check of the build scripts
  (`rustup target add wasm32-unknown-unknown`)
- **Windows:** Visual Studio Build Tools with the “C++ build tools” workload (for the MSVC linker):
  ```powershell
  winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  ```
- **Linux (Debian/Ubuntu):**
  ```sh
  sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev
  ```
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)

### Build followed by tests

The build scripts first check formatting and lints, then build the release, and **run all tests afterwards**.
If any step fails, the script stops:

```powershell
# Windows
./scripts/build.ps1
./scripts/build.ps1 -Screenshots   # also regenerate the README screenshots
```

```sh
# Linux / macOS
./scripts/build.sh
./scripts/build.sh --screenshots
```

The finished program is in `target/release/`.

You can also run the individual steps directly:

```sh
cargo run                 # start the app (debug)
cargo build --release     # optimized build
cargo test                # all tests
cargo clippy --all-targets -- -D warnings
cargo fmt --all
```

## Tests

| Kind | Location | What is tested |
|---|---|---|
| **Unit tests** | `src/convert.rs`, `src/update.rs`, `src/i18n.rs`, `src/scaling.rs`, `src/window_aspect.rs`, `src/install.rs` | Value ranges of all bit widths, boundaries and overflow (e.g. 255/256 at 8 bit), two's complement, prefixes and separators, invalid characters, formatting, bit operations, byte swap, IEEE 754, version comparison (numeric, not lexical: `0.10.0` > `0.9.0`), parsing the release response, completeness of both languages with matching placeholders, locale detection, zoom calculation for window sizes and display scaling factors, keeping the aspect ratio and minimum size while resizing (all borders and corners), menu entry paths per system, Linux `.desktop` and macOS bundle files, adding and removing (also from the installed copy itself) |
| **Property tests** ([proptest](https://github.com/proptest-rs/proptest)) | `src/convert.rs` | For thousands of random values: format → parse gives back the same value (all number systems, widths and signs). Results agree with Rust's `i8`…`i64`/`u8`…`u64`. NOT, byte swap and negation applied twice cancel out, and arbitrary input never panics. |
| **Web layout** | `src/layout.rs`, `src/keypad.rs` | Choice of narrow/wide/rotate by screen size, bytes per row with bits big enough to tap, hidden or greyed out bytes, keypad layouts, enabled keys per number system and sign, typing, deleting, sign change and checking the result like typed input |
| **Web UI tests** | `tests/web_ui.rs` | The web layout at iPhone and iPad sizes (portrait and landscape) and in a desktop browser: switching at the width threshold, bytes per row, tapping bits, opening and closing the keypad (also by tapping outside), the edited field stays visible above the keypad, valid and invalid digits, range errors, ±, rotate hint, menus without Quit and update check, update button |
| **UI tests** ([egui_kittest](https://github.com/emilk/egui/tree/main/crates/egui_kittest)) | `tests/ui.rs` | Drive the real interface without a window: typing, clicking bits, switching bit width and sign, errors, operations, **alignment of the bit matrix**, switching languages, applying and tracking the theme, **saving and restoring settings**, adding to and removing from the Start menu (including the confirmation with Cancel), help menu, about dialog with credits, update dialog (with a simulated response instead of network access) |
| **Icon** | `tests/icons.rs` | Checks the window icon (PNG), the Windows icon (all ICO sizes) and the icons of the web version. After changing `assets/icon/hexabit.svg`, regenerate the files with `cargo test --test icons -- --ignored` |
| **Screenshots** | `tests/screenshots.rs` | Generates the images in `docs/screenshots/`. Needs a GPU or software renderer, so it only runs on request: `cargo test --test screenshots -- --ignored` |

In addition, GitHub Actions runs formatting, Clippy, build and tests on Windows, Linux and macOS for every push (`.github/workflows/ci.yml`),
and checks and builds the web version (Clippy for `wasm32`, Trunk build).
Once a week and on every push it also checks the dependencies for known vulnerabilities (`cargo audit`) and for licenses that are not accepted in `about.toml` (`cargo about`).

## Publishing a new version

1. Set the version in `Cargo.toml` (the first release is `1.0.0`, the next one e.g. `1.1.0`).
2. Commit, then create and push a matching tag:
   ```sh
   git tag v1.0.0
   git push origin main --tags
   ```
3. The workflow `.github/workflows/release.yml` tests and builds the app for Windows, Linux and macOS (Intel and Apple Silicon) and creates a GitHub release
   with the archives (program, README, `licenses/` folder), the checksums `SHA256SUMS` and a build provenance attestation.
   This is exactly the release the app's update check looks for.

The GitHub link and the update check use the `repository` field in `Cargo.toml`.

## Project structure

```
├── src/
│   ├── main.rs        Program start, window
│   ├── lib.rs
│   ├── convert.rs     Core logic (no GUI): parsing, formatting, bit operations
│   ├── app.rs         User interface (egui)
│   ├── i18n.rs        English and German texts
│   ├── fonts.rs       Embedded fonts (Inter Tight, Martian Mono)
│   ├── scaling.rs     Scales the UI with window size and display scaling
│   ├── window_aspect.rs Keeps the aspect ratio while resizing (native on Windows)
│   ├── install.rs     Adds the app to / removes it from the Start menu (all systems)
│   ├── update.rs      Version check via the GitHub releases API (desktop)
│   ├── app/web_layout.rs  Web version: narrow/wide layout, keypad, rotate hint
│   ├── layout.rs      Web version: layout by screen size (no GUI)
│   ├── keypad.rs      Web version: on-screen keypad logic (no GUI)
│   └── web.rs         Web version: browser glue (language, touch, service worker)
├── tests/
│   ├── ui.rs          UI tests
│   ├── web_ui.rs      UI tests of the web layout
│   ├── icons.rs       Checks the icon files and regenerates them from the SVG
│   └── screenshots.rs Generates the README screenshots
├── assets/fonts/      Inter Tight, Martian Mono + their licenses (SIL OFL 1.1)
├── assets/icon/       App icon: SVG source, PNG and Windows ICO
├── index.html, Trunk.toml  Web version: page and build configuration
├── web/               Web version: manifest, service worker, icons, build hook
├── build.rs           Embeds the icon into the Windows executable
├── about.toml, about.hbs  Accepted licenses and template for THIRD_PARTY_LICENSES.txt (cargo about)
├── docs/screenshots/
├── scripts/           build.ps1 / build.sh (build + tests)
└── .github/workflows/ CI, release and GitHub Pages
```

## License

HexaBit is free software: you can redistribute it and/or modify it under the terms of the
**GNU General Public License** as published by the Free Software Foundation, either **version 3** of the License, or (at your option) any later version.
See [LICENSE](LICENSE) for the full text.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

### Third-party components

The licenses of all Rust crates contained in the program are listed in `THIRD_PARTY_LICENSES.txt`,
which every release archive contains in its `licenses/` folder (generated with `cargo about generate about.hbs -o THIRD_PARTY_LICENSES.txt`).

The embedded fonts keep their own license, the [SIL Open Font License 1.1](https://openfontlicense.org), which permits bundling them with software under any license:

- **Inter Tight** – © 2022 The Inter Project Authors ([rsms/inter-tight](https://github.com/rsms/inter-tight)), see [assets/fonts/InterTight-OFL.txt](assets/fonts/InterTight-OFL.txt)
- **Martian Mono** – © 2021 The Martian Mono Project Authors ([evilmartians/mono](https://github.com/evilmartians/mono)), see [assets/fonts/MartianMono-OFL.txt](assets/fonts/MartianMono-OFL.txt). The embedded file is *Martian Mono Std Regular* from release v1.1.0.
