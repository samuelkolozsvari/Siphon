use siphon::{args_for, clean_name, section, ytdlp, Format};
use std::process::exit;

const USAGE: &str = "usage: siphon [-f mkv|mp4|mp4max|m4a|mp3] [-o DIR] [-c safari|chrome|firefox|brave|edge] [--start T] [--end T] [--name NAME] <video-or-playlist-url>...";

fn die() -> ! {
    eprintln!("{USAGE}");
    exit(2)
}

fn main() {
    let (mut fmt, mut cookies, mut dir, mut urls) =
        (Format::Mkv, None, siphon::default_dir(), vec![]);
    let (mut start, mut end, mut name) = (String::new(), String::new(), String::new());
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
            "--start" => start = it.next().unwrap_or_else(|| die()),
            "--end" => end = it.next().unwrap_or_else(|| die()),
            "--name" => name = it.next().unwrap_or_else(|| die()),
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
    let name = clean_name(&name);
    let sect = section(&start, &end).unwrap_or_else(|e| {
        eprintln!("{e}");
        exit(2)
    });

    if !siphon::ensure_tools(&mut |l| eprintln!("{l}")) {
        eprintln!(
            "could not set up yt-dlp and ffmpeg. install: winget install yt-dlp.yt-dlp Gyan.FFmpeg"
        );
        exit(1)
    }
    for url in &urls {
        match ytdlp()
            .args(args_for(
                url,
                &dir,
                fmt,
                cookies.as_deref(),
                sect.as_deref(),
                name.as_deref(),
            ))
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
