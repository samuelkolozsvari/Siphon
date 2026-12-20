// no console window behind the GUI on Windows release builds
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use siphon::{args_for, clean_name, section, ytdlp, Format, BROWSERS};
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::{thread, time::Duration};

enum Msg {
    Line(String),
    Done,
}

type Shared = Arc<Mutex<Option<Child>>>;

struct App {
    urls: String,
    fmt: Format,
    cookies: Option<&'static str>,
    start: String,
    end: String,
    name: String,
    dir: String,
    rx: Option<mpsc::Receiver<Msg>>,
    child: Shared,
    cancel: Arc<AtomicBool>,
    log: Vec<String>,
    pct: f32,
    status: String,
    failed: bool,
}

fn pump<R: Read + Send + 'static>(
    r: R,
    tx: mpsc::Sender<Msg>,
    ctx: egui::Context,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for l in BufReader::new(r).lines().map_while(Result::ok) {
            let _ = tx.send(Msg::Line(l));
            ctx.request_repaint();
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn worker(
    urls: Vec<String>,
    dir: String,
    fmt: Format,
    cookies: Option<&'static str>,
    section: Option<String>,
    name: Option<String>,
    tx: mpsc::Sender<Msg>,
    child: Shared,
    cancel: Arc<AtomicBool>,
    ctx: egui::Context,
) {
    let started = std::time::SystemTime::now() - Duration::from_secs(2);
    let mut say = |l: &str| {
        let _ = tx.send(Msg::Line(l.to_string()));
        ctx.request_repaint();
    };
    if !siphon::ensure_tools(&mut say) {
        say("Could not set up yt-dlp and ffmpeg. Install them with: winget install yt-dlp.yt-dlp Gyan.FFmpeg");
        let _ = tx.send(Msg::Done);
        ctx.request_repaint();
        return;
    }
    for url in urls {
        if cancel.load(Relaxed) {
            break;
        }
        let spawned = ytdlp()
            .arg("--newline")
            .args(args_for(
                &url,
                &dir,
                fmt,
                cookies,
                section.as_deref(),
                name.as_deref(),
            ))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut c = match spawned {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Msg::Line(format!(
                    "cannot run yt-dlp ({e}). Install: brew install yt-dlp ffmpeg"
                )));
                break;
            }
        };
        let readers = [
            pump(c.stdout.take().unwrap(), tx.clone(), ctx.clone()),
            pump(c.stderr.take().unwrap(), tx.clone(), ctx.clone()),
        ];
        *child.lock().unwrap() = Some(c);
        loop {
            match child.lock().unwrap().as_mut().map(|c| c.try_wait()) {
                Some(Ok(None)) => {}
                _ => break,
            }
            thread::sleep(Duration::from_millis(100));
        }
        *child.lock().unwrap() = None;
        readers.into_iter().for_each(|r| {
            let _ = r.join();
        });
    }
    if cancel.load(Relaxed) {
        let _ = tx.send(Msg::Line("Stopped. Saving what was downloaded…".into()));
        let made = siphon::salvage(&dir, started);
        let msg = if made.is_empty() {
            "Nothing playable to save yet.".to_string()
        } else {
            made.iter()
                .map(|p| format!("Saved partial: {}", p.display()))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let _ = tx.send(Msg::Line(msg));
    }
    let _ = tx.send(Msg::Done);
    ctx.request_repaint();
}

impl App {
    fn running(&self) -> bool {
        self.rx.is_some()
    }

    fn start(&mut self, ctx: &egui::Context) {
        let urls: Vec<String> = self
            .urls
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        if urls.is_empty() {
            self.status = "Paste at least one link.".into();
            return;
        }
        let sect = match section(&self.start, &self.end) {
            Ok(s) => s,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let name = clean_name(&self.name);
        if name.is_some() && urls.len() > 1 {
            self.status = "A custom name works with one link at a time.".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel.store(false, Relaxed);
        self.log.clear();
        self.pct = 0.0;
        self.failed = false;
        self.status = "Starting…".into();
        let (dir, fmt, cookies, child, cancel, ctx) = (
            self.dir.clone(),
            self.fmt,
            self.cookies,
            self.child.clone(),
            self.cancel.clone(),
            ctx.clone(),
        );
        thread::spawn(move || worker(urls, dir, fmt, cookies, sect, name, tx, child, cancel, ctx));
    }

    fn stop(&mut self) {
        self.cancel.store(true, Relaxed);
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }

    fn drain(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Done => done = true,
                Msg::Line(l) => {
                    let pct = l
                        .strip_prefix("[download]")
                        .and_then(|r| r.split_whitespace().find(|t| t.ends_with('%')))
                        .and_then(|t| t.trim_end_matches('%').parse::<f32>().ok());
                    if let Some(p) = pct {
                        self.pct = p / 100.0;
                        self.status = l.trim_start_matches("[download]").trim().to_string();
                    } else {
                        if l.starts_with("ERROR") {
                            self.failed = true;
                        }
                        self.log.push(l);
                        if self.log.len() > 500 {
                            self.log.remove(0);
                        }
                    }
                }
            }
        }
        if done {
            self.rx = None;
            self.status = if self.cancel.load(Relaxed) {
                "Stopped.".into()
            } else {
                if self.failed {
                    "Finished with errors – see log below.".into()
                } else {
                    self.pct = 1.0;
                    "Finished.".into()
                }
            };
        }
    }
}

// Design: a dubbing-deck "tape counter". Oxide-plum / sage-grey grounds, VU-meter teal,
// New York serif for the name and the counter, SF for text, SF Mono for the log.
// The progress meter is a ruler of ticks that fills like a tape counter.
#[derive(Clone, Copy)]
struct Pal {
    bg: egui::Color32,
    field: egui::Color32,
    line: egui::Color32,
    ink: egui::Color32,
    dim: egui::Color32,
    accent: egui::Color32,
    on_accent: egui::Color32,
    danger: egui::Color32,
    warn: egui::Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: rgb(0x25, 0x1e, 0x21),
            field: rgb(0x2f, 0x26, 0x2a),
            line: rgb(0x47, 0x3a, 0x3f),
            ink: rgb(0xea, 0xdf, 0xd6),
            dim: rgb(0xa3, 0x94, 0x92),
            accent: rgb(0x3f, 0xc1, 0xb0),
            on_accent: rgb(0x10, 0x20, 0x1d),
            danger: rgb(0xf0, 0x73, 0x5c),
            warn: rgb(0xe3, 0xb0, 0x4b),
        }
    } else {
        Pal {
            bg: rgb(0xe6, 0xe9, 0xe4),
            field: rgb(0xf4, 0xf6, 0xf2),
            line: rgb(0xc3, 0xca, 0xc3),
            ink: rgb(0x1e, 0x2a, 0x28),
            dim: rgb(0x61, 0x6d, 0x6a),
            accent: rgb(0x0e, 0x7a, 0x6e),
            on_accent: rgb(0xf4, 0xf6, 0xf2),
            danger: rgb(0xb8, 0x40, 0x2c),
            warn: rgb(0x93, 0x63, 0x0e),
        }
    }
}

fn serif() -> egui::FontFamily {
    egui::FontFamily::Name("serif".into())
}

/// Load macOS system fonts; any missing file silently keeps egui's defaults.
fn fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut load = |key: &str, path: &str, families: &[egui::FontFamily]| {
        if let Ok(bytes) = std::fs::read(path) {
            defs.font_data.insert(
                key.into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            for f in families {
                defs.families
                    .entry(f.clone())
                    .or_default()
                    .insert(0, key.into());
            }
        }
    };
    load("sf", FONT_BODY, &[egui::FontFamily::Proportional]);
    load("sfmono", FONT_MONO, &[egui::FontFamily::Monospace]);
    load("ny", FONT_SERIF, &[serif()]);
    // the serif family falls back to the proportional chain for missing glyphs
    let fallback = defs.families[&egui::FontFamily::Proportional].clone();
    let s = defs.families.entry(serif()).or_default();
    for f in fallback {
        if !s.contains(&f) {
            s.push(f);
        }
    }
    ctx.set_fonts(defs);
}

fn theme(ctx: &egui::Context) {
    use egui::{FontFamily, FontId, TextStyle::*};
    fonts(ctx);
    for t in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(t, |s| {
            let p = pal(t == egui::Theme::Dark);
            s.text_styles = [
                (Heading, FontId::new(27.0, serif())),
                (Body, FontId::new(14.0, FontFamily::Proportional)),
                (Button, FontId::new(14.0, FontFamily::Proportional)),
                (Small, FontId::new(12.0, FontFamily::Proportional)),
                (Monospace, FontId::new(12.0, FontFamily::Monospace)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(10.0, 8.0);
            s.spacing.button_padding = egui::vec2(14.0, 6.0);
            s.spacing.interact_size.y = 30.0;
            let v = &mut s.visuals;
            v.override_text_color = Some(p.ink);
            v.panel_fill = p.bg;
            v.window_fill = p.field;
            v.extreme_bg_color = p.field;
            v.faint_bg_color = p.field;
            v.selection.bg_fill = p.accent.gamma_multiply(0.35);
            v.selection.stroke = egui::Stroke::new(1.0, p.accent);
            v.hyperlink_color = p.accent;
            v.window_corner_radius = 14.into();
            let w = &mut v.widgets;
            w.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.line);
            w.noninteractive.fg_stroke.color = p.ink;
            for (x, stroke) in [
                (&mut w.inactive, p.line),
                (&mut w.hovered, p.dim),
                (&mut w.active, p.accent),
            ] {
                x.bg_fill = p.field;
                x.weak_bg_fill = p.field;
                x.bg_stroke = egui::Stroke::new(1.0, stroke);
                x.fg_stroke.color = p.ink;
                x.expansion = 0.0;
            }
            for x in [
                &mut w.noninteractive,
                &mut w.inactive,
                &mut w.hovered,
                &mut w.active,
                &mut w.open,
            ] {
                x.corner_radius = 10.into();
            }
        });
    }
}

/// Placeholder mark: a tape reel (ring, hub, three spokes) trailing a ribbon of tape.
/// Isolated so the final logo can replace it without touching the layout.
fn draw_logo(ui: &mut egui::Ui, size: f32) {
    let p = pal(ui.visuals().dark_mode);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    // one S-shaped stroke (a siphon hose) ending in a drop; coordinates are on a 96-unit grid
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) / 96.0 * size;
    let w = size * 9.0 / 96.0;
    let stroke = egui::Stroke::new(w, p.ink);
    for pts in [
        [
            at(64.0, 28.0),
            at(60.0, 16.0),
            at(32.0, 18.0),
            at(32.0, 34.0),
        ],
        [
            at(32.0, 34.0),
            at(32.0, 50.0),
            at(64.0, 46.0),
            at(64.0, 62.0),
        ],
        [
            at(64.0, 62.0),
            at(64.0, 78.0),
            at(36.0, 78.0),
            at(32.0, 66.0),
        ],
    ] {
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            pts,
            false,
            egui::Color32::TRANSPARENT,
            stroke,
        ));
    }
    painter.circle_filled(at(64.0, 28.0), w / 2.0, p.ink);
    painter.circle_filled(at(32.0, 68.0), size * 6.0 / 96.0, p.accent);
}

/// The memorable element: a tape-counter ruler. One tick per 2% of progress, every fifth taller.
fn counter(ui: &mut egui::Ui, pct: f32, color: egui::Color32, p: Pal) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 26.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let pitch = 7.0;
    let n = ((w / pitch) as usize).max(10);
    let pitch = w / n as f32;
    let filled = (pct.clamp(0.0, 1.0) * n as f32).round() as usize;
    for i in 0..=n {
        let x = rect.left() + i as f32 * pitch;
        let major = i % 5 == 0;
        let head = filled > 0 && i == filled;
        let h = if head {
            26.0
        } else if major {
            18.0
        } else {
            11.0
        };
        let col = if i <= filled && filled > 0 {
            color
        } else {
            p.line
        };
        painter.line_segment(
            [
                egui::pos2(x, rect.bottom()),
                egui::pos2(x, rect.bottom() - h),
            ],
            egui::Stroke::new(if head { 2.0 } else { 1.0 }, col),
        );
    }
}

fn button(text: &str, fill: egui::Color32, ink: egui::Color32) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text).strong().color(ink))
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .min_size(egui::vec2(124.0, 36.0))
}

fn log_color(l: &str, p: Pal) -> Option<egui::Color32> {
    if l.starts_with("ERROR") || l.contains("cannot run") {
        Some(p.danger)
    } else if l.starts_with("WARNING") {
        Some(p.warn)
    } else {
        None
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.drain();
        let ctx = ui.ctx().clone();
        let p = pal(ui.visuals().dark_mode);
        let frame = egui::Frame::new()
            .fill(p.bg)
            .inner_margin(egui::Margin::symmetric(24, 20));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                draw_logo(ui, 38.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(egui::RichText::new(APP_NAME).heading());
                    ui.label(
                        egui::RichText::new("Video, audio and playlists from 1000+ sites")
                            .small()
                            .color(p.dim),
                    );
                });
            });
            let idle = !self.running();
            ui.add_enabled_ui(idle, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.urls)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::same(10))
                        .hint_text("Paste video or playlist links, one per line (YouTube, Vimeo, TikTok, X, SoundCloud…)"),
                );
                egui::Grid::new("opts")
                    .num_columns(2)
                    .spacing([16.0, 10.0])
                    .show(ui, |ui| {
                        let lab = |ui: &mut egui::Ui, t: &str| {
                            ui.label(egui::RichText::new(t).color(p.dim));
                        };
                        lab(ui, "Format");
                        egui::ComboBox::from_id_salt("fmt")
                            .width(240.0)
                            .selected_text(self.fmt.label())
                            .show_ui(ui, |ui| {
                                for f in Format::ALL {
                                    ui.selectable_value(&mut self.fmt, f, f.label());
                                }
                            });
                        ui.end_row();
                        lab(ui, "Cookies");
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("cookies")
                                .width(130.0)
                                .selected_text(self.cookies.unwrap_or("none"))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.cookies, None, "none");
                                    for b in BROWSERS {
                                        ui.selectable_value(&mut self.cookies, Some(b), b);
                                    }
                                });
                            ui.label(
                                egui::RichText::new("For sign-in or bot checks")
                                    .small()
                                    .color(p.dim),
                            )
                            .on_hover_text(
                                "Pick your browser if a site asks you to sign in or prove you're not a bot.",
                            );
                        });
                        ui.end_row();
                        lab(ui, "Name");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.name)
                                .hint_text("Optional, default is the video title")
                                .desired_width(240.0)
                                .margin(egui::Margin::symmetric(8, 6)),
                        )
                        .on_hover_text(
                            "File name without the extension. Leave empty to use the video's title. For a playlist, each file gets its number added.",
                        );
                        ui.end_row();
                        lab(ui, "Clip");
                        ui.horizontal(|ui| {
                            for (field, hint) in [(&mut self.start, "Start"), (&mut self.end, "End")] {
                                ui.add(
                                    egui::TextEdit::singleline(field)
                                        .hint_text(hint)
                                        .desired_width(70.0)
                                        .margin(egui::Margin::symmetric(8, 6)),
                                );
                            }
                            ui.label(
                                egui::RichText::new("Optional, e.g. 1:30")
                                    .small()
                                    .color(p.dim),
                            )
                            .on_hover_text(
                                "Download only part of each video. Leave both empty for the whole thing. Cuts land on keyframes, so edges can be off by a second or two.",
                            );
                        });
                        ui.end_row();
                        lab(ui, "Save to");
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 100.0).max(120.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.dir)
                                    .desired_width(w)
                                    .margin(egui::Margin::symmetric(8, 6)),
                            );
                            if ui.button("Choose…").clicked() {
                                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                    self.dir = d.display().to_string();
                                }
                            }
                        });
                        ui.end_row();
                    });
            });
            ui.horizontal(|ui| {
                if idle {
                    if ui.add(button("Download", p.accent, p.on_accent)).clicked() {
                        self.start(&ctx);
                    }
                } else if ui.add(button("Stop", p.danger, p.on_accent)).clicked() {
                    self.stop();
                }
                if ui
                    .add(egui::Button::new("Open folder").min_size(egui::vec2(110.0, 36.0)))
                    .clicked()
                {
                    let opener = if cfg!(windows) { "explorer" } else { "open" };
                    let _ = std::process::Command::new(opener).arg(&self.dir).spawn();
                }
            });
            let col = if self.failed && idle { p.danger } else { p.accent };
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    // fixed-width, right-aligned box so the "%" and the details don't move as digits change
                    ui.allocate_ui_with_layout(
                        egui::vec2(58.0, 44.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.0}", self.pct * 100.0))
                                    .font(egui::FontId::new(34.0, serif()))
                                    .color(col),
                            );
                        },
                    );
                    ui.label(
                        egui::RichText::new("%")
                            .font(egui::FontId::new(22.0, serif()))
                            .color(p.dim),
                    );
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(egui::RichText::new(&self.status).small().monospace().color(p.dim)).truncate());
                });
                counter(ui, self.pct, col, p);
            });
            let log_box = egui::Frame::new()
                .fill(p.field)
                .stroke(egui::Stroke::new(1.0, p.line))
                .corner_radius(14)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // padding lives inside the scroll area so the first line is never clipped
                            egui::Frame::new().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.spacing_mut().interact_size.y = 14.0;
                                if self.log.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Output from yt-dlp will appear here.")
                                            .monospace()
                                            .color(p.dim),
                                    );
                                }
                                for l in &self.log {
                                    let tone = log_color(l, p);
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(
                                            egui::vec2(6.0, 14.0),
                                            egui::Sense::hover(),
                                        );
                                        if let Some(t) = tone {
                                            ui.painter().circle_filled(r.center(), 2.5, t);
                                        }
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(l)
                                                    .monospace()
                                                    .color(tone.unwrap_or(p.dim)),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }
                            });
                        });
                });
            // soft fade so a line cut by the scroll edge reads as scrolled, not clipped
            let r = log_box.response.rect.shrink2(egui::vec2(14.0, 1.0)); // clear of the rounded corners
            let (top, bot) = (r.top(), r.top() + 22.0);
            let mut mesh = egui::Mesh::default();
            let clear = p.field.gamma_multiply(0.0);
            for (y, c) in [(top, p.field), (bot, clear)] {
                mesh.colored_vertex(egui::pos2(r.left(), y), c);
                mesh.colored_vertex(egui::pos2(r.right(), y), c);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            ui.painter().add(mesh);
        });
    }
}

// system fonts per OS; a missing file just falls back to egui's built-in fonts
#[cfg(target_os = "macos")]
const FONT_BODY: &str = "/System/Library/Fonts/SFNS.ttf";
#[cfg(target_os = "macos")]
const FONT_MONO: &str = "/System/Library/Fonts/SFNSMono.ttf";
#[cfg(target_os = "macos")]
const FONT_SERIF: &str = "/System/Library/Fonts/NewYork.ttf";
#[cfg(windows)]
const FONT_BODY: &str = "C:/Windows/Fonts/segoeui.ttf";
#[cfg(windows)]
const FONT_MONO: &str = "C:/Windows/Fonts/consola.ttf";
#[cfg(windows)]
const FONT_SERIF: &str = "C:/Windows/Fonts/georgia.ttf";
#[cfg(not(any(target_os = "macos", windows)))]
const FONT_BODY: &str = "";
#[cfg(not(any(target_os = "macos", windows)))]
const FONT_MONO: &str = "";
#[cfg(not(any(target_os = "macos", windows)))]
const FONT_SERIF: &str = "";

pub(crate) const APP_NAME: &str = "Siphon";
const WINDOW_TITLE: &str = "Siphon - Video downloader";

fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            // without this eframe shows its own default icon in the Dock/taskbar at runtime
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
                    .expect("valid icon png"),
            )
            .with_inner_size([620.0, 560.0])
            .with_min_inner_size([480.0, 400.0]),
        ..Default::default()
    }
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        theme(ctx);
        App {
            urls: String::new(),
            fmt: Format::Mkv,
            cookies: None,
            start: String::new(),
            end: String::new(),
            name: String::new(),
            failed: false,
            dir: siphon::default_dir(),
            rx: None,
            child: Default::default(),
            cancel: Default::default(),
            log: vec![],
            pct: 0.0,
            status: "Ready.".into(),
        }
    }
}

// `cargo run --features screenshots --bin siphon-gui` with SIPHON_SHOT_DIR=docs renders the README images.
#[cfg(feature = "screenshots")]
mod shots;

fn main() -> eframe::Result {
    #[cfg(feature = "screenshots")]
    if let Ok(dir) = std::env::var("SIPHON_SHOT_DIR") {
        return shots::run(dir.into());
    }
    eframe::run_native(
        WINDOW_TITLE,
        native_options(),
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
