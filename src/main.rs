#![cfg_attr(windows, windows_subsystem = "windows")]
mod core;
mod web;
use eframe::egui::{self, Color32, RichText};
use std::{path::PathBuf, sync::mpsc, thread};

const INK: Color32 = Color32::from_rgb(28, 33, 48);
const PAPER: Color32 = Color32::from_rgb(232, 236, 244);
const MINT: Color32 = Color32::from_rgb(126, 224, 190);

enum Msg { Games(Vec<(u64, String)>), Icon(core::Icon, egui::ColorImage), Done, Error(String) }

#[derive(Default)]
struct App {
    key: String,
    folder: Option<PathBuf>,
    query: String,
    games: Vec<(u64, String)>,
    icons: Vec<(core::Icon, egui::TextureHandle)>,
    chosen: Option<usize>,
    rx: Option<mpsc::Receiver<Msg>>,
    status: String,
    online: bool,
}

impl App {
    /// Search by name, or load one specific match when `game` is given.
    fn search(&mut self, ctx: &egui::Context, game: Option<u64>) {
        if !self.online && self.key.trim().is_empty() {
            self.status = "Paste your SteamGridDB API key first.".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (key, query, ctx) = (self.key.trim().to_owned(), self.query.clone(), ctx.clone());
        let online = self.online;
        self.rx = Some(rx);
        self.icons.clear();
        self.chosen = None;
        if game.is_none() || online { self.games.clear(); }
        self.status = "Searching…".into();
        thread::spawn(move || {
            let send = |m| { let _ = tx.send(m); ctx.request_repaint(); };
            let show = |found: core::Res<Option<(core::Icon, image::RgbaImage)>>| {
                // A broken file should not stop the rest of the list.
                if let Ok(Some((icon, img))) = found {
                    let size = [img.width() as usize, img.height() as usize];
                    send(Msg::Icon(icon, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw())));
                }
            };
            let run = || -> core::Res<()> {
                if online {
                    // Download eight at a time so results appear quickly.
                    for batch in web::search(&query)?.chunks(8).take(5) {
                        let found: Vec<_> = thread::scope(|s| {
                            let jobs: Vec<_> = batch.iter().map(|url| s.spawn(move || web::fetch(url).ok().flatten())).collect();
                            jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect()
                        });
                        for icon in found { show(Ok(Some(icon))); }
                    }
                    return Ok(());
                }
                let id = match game {
                    Some(id) => id,
                    None => {
                        let games = core::games(&key, &query)?;
                        let first = games.first().ok_or("No game found. Edit the name and search again.")?.0;
                        send(Msg::Games(games));
                        first
                    }
                };
                for url in core::icon_urls(&key, id)?.into_iter().take(40) { show(core::fetch(&url)); }
                Ok(())
            };
            match run() { Ok(()) => send(Msg::Done), Err(e) => send(Msg::Error(e.to_string())) }
        });
    }

    fn own_image(&mut self) {
        let Some(folder) = &self.folder else { return };
        let Some(file) = rfd::FileDialog::new().add_filter("PNG or ICO", &["png", "ico"]).pick_file() else { return };
        self.status = match std::fs::read(file).ok().map(|data| web::convert(&data)) {
            Some(Ok(Some((icon, _)))) => match core::apply(folder, &icon) {
                Ok(()) => "Icon applied. Explorer may take a moment to show it.".into(),
                Err(e) => format!("Could not apply the icon: {e}"),
            },
            Some(Ok(None)) => "That image has no transparency. Choose another one.".into(),
            _ => "Could not read that image.".into(),
        };
    }

    fn receive(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Games(g) => self.games = g,
                Msg::Icon(icon, img) => {
                    let tex = ctx.load_texture("icon", img, Default::default());
                    self.icons.push((icon, tex));
                }
                Msg::Done => self.status = if self.icons.is_empty() {
                    "No transparent icons found. Try another name or source.".into()
                } else { "Pick an icon.".into() },
                Msg::Error(e) => self.status = e,
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive(ctx);
        egui::CentralPanel::default().frame(egui::Frame::none().fill(INK).inner_margin(28.0)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 14.0);
            ui.label(RichText::new("ICON").size(40.0).strong().color(PAPER));
            ui.horizontal(|ui| {
                ui.label("API key");
                if ui.add(egui::TextEdit::singleline(&mut self.key).password(true)).lost_focus() {
                    core::save_key(&self.key);
                }
                ui.hyperlink_to("Get a free key", "https://www.steamgriddb.com/profile/preferences/api");
            });
            let label = match &self.folder {
                Some(f) => f.display().to_string(),
                None => "Choose a game folder".into(),
            };
            let slot = egui::Button::new(RichText::new(label).size(18.0).color(INK)).fill(MINT).rounding(14.0);
            if ui.add_sized([ui.available_width(), 72.0], slot).clicked() {
                if let Some(f) = rfd::FileDialog::new().pick_folder() {
                    self.query = f.file_name().map(|n| core::clean(&n.to_string_lossy())).unwrap_or_default();
                    self.folder = Some(f);
                    self.search(ctx, None);
                }
            }
            if self.folder.is_none() { return; }
            ui.horizontal(|ui| {
                let edit = ui.text_edit_singleline(&mut self.query);
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Search").clicked() || enter { self.search(ctx, None); }
                if ui.button("Use my own image").clicked() { self.own_image(); }
            });
            let before = self.online;
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.online, false, "SteamGridDB");
                ui.radio_value(&mut self.online, true, "Web");
            });
            if before != self.online { self.search(ctx, None); }
            let mut pick = None;
            ui.horizontal_wrapped(|ui| {
                for (id, name) in self.games.iter().take(5) {
                    if ui.button(name).clicked() { pick = Some(*id); }
                }
            });
            if pick.is_some() { self.search(ctx, pick); }
            ui.horizontal(|ui| {
                if self.status.ends_with('…') { ui.spinner(); }
                ui.label(&self.status);
            });
            egui::ScrollArea::vertical().max_height(ui.available_height() - 60.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, (_, tex)) in self.icons.iter().enumerate() {
                        let img = egui::Image::new(tex).fit_to_exact_size(egui::vec2(72.0, 72.0));
                        let button = egui::ImageButton::new(img).selected(self.chosen == Some(i));
                        if ui.add(button).clicked() { self.chosen = Some(i); }
                    }
                });
            });
            if let (Some(i), Some(folder)) = (self.chosen, &self.folder) {
                let apply = egui::Button::new(RichText::new("Apply icon").color(INK)).fill(MINT);
                if ui.add_sized([160.0, 40.0], apply).clicked() {
                    self.status = match core::apply(folder, &self.icons[i].0) {
                        Ok(()) => "Icon applied. Explorer may take a moment to show it.".into(),
                        Err(e) => format!("Could not apply the icon: {e}"),
                    };
                }
            }
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([620.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native("ICON", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(App { key: core::load_key(), ..Default::default() }))
    }))
}
