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
    tool("yt-dlp")
}

/// Where Siphon keeps yt-dlp/ffmpeg it downloaded itself (Windows).
#[cfg(windows)]
pub fn tools_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Siphon\\bin")
}

/// Folders where yt-dlp/ffmpeg may live on Windows even when the running app's PATH is stale
/// (a just-installed winget package, per-user or all-users, or one Siphon downloaded itself).
#[cfg(windows)]
fn tool_dirs() -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut v = vec![tools_dir()];
    for (var, rest) in [
        ("LOCALAPPDATA", "Microsoft\\WinGet\\Links"),
        ("ProgramFiles", "WinGet\\Links"),
    ] {
        if let Ok(base) = std::env::var(var) {
            v.push(PathBuf::from(base).join(rest));
        }
    }
    v
}

/// Full path of `name.exe` in those folders or on PATH.
#[cfg(windows)]
fn find_tool(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    tool_dirs()
        .into_iter()
        .chain(std::env::split_paths(&path))
        .map(|d| d.join(format!("{name}.exe")))
        .find(|p| p.exists())
}

/// Windows only: downloads yt-dlp and ffmpeg if they are missing, sending progress lines to `log`.
/// Returns false if that failed. On other systems it does nothing and returns true.
pub fn ensure_tools(log: &mut dyn FnMut(&str)) -> bool {
    #[cfg(windows)]
    {
        use std::io::{BufRead, BufReader};
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        let have = |n: &str| find_tool(n).is_some();
        if have("yt-dlp") && have("ffmpeg") {
            return true;
        }
        let script = include_str!("../installer/install-deps.ps1");
        let child = Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let Ok(mut child) = child else {
            log("Could not run PowerShell to download yt-dlp and ffmpeg.");
            return false;
        };
        let err = child.stderr.take();
        let out = child.stdout.take().unwrap();
        let t = std::thread::spawn(move || {
            err.map(|e| {
                BufReader::new(e)
                    .lines()
                    .map_while(Result::ok)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
        });
        BufReader::new(out)
            .lines()
            .map_while(Result::ok)
            .for_each(|l| log(&l));
        let ok = child.wait().is_ok_and(|s| s.success());
        t.join().unwrap_or_default().iter().for_each(|l| log(l));
        ok
    }
    #[cfg(not(windows))]
    {
        let _ = log;
        true
    }
}

/// ffmpeg, found the same way as yt-dlp.
pub fn ffmpeg() -> Command {
    tool("ffmpeg")
}

fn tool(name: &str) -> Command {
    #[cfg(target_os = "macos")]
    {
        let exe = ["/opt/homebrew/bin", "/usr/local/bin"]
            .map(|d| format!("{d}/{name}"))
            .into_iter()
            .find(|p| std::path::Path::new(p).exists())
            .unwrap_or(name.to_string());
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
        let dirs = tool_dirs();
        let mut c =
            Command::new(find_tool(name).map_or_else(|| name.into(), |p| p.into_os_string()));
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                                       // yt-dlp also needs to find ffmpeg, so give the child the same search folders
        let path = std::env::var("PATH").unwrap_or_default();
        let mut all: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
        all.push(path);
        c.env("PATH", all.join(";"));
        c
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Command::new(name)
}

/// After a Stop: yt-dlp leaves unplayable `.part` files. Remux what was downloaded (video + audio)
/// into `<title> (partial).mkv` and delete the parts. Returns the files made.
pub fn salvage(dir: &str, since: std::time::SystemTime) -> Vec<std::path::PathBuf> {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    let mut dirs = vec![PathBuf::from(dir)];
    if let Ok(rd) = std::fs::read_dir(dir) {
        dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    let mut groups: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for p in rd.flatten().map(|e| e.path()) {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let fresh = p
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t >= since);
            let Some(base) = name.strip_suffix(".part").filter(|_| fresh) else {
                continue;
            };
            // "Title.f401.mp4" -> "Title"; a plain "Title.mp4" is its own group
            let stem = Path::new(base)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(base);
            let stem = match stem.rsplit_once(".f") {
                Some((t, id))
                    if !id.is_empty()
                        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') =>
                {
                    t
                }
                _ => stem,
            };
            groups.entry(d.join(stem)).or_default().push(p);
        }
    }
    let mut made = vec![];
    for (stem, parts) in groups {
        let out = PathBuf::from(format!("{} (partial).mkv", stem.display()));
        let mut c = ffmpeg();
        c.args(["-hide_banner", "-loglevel", "error", "-y"]);
        for p in &parts {
            c.arg("-i").arg(p);
        }
        c.args(["-map", "0"]);
        (1..parts.len()).for_each(|i| {
            c.args(["-map", &i.to_string()]);
        });
        c.args(["-c", "copy"]).arg(&out);
        // ffmpeg exits non-zero on the cut-off last packet but still writes everything before it
        let _ = c.status();
        let ok = out.metadata().is_ok_and(|m| m.len() > 4096);
        if ok {
            parts.iter().for_each(|p| {
                let _ = std::fs::remove_file(p);
            });
            made.push(out);
        } else {
            let _ = std::fs::remove_file(&out);
        }
    }
    made
}

/// Browsers yt-dlp can read cookies from; needed when a site (e.g. YouTube) answers "Sign in to confirm you're not a bot".
pub const BROWSERS: [&str; 5] = ["safari", "chrome", "firefox", "brave", "edge"];

/// "90", "1:30" or "1:02:03" -> seconds.
fn parse_time(t: &str) -> Option<u64> {
    let mut total = 0u64;
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    for p in parts {
        total = total.checked_mul(60)?.checked_add(p.parse::<u64>().ok()?)?;
    }
    Some(total)
}

/// Turns the Start/End fields (either may be empty) into a yt-dlp `--download-sections` value.
/// None = whole video. Cuts land on keyframes, so edges can be off by a second or two.
pub fn section(start: &str, end: &str) -> Result<Option<String>, String> {
    let (start, end) = (start.trim(), end.trim());
    if start.is_empty() && end.is_empty() {
        return Ok(None);
    }
    let s = if start.is_empty() {
        Some(0)
    } else {
        parse_time(start)
    };
    let e = if end.is_empty() {
        Some(u64::MAX)
    } else {
        parse_time(end)
    };
    let (Some(s), Some(e)) = (s, e) else {
        return Err("Use times like 90, 1:30 or 1:02:03.".into());
    };
    if s >= e {
        return Err("End must be after Start.".into());
    }
    let end = if e == u64::MAX {
        "inf".into()
    } else {
        e.to_string()
    };
    Ok(Some(format!("*{s}-{end}")))
}

/// Cleans a user-typed file name (no extension): drops characters that are illegal in file names
/// and escapes `%` for yt-dlp. None if nothing is left, meaning "use the video title".
pub fn clean_name(s: &str) -> Option<String> {
    let s: String = s
        .chars()
        .filter(|c| !"/\\:*?\"<>|".contains(*c) && !c.is_control())
        .collect();
    let s = s.trim().trim_matches('.').replace('%', "%%");
    (!s.is_empty()).then_some(s)
}

pub fn args_for(
    url: &str,
    dir: &str,
    fmt: Format,
    cookies: Option<&str>,
    section: Option<&str>,
    name: Option<&str>,
) -> Vec<String> {
    // yt-dlp supports ~1800 sites. A YouTube watch link that also carries list= means "just this video";
    // everywhere else we let yt-dlp expand playlists/channels/albums, and the template adds a folder ("." = none) and index prefix only for those.
    let single =
        (url.contains("youtube.com/watch") && url.contains("v=")) || url.contains("youtu.be/");
    // a custom name replaces the title; in a playlist each item gets " <index>" so files don't collide
    let tmpl = match name {
        Some(n) => format!("{dir}/{n}%(playlist_index& {{}}|)s.%(ext)s"),
        None => format!("{dir}/%(playlist_title|.)s/%(playlist_index&{{}} - |)s%(title)s.%(ext)s"),
    };
    let mut a: Vec<&str> = vec![
        "--embed-metadata",
        "--embed-thumbnail",
        "--ignore-errors",
        "--no-overwrites",
        // download 8 DASH/HLS fragments at once; the biggest free speedup, no effect on single-file streams
        "-N",
        "8",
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
            "--postprocessor-args", "VideoConvertor:-c:v libx264 -crf 14 -preset veryfast -pix_fmt yuv420p -c:a aac -b:a 256k",
        ],
        Format::M4a => vec!["-f", "ba[ext=m4a]/ba/b", "-x", "--audio-format", "m4a", "--audio-quality", "0"],
        Format::Mp3 => vec!["-f", "ba/b", "-x", "--audio-format", "mp3", "--audio-quality", "0"],
    });
    let mut a: Vec<String> = a.into_iter().map(String::from).collect();
    if let Some(b) = cookies {
        a.extend(["--cookies-from-browser".into(), b.into()]);
    }
    if let Some(s) = section {
        a.extend(["--download-sections".into(), s.into()]);
    }
    a.extend(["-o".into(), tmpl, url.into()]);
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlist_detection() {
        let t = |u| {
            args_for(u, "d", Format::Mkv, None, None, None).contains(&"--yes-playlist".to_string())
        };
        assert!(t("https://www.youtube.com/playlist?list=PLx"));
        assert!(t("https://vimeo.com/showcase/123"));
        assert!(!t("https://www.youtube.com/watch?v=abc&list=PLx"));
        assert!(!t("https://youtu.be/abc"));
    }
    #[test]
    fn formats() {
        assert!(args_for("u", "d", Format::Mp4, None, None, None).contains(&"mp4".to_string()));
        assert!(args_for("u", "d", Format::Mp3, None, None, None).contains(&"mp3".to_string()));
        assert!(args_for("u", "d", Format::Mkv, Some("safari"), None, None)
            .windows(2)
            .any(|w| w == ["--cookies-from-browser", "safari"]));
        assert_eq!(Format::parse("mp4max"), Some(Format::Mp4Max));
    }
    #[test]
    fn names() {
        assert_eq!(clean_name(" a/b:c? "), Some("abc".into()));
        assert_eq!(clean_name("100%"), Some("100%%".into()));
        assert_eq!(clean_name(" .. "), None);
        assert_eq!(clean_name(""), None);
        let a = args_for("u", "d", Format::Mkv, None, None, Some("My clip"));
        assert!(a.contains(&"d/My clip%(playlist_index& {}|)s.%(ext)s".to_string()));
    }
    #[test]
    fn sections() {
        assert_eq!(section("", " "), Ok(None));
        assert_eq!(section("", "1:30"), Ok(Some("*0-90".into())));
        assert_eq!(section("1:02:03", ""), Ok(Some("*3723-inf".into())));
        assert_eq!(section("10", "20"), Ok(Some("*10-20".into())));
        assert!(section("20", "10").is_err());
        assert!(section("5", "5").is_err());
        assert!(section("abc", "").is_err());
        assert!(section("1:2:3:4", "").is_err());
        assert!(args_for("u", "d", Format::Mkv, None, Some("*0-90"), None)
            .windows(2)
            .any(|w| w == ["--download-sections", "*0-90"]));
    }
}
