use siphon::{args_for, ytdlp, Format};
use std::process::exit;

const USAGE: &str = "usage: siphon [-f mkv|mp4|mp4max|m4a|mp3] [-o DIR] [-c safari|chrome|firefox|brave|edge] <video-or-playlist-url>...";

fn die() -> ! {
    eprintln!("{USAGE}");
    exit(2)
}

fn main() {
    let (mut fmt, mut cookies, mut dir, mut urls) = (
        Format::Mkv,
        None,
        format!(
            "{}/Movies/Siphon",
            std::env::var("HOME").unwrap_or(".".into())
        ),
        vec![],
    );
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-f" => {
                fmt = it
                    .next()
                    .and_then(|s| Format::parse(&s))
                    .unwrap_or_else(|| die())
            }
            "-c" => cookies = Some(it.next().unwrap_or_else(|| die())),
            "-o" => dir = it.next().unwrap_or_else(|| die()),
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            _ => urls.push(arg),
        }
    }
    if urls.is_empty() {
        die()
    }

    for url in &urls {
        match ytdlp()
            .args(args_for(url, &dir, fmt, cookies.as_deref()))
            .status()
        {
            Ok(s) if s.success() => {}
            Ok(s) => eprintln!("yt-dlp failed for {url}: {s}"),
            Err(e) => {
                eprintln!("cannot run yt-dlp ({e}). install: brew install yt-dlp ffmpeg");
                exit(1)
            }
        }
    }
}
