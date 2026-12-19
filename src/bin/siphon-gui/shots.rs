//! Dev-only screenshot renderer: draws demo states offscreen-free of window chrome, at native
//! resolution, with antialiased rounded corners, and writes PNGs into the given directory.
use super::*;
use std::path::PathBuf;

const SAMPLE_URLS: &str = "https://vimeo.com/76979871\nhttps://www.youtube.com/playlist?list=PLxxxxxxxxxxxxxxxx\nhttps://soundcloud.com/artist/album-name";

/// (file name, light theme, downloading)
const SCENES: [(&str, bool, bool); 3] = [
    ("gui-main", false, false),
    ("gui-downloading", false, true),
    ("gui-light", true, false),
];

struct Shots {
    app: App,
    out: PathBuf,
    scene: usize,
    frame: u32,
    _tx: Option<mpsc::Sender<Msg>>,
    shot_rx: Option<mpsc::Receiver<std::sync::Arc<egui::ColorImage>>>,
}

pub fn run(out: PathBuf) -> eframe::Result {
    std::fs::create_dir_all(&out).expect("create output dir");
    eframe::run_native(
        APP_NAME,
        native_options(),
        Box::new(move |cc| {
            Ok(Box::new(Shots {
                app: App::new(&cc.egui_ctx),
                out,
                scene: 0,
                frame: 0,
                _tx: None,
                shot_rx: None,
            }))
        }),
    )
}

impl Shots {
    fn setup(&mut self, ctx: &egui::Context) {
        let (_, light, downloading) = SCENES[self.scene];
        ctx.set_theme(if light {
            egui::ThemePreference::Light
        } else {
            egui::ThemePreference::Dark
        });
        let mut app = App::new(ctx);
        app.urls = SAMPLE_URLS.into();
        app.dir = "~/Movies/Siphon".into();
        if downloading {
            let (tx, rx) = mpsc::channel();
            self._tx = Some(tx);
            app.rx = Some(rx);
            app.fmt = Format::Mp4;
            app.pct = 0.43;
            app.status = "[download]  43.4% of  312.40MiB at  8.91MiB/s ETA 00:20".into();
            app.log = [
                "[vimeo] Extracting URL: https://vimeo.com/76979871",
                "[vimeo] 76979871: Downloading webpage",
                "[vimeo] 76979871: Downloading JSON metadata",
                "WARNING: [vimeo] Unable to download thumbnail: retrying",
                "[info] 76979871: Downloading 1 format(s): 1080p+hls-audio",
                "[download] Destination: ~/Movies/Siphon/Sample video.mp4",
            ]
            .map(String::from)
            .into();
        } else {
            self._tx = None;
        }
        self.app = app;
    }

    fn write_png(&self, img: &egui::ColorImage) {
        let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32);
        let mut out = image::RgbaImage::new(w, h);
        // native window corner radius is ~10pt; match it with an antialiased alpha mask
        let r = 10.0 * (w as f32 / 620.0).max(1.0);
        for (x, y, px) in out.enumerate_pixels_mut() {
            let c = img.pixels()[(y * w + x) as usize];
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (r - fx).max(fx - (w as f32 - r)).max(0.0);
            let dy = (r - fy).max(fy - (h as f32 - r)).max(0.0);
            let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            *px = image::Rgba([c.r(), c.g(), c.b(), (cover * 255.0) as u8]);
        }
        let path = self.out.join(format!("{}.png", SCENES[self.scene].0));
        out.save(&path).expect("write png");
        println!("wrote {}", path.display());
    }
}

impl eframe::App for Shots {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.scene >= SCENES.len() {
            return; // closing
        }
        if self.frame == 0 {
            self.setup(&ctx);
        }
        self.app.ui(ui, frame);
        self.frame += 1;
        if self.frame == 8 {
            let (tx, rx) = mpsc::channel();
            ctx.request_screenshot(move |img| {
                let _ = tx.send(img);
            });
            self.shot_rx = Some(rx);
        }
        let shot = self.shot_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(img) = shot {
            self.write_png(&img);
            self.shot_rx = None;
            self.scene += 1;
            self.frame = 0;
            if self.scene == SCENES.len() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        ctx.request_repaint();
    }
}
