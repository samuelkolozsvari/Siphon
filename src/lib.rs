use std::process::Command;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Mkv,
    Mp4,
    Mp4Max,
    M4a,
    Mp3,
}

impl Format {
    pub const ALL: [Format; 5] = [
        Format::Mkv,
        Format::Mp4,
        Format::Mp4Max,
        Format::M4a,
        Format::Mp3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Format::Mkv => "MKV – best quality, no re-encode",
            Format::Mp4 => "MP4 – h264/aac, no re-encode (usually ≤1080p)",
            Format::Mp4Max => "MP4 – max quality (re-encodes 4K/VP9/AV1, slow)",
            Format::M4a => "M4A – audio only",
            Format::Mp3 => "MP3 – audio only",
        }
    }

    pub fn parse(s: &str) -> Option<Format> {
        Some(match s {
            "mkv" => Format::Mkv,
            "mp4" => Format::Mp4,
            "mp4max" => Format::Mp4Max,
            "m4a" => Format::M4a,
            "mp3" => Format::Mp3,
            _ => return None,
        })
    }
}

/// Home directory (`HOME` on macOS/Linux, `USERPROFILE` on Windows).
pub fn home() -> String {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into())
}

/// Default download folder: ~/Movies/Siphon on macOS, ~/Videos/Siphon elsewhere.
pub fn default_dir() -> String {
    let sub = if cfg!(target_os = "macos") {
        "Movies"
    } else {
        "Videos"
    };
    format!("{}/{sub}/Siphon", home())
}

/// yt-dlp command. macOS: Homebrew dirs go on PATH (apps launched from Finder don't inherit the
/// shell PATH). Windows: no console window flashes up behind the GUI. Needs yt-dlp and ffmpeg installed.
pub fn ytdlp() -> Command {
    #[cfg(target_os = "macos")]
    {
        let exe = ["/opt/homebrew/bin/yt-dlp", "/usr/local/bin/yt-dlp"]
            .into_iter()
            .find(|p| std::path::Path::new(p).exists())
            .unwrap_or("yt-dlp");
        let mut c = Command::new(exe);
        c.env(
            "PATH",
            format!(
                "/opt/homebrew/bin:/usr/local/bin:{}",
                std::env::var("PATH").unwrap_or_default()
            ),
        );
        c
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("yt-dlp");
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Command::new("yt-dlp")
}

/// Browsers yt-dlp can read cookies from; needed when a site (e.g. YouTube) answers "Sign in to confirm you're not a bot".
pub const BROWSERS: [&str; 5] = ["safari", "chrome", "firefox", "brave", "edge"];

pub fn args_for(url: &str, dir: &str, fmt: Format, cookies: Option<&str>) -> Vec<String> {
    // yt-dlp supports ~1800 sites. A YouTube watch link that also carries list= means "just this video";
    // everywhere else we let yt-dlp expand playlists/channels/albums, and the template adds a folder ("." = none) and index prefix only for those.
    let single =
        (url.contains("youtube.com/watch") && url.contains("v=")) || url.contains("youtu.be/");
    let tmpl = format!("{dir}/%(playlist_title|.)s/%(playlist_index&{{}} - |)s%(title)s.%(ext)s");
    let mut a: Vec<&str> = vec![
        "--embed-metadata",
        "--embed-thumbnail",
        "--ignore-errors",
        "--no-overwrites",
    ];
    a.push(if !single {
        "--yes-playlist"
    } else {
        "--no-playlist"
    });
    a.extend(match fmt {
        Format::Mkv => vec!["-f", "bv*+ba/b", "--embed-chapters", "--merge-output-format", "mkv"],
        Format::Mp4 => vec!["-f", "bv*+ba/b", "-S", "vcodec:h264,res,acodec:aac", "--embed-chapters", "--merge-output-format", "mp4"],
        // merge to mkv first (any codec fits), then yt-dlp's ffmpeg step converts to mp4
        Format::Mp4Max => vec![
            "-f", "bv*+ba/b", "--merge-output-format", "mkv", "--recode-video", "mp4",
            "--postprocessor-args", "VideoConvertor:-c:v libx264 -crf 16 -preset medium -pix_fmt yuv420p -c:a aac -b:a 256k",
        ],
        Format::M4a => vec!["-f", "ba[ext=m4a]/ba/b", "-x", "--audio-format", "m4a", "--audio-quality", "0"],
        Format::Mp3 => vec!["-f", "ba/b", "-x", "--audio-format", "mp3", "--audio-quality", "0"],
    });
    let mut a: Vec<String> = a.into_iter().map(String::from).collect();
    if let Some(b) = cookies {
        a.extend(["--cookies-from-browser".into(), b.into()]);
    }
    a.extend(["-o".into(), tmpl, url.into()]);
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlist_detection() {
        let t = |u| args_for(u, "d", Format::Mkv, None).contains(&"--yes-playlist".to_string());
        assert!(t("https://www.youtube.com/playlist?list=PLx"));
        assert!(t("https://vimeo.com/showcase/123"));
        assert!(!t("https://www.youtube.com/watch?v=abc&list=PLx"));
        assert!(!t("https://youtu.be/abc"));
    }
    #[test]
    fn formats() {
        assert!(args_for("u", "d", Format::Mp4, None).contains(&"mp4".to_string()));
        assert!(args_for("u", "d", Format::Mp3, None).contains(&"mp3".to_string()));
        assert!(args_for("u", "d", Format::Mkv, Some("safari"))
            .windows(2)
            .any(|w| w == ["--cookies-from-browser", "safari"]));
        assert_eq!(Format::parse("mp4max"), Some(Format::Mp4Max));
    }
}
