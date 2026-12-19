use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const USAGE: &str =
    "usage: tomp4 <file-or-dir>...   (dirs are scanned recursively; .mp4 written next to source)";
const EXTS: [&str; 5] = ["mkv", "webm", "mov", "avi", "m4v"];

fn codec(file: &Path, stream: &str) -> String {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            stream,
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(file)
        .output();
    out.map(|o| {
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    })
    .unwrap_or_default()
}

// Copy streams QuickTime-compatible already (h264/aac); otherwise re-encode near-losslessly.
fn convert(src: &Path) -> bool {
    let dst = src.with_extension("mp4");
    if dst.exists() {
        eprintln!("skip (exists): {}", dst.display());
        return true;
    }
    let v: &[&str] = if codec(src, "v:0") == "h264" {
        &["-c:v", "copy"]
    } else {
        &[
            "-c:v", "libx264", "-crf", "14", "-preset", "slow", "-pix_fmt", "yuv420p",
        ]
    };
    let a: &[&str] = if codec(src, "a:0") == "aac" {
        &["-c:a", "copy"]
    } else {
        &["-c:a", "aac", "-b:a", "320k"]
    };
    // write to .part so a crash never leaves a truncated .mp4 that later gets skipped
    let tmp = src.with_extension("mp4.part");
    let ok = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-stats", "-y", "-i"])
        .arg(src)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-map_metadata",
            "0",
            "-map_chapters",
            "0",
        ])
        .args(v)
        .args(a)
        .args(["-movflags", "+faststart", "-f", "mp4"])
        .arg(&tmp)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        std::fs::rename(&tmp, &dst).is_ok()
    } else {
        let _ = std::fs::remove_file(&tmp);
        eprintln!("failed: {}", src.display());
        false
    }
}

fn collect(p: &Path, out: &mut Vec<PathBuf>) {
    if p.is_dir() {
        let mut es: Vec<_> = std::fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        es.sort();
        es.iter().for_each(|e| collect(e, out));
    } else if p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTS.contains(&e.to_lowercase().as_str()))
    {
        out.push(p.to_path_buf());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" {
        eprintln!("{USAGE}");
        exit(2)
    }
    let mut files = vec![];
    args.iter().for_each(|a| collect(Path::new(a), &mut files));
    if files.is_empty() {
        eprintln!("no convertible files found");
        exit(1)
    }
    let failed = files.iter().filter(|f| !convert(f)).count();
    exit(if failed > 0 { 1 } else { 0 });
}
