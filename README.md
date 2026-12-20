# Siphon - Video downloader

[![CI](https://github.com/samuelkolozsvari/Siphon/actions/workflows/ci.yml/badge.svg)](https://github.com/samuelkolozsvari/Siphon/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Siphon is a native desktop app for macOS (and, untested, Windows), written in Rust, for downloading videos and playlists in the highest quality available. It works with YouTube and every other site [yt-dlp supports](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md) (Vimeo, TikTok, X, SoundCloud, Twitch, Reddit and well over a thousand more). It comes with a small GUI and a command-line tool, and uses [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [ffmpeg](https://ffmpeg.org) under the hood.

<p align="center">
  <img src="docs/gui-main.png" width="360" alt="Siphon main window (dark)">
  <img src="docs/gui-downloading.png" width="360" alt="Siphon downloading">
</p>
<p align="center">
  <img src="docs/gui-light.png" width="360" alt="Siphon main window (light)">
</p>

## Features

- Videos **and playlists, channels and albums** from YouTube and 1000+ other sites (a playlist gets its own folder with numbered files)
- Best available video and audio streams, merged without re-encoding
- Pick the output format up front, so nothing needs converting afterwards
- Embeds metadata, thumbnail and chapters
- Progress bar, live log, Stop button
- Skips files you already have; keeps going if a playlist item fails

## Output formats

| Format | What you get |
|---|---|
| **MKV** | Best quality, no re-encode. Holds any codec (VP9, AV1, Opus) at any resolution, including 4K/8K. |
| **MP4** | h264 + aac, no re-encode. Plays everywhere, but YouTube mostly offers h264 only up to 1080p. |
| **MP4 max** | Best quality, re-encoded to h264 (CRF 16) + aac 256k. Slow, and re-encodes even sources that were already h264. |
| **M4A** / **MP3** | Audio only. |

## Install

Download the installer for your system from the [latest release](https://github.com/samuelkolozsvari/Siphon/releases/latest).

**macOS (Apple silicon, macOS 11+)**: open `Siphon-<version>-macos-arm64.dmg` and drag Siphon to Applications. The app is only ad-hoc signed, so macOS may block the first launch: right-click the app, choose **Open**, and confirm. Siphon needs `yt-dlp` and `ffmpeg`:

```bash
brew install yt-dlp ffmpeg
```

**Windows 10/11 (x64, untested)**: run `Siphon-<version>-windows-x64-setup.exe`. Siphon downloads yt-dlp and ffmpeg by itself the first time you press Download if your PC lacks them (it needs internet; ffmpeg is about 80 MB). You can also install them yourself:

```powershell
winget install yt-dlp.yt-dlp Gyan.FFmpeg
```

Windows SmartScreen will warn about an unsigned app ("More info", then "Run anyway"). The Windows build is produced by CI and has never been run on a real Windows machine, so expect rough edges; issues are welcome.

Keep `yt-dlp` up to date (`brew upgrade yt-dlp` / `winget upgrade yt-dlp.yt-dlp`). YouTube changes often and old versions break.

### Build from source

Needs a [Rust toolchain](https://rustup.rs).

```bash
git clone https://github.com/samuelkolozsvari/Siphon.git
cd Siphon
./bundle.sh --install     # macOS: builds "Siphon.app" and copies it to /Applications
cargo build --release     # any OS: binaries in target/release (siphon, siphon-gui)
```

Without `--install` the macOS app is left in `target/Siphon.app`. The Windows installer script is in `installer/siphon.iss` ([Inno Setup](https://jrsoftware.org/isinfo.php)).

## Command line

```bash
cargo run --release --bin siphon -- -f mp4 -o ~/Movies/Siphon "https://vimeo.com/..." "https://www.youtube.com/watch?v=..."
```

```
usage: siphon [-f mkv|mp4|mp4max|m4a|mp3] [-o DIR] [-c safari|chrome|firefox|brave|edge] <url>...
```

`tomp4` converts files you already have (`.mkv`, `.webm`, `.mov`, `.avi`, `.m4v`, searched recursively) to `.mp4`. It copies h264/aac streams and re-encodes anything else:

```bash
cargo run --release --bin tomp4 -- ~/Movies/Siphon
```

## Troubleshooting

**"Sign in to confirm you're not a bot"** (or a login/age-gate error) — YouTube and some other sites block anonymous downloads. Choose your browser in the **Cookies** menu (or pass `-c safari` on the command line) so yt-dlp can reuse your logged-in session. Reading Safari's cookies may require granting your terminal or the app Full Disk Access.

**"cannot run yt-dlp"** — install the tools with `brew install yt-dlp ffmpeg`. On macOS the app looks in `/opt/homebrew/bin` and `/usr/local/bin`; on Windows `yt-dlp` must be on `PATH` (restart Siphon after installing).

## Project layout

```
src/lib.rs            format choices and yt-dlp argument building (shared, unit-tested)
src/main.rs           siphon command-line tool
src/bin/siphon-gui/   the GUI (egui / eframe); shots.rs renders the README screenshots
src/bin/tomp4.rs      batch converter to MP4
bundle.sh             builds the macOS .app bundle
installer/            Windows installer script (Inno Setup)
assets/               app icon (make-icon.py regenerates it)
```

## Development

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

Regenerate the README screenshots (renders the app's own pixels at 2x, no window chrome):

```bash
SIPHON_SHOT_DIR=docs cargo run --release --features screenshots --bin siphon-gui
```

CI runs the same checks and builds the app bundle on every push (plus a non-blocking Windows check). Pushing a tag like `v0.1.0` builds a macOS `.dmg` and a Windows setup `.exe` and attaches both to a GitHub release.

## Legal

Download only content you have the right to save. Downloading may violate a site's Terms of Service; you are responsible for how you use this tool. This project is not affiliated with YouTube, Google or any other site.

## License

[MIT](LICENSE)
