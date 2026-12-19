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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.drain();
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("YT Downloader");
            ui.add_space(6.0);
            ui.label("Video or playlist links, one per line");
            let idle = !self.running();
            ui.add_enabled_ui(idle, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.urls)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY)
                        .hint_text("https://www.youtube.com/watch?v=…"),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Format");
                    egui::ComboBox::from_id_salt("fmt")
                        .width(360.0)
                        .selected_text(self.fmt.label())
                        .show_ui(ui, |ui| {
                            for f in Format::ALL {
                                ui.selectable_value(&mut self.fmt, f, f.label());
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Cookies");
                    egui::ComboBox::from_id_salt("cookies")
                        .width(160.0)
                        .selected_text(self.cookies.unwrap_or("none"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.cookies, None, "none");
                            for b in BROWSERS {
                                ui.selectable_value(&mut self.cookies, Some(b), b);
                            }
                        });
                    ui.weak("Pick your browser if YouTube says \"confirm you're not a bot\".");
                });
                ui.horizontal(|ui| {
                    ui.label("Save to");
                    ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(360.0));
                    if ui.button("Choose…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            self.dir = p.display().to_string();
                        }
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if idle {
                    if ui.button("Download").clicked() {
                        self.start(&ctx);
                    }
                } else if ui.button("Stop").clicked() {
                    self.stop();
                }
                if ui.button("Open folder").clicked() {
                    let _ = std::process::Command::new("open").arg(&self.dir).spawn();
                }
            });
            ui.add_space(8.0);
            ui.add(egui::ProgressBar::new(self.pct).show_percentage());
            ui.label(&self.status);
            ui.separator();
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for l in &self.log {
                        ui.monospace(l);
                    }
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
        Box::new(|_| {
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
