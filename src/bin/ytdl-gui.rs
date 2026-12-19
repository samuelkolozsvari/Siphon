use eframe::egui;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::{thread, time::Duration};
use ytdl::{args_for, ytdlp, Format, BROWSERS};

enum Msg {
    Line(String),
    Done,
}

type Shared = Arc<Mutex<Option<Child>>>;

struct App {
    urls: String,
    fmt: Format,
    cookies: Option<&'static str>,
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
    tx: mpsc::Sender<Msg>,
    child: Shared,
    cancel: Arc<AtomicBool>,
    ctx: egui::Context,
) {
    for url in urls {
        if cancel.load(Relaxed) {
            break;
        }
        let spawned = ytdlp()
            .arg("--newline")
            .args(args_for(&url, &dir, fmt, cookies))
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
        thread::spawn(move || worker(urls, dir, fmt, cookies, tx, child, cancel, ctx));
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
                        self.status = l;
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

const ACCENT: egui::Color32 = egui::Color32::from_rgb(10, 132, 255);
const DANGER: egui::Color32 = egui::Color32::from_rgb(255, 69, 58);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 179, 64);
const LOG_BG: egui::Color32 = egui::Color32::from_rgb(22, 22, 24);

/// Window/card fills per theme: (window, card).
fn surfaces(dark: bool) -> (egui::Color32, egui::Color32) {
    if dark {
        (
            egui::Color32::from_rgb(30, 30, 32),
            egui::Color32::from_rgb(44, 44, 48),
        )
    } else {
        (egui::Color32::from_rgb(242, 242, 247), egui::Color32::WHITE)
    }
}

fn theme(ctx: &egui::Context) {
    use egui::{FontFamily, FontId, TextStyle::*};
    for t in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(t, |s| {
            let dark = t == egui::Theme::Dark;
            let (bg, card) = surfaces(dark);
            s.text_styles = [
                (Heading, FontId::new(24.0, FontFamily::Proportional)),
                (Body, FontId::new(14.0, FontFamily::Proportional)),
                (Button, FontId::new(14.0, FontFamily::Proportional)),
                (Small, FontId::new(12.0, FontFamily::Proportional)),
                (Monospace, FontId::new(12.0, FontFamily::Monospace)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(10.0, 8.0);
            s.spacing.button_padding = egui::vec2(14.0, 6.0);
            s.spacing.interact_size.y = 28.0;
            let v = &mut s.visuals;
            v.panel_fill = bg;
            v.window_fill = card;
            v.extreme_bg_color = if dark {
                LOG_BG
            } else {
                egui::Color32::from_rgb(235, 235, 240)
            };
            v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
            v.selection.stroke = egui::Stroke::new(1.0, ACCENT);
            v.hyperlink_color = ACCENT;
            let (line, hover) = if dark {
                (
                    egui::Color32::from_rgb(64, 64, 70),
                    egui::Color32::from_rgb(70, 70, 76),
                )
            } else {
                (
                    egui::Color32::from_rgb(210, 210, 218),
                    egui::Color32::from_rgb(232, 232, 238),
                )
            };
            let w = &mut v.widgets;
            w.noninteractive.bg_stroke = egui::Stroke::new(1.0, line);
            for (x, fill) in [
                (
                    &mut w.inactive,
                    if dark {
                        line
                    } else {
                        egui::Color32::from_rgb(228, 228, 234)
                    },
                ),
                (&mut w.hovered, hover),
                (&mut w.active, hover),
            ] {
                x.bg_fill = fill;
                x.weak_bg_fill = fill;
                x.bg_stroke = egui::Stroke::NONE;
                x.corner_radius = 8.into();
            }
            w.noninteractive.corner_radius = 8.into();
            w.open.corner_radius = 8.into();
            w.hovered.expansion = 0.0;
            w.active.expansion = 0.0;
            v.window_corner_radius = 12.into();
        });
    }
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let (_, fill) = surfaces(ui.visuals().dark_mode);
    egui::Frame::new()
        .fill(fill)
        .corner_radius(12)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .inner_margin(14)
        .show(ui, add)
        .inner
}

fn button(text: &str, fill: egui::Color32) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text)
            .strong()
            .color(egui::Color32::WHITE),
    )
    .fill(fill)
    .min_size(egui::vec2(120.0, 36.0))
}

fn log_color(l: &str) -> egui::Color32 {
    if l.starts_with("ERROR") || l.contains("cannot run") {
        DANGER
    } else if l.starts_with("WARNING") {
        WARN
    } else {
        egui::Color32::from_gray(170)
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.drain();
        let ctx = ui.ctx().clone();
        let dark = ui.visuals().dark_mode;
        let frame = egui::Frame::new()
            .fill(surfaces(dark).0)
            .inner_margin(egui::Margin::symmetric(20, 16));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.heading(egui::RichText::new("YT Downloader").strong());
                ui.label(
                    egui::RichText::new("Download video, audio and playlists from 1000+ sites")
                        .weak(),
                );
            });
            let idle = !self.running();
            card(ui, |ui| {
                ui.add_enabled_ui(idle, |ui| {
                    ui.label(egui::RichText::new("Links").strong());
                    ui.add(
                        egui::TextEdit::multiline(&mut self.urls)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::same(8))
                            .hint_text("Paste video or playlist links, one per line (YouTube, Vimeo, TikTok, X, SoundCloud…)"),
                    );
                    ui.add_space(2.0);
                    egui::Grid::new("opts")
                        .num_columns(2)
                        .spacing([14.0, 10.0])
                        .show(ui, |ui| {
                            ui.label("Format");
                            egui::ComboBox::from_id_salt("fmt")
                                .width(240.0)
                                .selected_text(self.fmt.label())
                                .show_ui(ui, |ui| {
                                    for f in Format::ALL {
                                        ui.selectable_value(&mut self.fmt, f, f.label());
                                    }
                                });
                            ui.end_row();
                            ui.label("Cookies");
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
                                        .weak(),
                                )
                                .on_hover_text(
                                    "Pick your browser if a site asks you to sign in or prove you're not a bot.",
                                );
                            });
                            ui.end_row();
                            ui.label("Save to");
                            ui.horizontal(|ui| {
                                let w = (ui.available_width() - 100.0).max(120.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.dir)
                                        .desired_width(w)
                                        .margin(egui::Margin::symmetric(8, 5)),
                                );
                                if ui.button("Choose…").clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                        self.dir = p.display().to_string();
                                    }
                                }
                            });
                            ui.end_row();
                        });
                });
            });
            ui.horizontal(|ui| {
                if idle {
                    if ui.add(button("Download", ACCENT)).clicked() {
                        self.start(&ctx);
                    }
                } else if ui.add(button("Stop", DANGER)).clicked() {
                    self.stop();
                }
                if ui
                    .add(egui::Button::new("Open folder").min_size(egui::vec2(110.0, 36.0)))
                    .clicked()
                {
                    let _ = std::process::Command::new("open").arg(&self.dir).spawn();
                }
            });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let bar = if self.failed && idle { DANGER } else { ACCENT };
                ui.add(
                    egui::ProgressBar::new(self.pct)
                        .desired_height(10.0)
                        .corner_radius(5)
                        .fill(bar),
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.status).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", self.pct * 100.0))
                                .small()
                                .strong(),
                        );
                    });
                });
            });
            egui::Frame::new()
                .fill(LOG_BG)
                .corner_radius(12)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .inner_margin(12)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            if self.log.is_empty() {
                                ui.label(
                                    egui::RichText::new("Output from yt-dlp will appear here.")
                                        .monospace()
                                        .color(egui::Color32::from_gray(110)),
                                );
                            }
                            for l in &self.log {
                                ui.label(egui::RichText::new(l).monospace().color(log_color(l)));
                            }
                        });
                });
        });
    }
}

fn main() -> eframe::Result {
    let dir = format!("{}/Movies/ytdl", std::env::var("HOME").unwrap_or_default());
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([620.0, 560.0])
            .with_min_inner_size([480.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "YT Downloader",
        opts,
        Box::new(|cc| {
            theme(&cc.egui_ctx);
            Ok(Box::new(App {
                urls: String::new(),
                fmt: Format::Mkv,
                cookies: None,
                failed: false,
                dir,
                rx: None,
                child: Default::default(),
                cancel: Default::default(),
                log: vec![],
                pct: 0.0,
                status: "Ready.".into(),
            }))
        }),
    )
}
