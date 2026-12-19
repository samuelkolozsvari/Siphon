# Siphon

[![CI](https://github.com/samuelkolozsvari/YT-downloader/actions/workflows/ci.yml/badge.svg)](https://github.com/samuelkolozsvari/YT-downloader/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Siphon is a native macOS app, written in Rust, for downloading videos and playlists in the highest quality available. It works with YouTube and every other site [yt-dlp supports](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md) (Vimeo, TikTok, X, SoundCloud, Twitch, Reddit and well over a thousand more). It comes with a small GUI and a command-line tool, and uses [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [ffmpeg](https://ffmpeg.org) under the hood.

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

## Requirements

- macOS 11 or newer
- [Homebrew](https://brew.sh), then:

```bash
brew install yt-dlp ffmpeg
```

Keep `yt-dlp` up to date (`brew upgrade yt-dlp`). YouTube changes often and old versions break.

## Install

Build the app from source (needs a [Rust toolchain](https://rustup.rs)):

```bash
git clone https://github.com/samuelkolozsvari/YT-downloader.git
cd YT-downloader
./bundle.sh --install     # builds "Siphon.app" and copies it to /Applications
```

Without `--install` the app is left in `target/Siphon.app`.

The app is only ad-hoc signed. If macOS blocks the first launch, right-click the app, choose **Open**, and confirm.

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

**"cannot run yt-dlp"** — install the tools with `brew install yt-dlp ffmpeg`. The app looks in `/opt/homebrew/bin` and `/usr/local/bin`.

## Project layout

```
src/lib.rs            format choices and yt-dlp argument building (shared, unit-tested)
src/main.rs           siphon command-line tool
src/bin/siphon-gui/   the GUI (egui / eframe); shots.rs renders the README screenshots
src/bin/tomp4.rs      batch converter to MP4
bundle.sh             builds the macOS .app bundle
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

CI runs the same checks and builds the app bundle on every push. Pushing a tag like `v0.1.0` publishes a zipped Apple-silicon build as a GitHub release.

## Legal

Download only content you have the right to save. Downloading may violate a site's Terms of Service; you are responsible for how you use this tool. This project is not affiliated with YouTube, Google or any other site.

## License

[MIT](LICENSE)
