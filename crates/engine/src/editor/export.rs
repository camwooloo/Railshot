//! The window for turning a project into a game of its own: its name, its icon, how it opens, and what goes along.

use super::widgets::{self as w, Kind, Palette, icon, look};
use super::{Action, Editor};
use crate::doc::Doc;
use crate::render::Quality;
use crate::ship::{self, Form, Made, Opens, Parts, Project, SYMBOLS};
use egui::{Align2, Color32, Key, Order, Rect, Sense, Ui, Vec2, pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError};

/// What the engine does for this window, as all of it reaches beyond it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ship {
    Export,
    /// The game as players will see it, without making it first.
    Try,
    /// The person looks for a picture for the icon.
    ChooseIcon,
    /// The icon is what the editor shows behind this window.
    TakeIcon,
    Show(PathBuf),
    Run(PathBuf),
}

/// An export on its way: from 0 to 1000, and the end of it.
pub type Work = (Arc<AtomicU32>, Receiver<Result<Made, String>>);

pub(super) struct Card {
    project: Project,
    /// As it stands in the project.
    kept: Project,
    picture: Option<(egui::TextureHandle, bool)>,
    scenes: Vec<(String, String)>,
    /// What goes along, or why it can't.
    parts: Result<Parts, String>,
    work: Option<Work>,
    made: Option<Result<Made, String>>,
}

/// Start making the game on a thread of its own. Large projects take a while.
pub fn begin(root: &Path, project: &Project) -> Result<Work, String> {
    let (root, project, from) = (
        root.to_path_buf(),
        project.clone(),
        std::env::current_exe().map_err(|e| e.to_string())?,
    );
    let done = Arc::new(AtomicU32::new(0));
    let (send, get) = std::sync::mpsc::channel();
    let count = done.clone();
    std::thread::spawn(move || drop(send.send(ship::export(&root, &project, &from, &count))));
    Ok((done, get))
}

/// Play the project in a window of its own, as its players will.
pub fn try_out(root: &Path, scene: Option<&str>) -> Result<(), String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new(own);
    c.arg("--as-player").arg("--root").arg(root);
    if let Some(s) = scene {
        c.arg("--scene").arg(s);
    }
    start(&mut c)
}

pub fn start(c: &mut std::process::Command) -> Result<(), String> {
    use std::process::Stdio;
    let mut child = railshot_front::pc::quiet(c)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("the game could not be started: {e}"))?;
    // Somebody has to hear when it ends.
    std::thread::spawn(move || child.wait());
    Ok(())
}

impl Editor {
    pub fn open_export(&mut self, doc: &Doc) -> Result<(), String> {
        let project = Project::of(&doc.root, &doc.scene.name, &doc.file)?;
        let scenes = doc
            .scenes()
            .into_iter()
            .map(|n| (w::spoken(&n), n))
            .collect();
        let mut card = Card {
            kept: Project::load(&doc.root)?.unwrap_or_default(),
            project,
            picture: None,
            scenes,
            parts: Err(String::new()),
            work: None,
            made: None,
        };
        card.count(&doc.root);
        self.export = Some(card);
        Ok(())
    }

    /// Everything that is open is saved, so that the game is what the person sees.
    pub fn before_export(&mut self, doc: &mut Doc) -> Result<Project, String> {
        let card = self.export.as_mut().ok_or("nothing is being exported")?;
        doc.commit();
        if doc.unsaved() {
            doc.save(None)?;
        }
        if doc.desk.unsaved() {
            doc.desk.save()?;
        }
        card.project.save(&doc.root)?;
        card.kept = card.project.clone();
        card.count(&doc.root);
        Ok(card.project.clone())
    }

    pub fn exporting(&mut self, work: Work) {
        if let Some(c) = &mut self.export {
            (c.work, c.made) = (Some(work), None);
        }
    }

    /// There is another icon.
    pub fn new_icon(&mut self) {
        if let Some(c) = &mut self.export {
            (c.picture, c.made) = (None, None);
        }
    }

    pub(super) fn export_card(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let Some(mut card) = self.export.take() else {
            return;
        };
        let (c, all) = (self.colours, ui.ctx().content_rect());
        // Below the menus that open from it.
        let layer = egui::LayerId::new(Order::Foreground, ui.scope_id().with("export"));
        let mut stay = true;
        ui.scope_builder(egui::UiBuilder::new().layer_id(layer).max_rect(all), |ui| {
            let behind = ui.interact(all, ui.scope_id().with("behind"), Sense::click_and_drag());
            let p = ui.painter().clone();
            p.rect_filled(
                all,
                0.0,
                Color32::from_black_alpha(if c.dark { 150 } else { 90 }),
            );
            let r = Rect::from_center_size(
                all.center(),
                vec2(920.0, 690.0).min(all.size() - Vec2::splat(24.0)),
            );
            ui.interact(r, ui.scope_id().with("card"), Sense::click_and_drag());
            look::shadow(&p, &c, r, 32.0, 30, 80, 0.3);
            p.rect_filled(r, look::round(32.0), c.panel);
            stay = card.show(ui, &c, r.shrink2(vec2(28.0, 24.0)), doc, actions);
            stay &= !behind.clicked();
        });
        let menu = egui::Popup::is_any_open(ui.ctx());
        if !menu
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(Key::Escape))
        {
            stay = false;
        }
        // An export goes on to its end, and its window with it.
        if stay || card.work.is_some() {
            self.export = Some(card);
        }
    }
}

impl Card {
    fn count(&mut self, root: &Path) {
        self.parts = ship::parts(root, &self.project);
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        doc: &mut Doc,
        actions: &mut Vec<Action>,
    ) -> bool {
        let p = ui.painter().clone();
        look::tile(
            &p,
            c,
            Rect::from_min_size(r.min, Vec2::splat(40.0)),
            icon::GAMES,
            look::HOT,
        );
        look::text(
            &p,
            r.min + vec2(54.0, 20.0),
            Align2::LEFT_CENTER,
            "Export your game",
            21.0,
            600.0,
            c.ink,
        );
        let close = look::round_button(
            ui,
            c,
            "Close the export",
            pos2(r.right() - 17.0, r.top() + 20.0),
            34.0,
            icon::CLOSE,
            None,
        )
        .clicked();

        let old = self.project.clone();
        let (top, bottom) = (r.top() + 60.0, r.bottom() - 66.0);
        let left = Rect::from_min_max(pos2(r.left(), top), pos2(r.left() + 250.0, bottom));
        let right = Rect::from_min_max(pos2(left.right() + 30.0, top), pos2(r.right(), bottom));
        let busy = self.work.is_some();
        w::column(ui, "export icon", left, |ui| {
            if busy {
                ui.disable();
            }
            self.icon(ui, c, doc, actions);
        });
        w::column(ui, "export settings", right, |ui| {
            if busy {
                ui.disable();
            }
            self.settings(ui, c);
        });
        if self.project != old {
            self.made = None;
            if (&old.symbol, old.color) != (&self.project.symbol, self.project.color) {
                self.picture = None;
            }
            if (&old.start, old.everything) != (&self.project.start, self.project.everything) {
                self.count(&doc.root);
            }
        }
        // Kept as soon as the person pauses, as everything else that isn't a part of a scene.
        let still = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input();
        if still
            && !busy
            && self.project != self.kept
            && self.project.check().is_ok()
            && self.project.save(&doc.root).is_ok()
        {
            self.kept = self.project.clone();
        }
        self.end(
            ui,
            c,
            Rect::from_min_max(pos2(r.left(), bottom + 16.0), r.max),
            doc,
            actions,
        );
        !close
    }

    fn icon(&mut self, ui: &mut Ui, c: &Palette, doc: &Doc, actions: &mut Vec<Action>) {
        let root = &doc.root;
        if self.picture.is_none()
            && let Ok(i) = ship::icon(root, &self.project)
        {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [i.width() as usize, i.height() as usize],
                i.as_raw(),
            );
            self.picture = Some((
                ui.ctx()
                    .load_texture("export icon", image, egui::TextureOptions::LINEAR),
                ship::own_icon(root).is_some(),
            ));
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 176.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, look::round(24.0), c.fill);
        let own = self.picture.as_ref().is_some_and(|i| i.1);
        if let Some((t, _)) = &self.picture {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(
                t.id(),
                Rect::from_center_size(r.center() - vec2(28.0, 0.0), Vec2::splat(128.0)),
                whole,
                Color32::WHITE,
            );
            // As small as on the taskbar, where many icons can't be told apart any more.
            p.image(
                t.id(),
                Rect::from_center_size(
                    pos2(r.right() - 36.0, r.center().y + 48.0),
                    Vec2::splat(32.0),
                ),
                whole,
                Color32::WHITE,
            );
        }
        ui.add_space(4.0);
        if w::wide(ui, c, "Choose a picture", Some(icon::FOLDER), Kind::Plain) {
            actions.push(Action::Ship(Ship::ChooseIcon));
        }
        if w::wide(ui, c, "Use the view behind", Some(icon::SCENE), Kind::Plain) {
            actions.push(Action::Ship(Ship::TakeIcon));
        }
        w::label(ui, c, if own { "Or a symbol instead" } else { "Symbol" });
        let size = (ui.available_width() - 5.0 * 6.0) / 6.0;
        let (r, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), size * 2.0 + 6.0), Sense::hover());
        for (i, (name, path)) in SYMBOLS.into_iter().enumerate() {
            let q = Rect::from_min_size(
                r.min + vec2((i % 6) as f32, (i / 6) as f32) * (size + 6.0),
                Vec2::splat(size),
            );
            let a = look::tap(ui, &format!("Symbol {name}"), q);
            let on = !own && self.project.symbol == name;
            p.rect_filled(
                q,
                look::round(11.0),
                if on {
                    c.main
                } else {
                    look::hover(c, c.fill, look::lit(ui, &a))
                },
            );
            look::icon(
                &p,
                path,
                q.center(),
                17.0,
                1.9,
                if on { c.on_main } else { c.ink },
            );
            look::focus(&p, &a, q.shrink(2.0), 9.0);
            if a.clicked() {
                self.project.symbol = name.into();
                if own {
                    if let Err(e) = ship::drop_icon(root) {
                        actions.push(Action::Note(format!("The icon could not be changed: {e}")));
                    }
                    self.picture = None;
                }
            }
        }
        w::color(
            ui,
            c,
            "Colour",
            "Behind the symbol, and around the icon while the game starts",
            &mut self.project.color,
        );
    }

    fn settings(&mut self, ui: &mut Ui, c: &Palette) {
        let p = &mut self.project;
        let name = p.name.clone();
        if w::text(
            ui,
            c,
            "Name",
            "What players read on the window, in Windows and while it starts",
            &mut p.name,
            "The name of the game",
            "",
        ) && p.program == ship::file_name(&name)
        {
            // The program is called the same until somebody wants it otherwise.
            p.program = ship::file_name(&p.name);
        }
        w::text(
            ui,
            c,
            "Program",
            "The name of the file that players start",
            &mut p.program,
            "The name of the program",
            ".exe",
        );
        w::text(
            ui,
            c,
            "Made by",
            "Windows shows it in the details of the program",
            &mut p.maker,
            "You or your team",
            "",
        );
        w::text(
            ui,
            c,
            "Version",
            "Up to four numbers, such as 1.0 or 1.2.3",
            &mut p.version,
            "1.0",
            "",
        );
        let now = w::spoken(&p.start);
        if let Some(i) = w::list(
            ui,
            c,
            "Starts with",
            "The scene that the game begins with",
            &now,
            &self
                .scenes
                .iter()
                .map(|s| (s.0.clone(), String::new()))
                .collect::<Vec<_>>(),
        ) {
            p.start = self.scenes[i].1.clone();
        }
        w::gap_line(ui, c);
        w::choice(
            ui,
            c,
            "What you get",
            &mut p.form,
            &[
                (Form::OneFile, "One file"),
                (Form::Folder, "A folder, for Steam"),
            ],
        );
        w::switch(
            ui,
            c,
            "Also as a zip file",
            "For sending it to friends. Mail and chat programs often refuse an exe",
            &mut p.zip,
        );
        w::gap_line(ui, c);
        w::choice(
            ui,
            c,
            "Opens",
            &mut p.opens,
            &[
                (Opens::FullScreen, "Full screen"),
                (Opens::Window, "In a window"),
            ],
        );
        w::choice(
            ui,
            c,
            "Quality",
            &mut p.quality,
            &[
                (Quality::Low, "Low"),
                (Quality::Medium, "Medium"),
                (Quality::High, "High"),
                (Quality::Ultra, "Ultra"),
            ],
        );
        w::switch(
            ui,
            c,
            "Follow the screen",
            "VSync: no tearing, but no more pictures a second than the screen shows",
            &mut p.vsync,
        );
        w::switch(
            ui,
            c,
            "Show the FPS",
            "The counter in the corner, as in the editor",
            &mut p.show_fps,
        );
        w::switch(
            ui,
            c,
            "Take everything along",
            "Every scene and file of the project, not only what the first scene leads to. For scripts that put names together by themselves",
            &mut p.everything,
        );
    }

    /// What will happen, what is happening, or what has happened, with the buttons for it.
    fn end(&mut self, ui: &mut Ui, c: &Palette, r: Rect, doc: &Doc, actions: &mut Vec<Action>) {
        let p = ui.painter().clone();
        if let Some((done, get)) = &self.work {
            let part = done.load(Relaxed) as f32 / 1000.0;
            match get.try_recv() {
                Ok(m) => (self.made, self.work) = (Some(m), None),
                Err(TryRecvError::Disconnected) => {
                    (self.made, self.work) = (
                        Some(Err("something went wrong while the game was made".into())),
                        None,
                    )
                }
                Err(TryRecvError::Empty) => {
                    let part =
                        ui.ctx()
                            .animate_value_with_time(ui.scope_id().with("part"), part, 0.2);
                    look::text(
                        &p,
                        pos2(r.left(), r.top() + 8.0),
                        Align2::LEFT_CENTER,
                        "Making your game",
                        15.0,
                        550.0,
                        c.ink,
                    );
                    let bar = Rect::from_min_max(
                        pos2(r.left(), r.top() + 26.0),
                        pos2(r.right(), r.top() + 36.0),
                    );
                    p.rect_filled(bar, look::round(5.0), c.fill);
                    p.rect_filled(
                        Rect::from_min_size(bar.min, vec2((bar.width() * part).max(10.0), 10.0)),
                        look::round(5.0),
                        look::ORANGE,
                    );
                    return ui.ctx().request_repaint();
                }
            }
        }
        let y = r.top() + 4.0;
        let wrong = self.project.check().err().or_else(|| {
            self.parts
                .as_ref()
                .err()
                .cloned()
                .filter(|_| !doc.unsaved())
        });
        let (title, more, bad, from) = if let Some(Ok(m)) = &self.made {
            let (a, q) = look::pill(
                ui,
                c,
                pos2(r.right(), y),
                true,
                46.0,
                Kind::Hot,
                Some(icon::PLAY),
                "Play it",
            );
            if a.clicked() {
                actions.push(Action::Ship(Ship::Run(m.program.clone())));
            }
            let (a, q) = look::pill(
                ui,
                c,
                pos2(q.left() - 8.0, y),
                true,
                46.0,
                Kind::Plain,
                Some(icon::FOLDER),
                "Show the folder",
            );
            if a.clicked() {
                actions.push(Action::Ship(Ship::Show(m.folder.clone())));
            }
            let file = m
                .program
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            (
                format!("{file} is ready"),
                format!(
                    "{} MB{}",
                    m.megabytes,
                    m.notes
                        .first()
                        .map(|n| format!(". {n}"))
                        .unwrap_or_default()
                ),
                false,
                q.left(),
            )
        } else {
            let changes = doc.unsaved() || doc.desk.unsaved();
            let can = wrong.is_none();
            let (a, q) = look::pill(
                ui,
                c,
                pos2(r.right(), y),
                true,
                46.0,
                if can { Kind::Hot } else { Kind::Plain },
                Some(icon::DOWNLOAD),
                if changes { "Save and export" } else { "Export" },
            );
            if a.clicked() && can {
                actions.push(Action::Ship(Ship::Export));
            }
            let (a, q) = look::pill(
                ui,
                c,
                pos2(q.left() - 8.0, y),
                true,
                46.0,
                Kind::Plain,
                Some(icon::PLAY),
                "Play test",
            );
            if a.on_hover_text("The whole game from its start, as players will see it")
                .clicked()
                && can
            {
                actions.push(Action::Ship(Ship::Try));
            }
            let words = match (&self.made, wrong, &self.parts) {
                (Some(Err(e)), _, _) => ("It didn't work".into(), e.clone(), true),
                (_, Some(e), _) => ("Something is missing".into(), e, true),
                (_, _, Ok(p)) => {
                    let scenes = if p.scenes.len() == 1 {
                        "1 scene".into()
                    } else {
                        format!("{} scenes", p.scenes.len())
                    };
                    let more = match p.files.len() - p.scenes.len() {
                        0 => String::new(),
                        1 => " and 1 other file".into(),
                        n => format!(" and {n} other files"),
                    };
                    let about = format!(
                        "{scenes}{more}, {:.1} MB besides the engine",
                        p.bytes as f32 / 1e6
                    );
                    match p.notes.first() {
                        Some(n) => (about, n.clone(), true),
                        None => (
                            about,
                            format!(
                                "It goes to exports/{} in your project",
                                self.project.program
                            ),
                            false,
                        ),
                    }
                }
                (_, _, Err(_)) => (
                    "Ready".into(),
                    format!(
                        "It goes to exports/{} in your project",
                        self.project.program
                    ),
                    false,
                ),
            };
            (words.0, words.1, words.2, q.left())
        };
        let room = from - r.left() - 20.0;
        look::short(
            &p,
            pos2(r.left(), y + 12.0),
            &title,
            15.0,
            550.0,
            c.ink,
            room,
        );
        let g = look::galley(
            &p,
            &more,
            13.0,
            420.0,
            if bad { w::warm(c) } else { c.muted },
            room,
        );
        p.galley(pos2(r.left(), y + 23.0), g, c.muted);
    }
}
