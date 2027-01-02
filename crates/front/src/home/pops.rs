//! The small windows over a page: settings, search, export, import, projects, AI's work, and all choices of a dial.

use super::frame::{Frame, Shown, Spot};
use super::*;

/// A line in one of them.
type Line = (&'static str, Option<Shown>, String, String, Do);

fn line(path: &'static str, name: &str, about: &str, what: Do) -> Line {
    (path, None, name.into(), about.into(), what)
}

impl Home {
    pub(super) fn pops(&mut self, ui: &mut Ui, all: Rect, m: &Frame, time: f64, wish: &mut Option<Do>) {
        let Some(pop) = self.pop else { return };
        let c = self.colours;
        let lines = self.lines(pop);
        let listed = 98.0 + lines.len() as f32 * 70.0;
        // Below the button it belongs to, but always inside the window.
        let hang = |h: &Self, key: &str, width: f32, height: f32| {
            let b = h.under.get(key).copied().unwrap_or(Rect::from_center_size(all.center_top() + vec2(0.0, 60.0), Vec2::ZERO));
            let x = (b.right() - width).clamp(all.left() + 20.0, all.right() - width - 20.0);
            let y = (b.bottom() + 12.0).min(all.bottom() - height - 20.0);
            Rect::from_min_size(pos2(x, y), vec2(width, height))
        };
        let high = all.height() - 250.0;
        let r = match pop {
            Pop::Settings if m.spot == Spot::Home => Rect::from_min_max(pos2(all.right() - 600.0, all.top() + 92.0), pos2(all.right() - 44.0, all.bottom() - 128.0)),
            Pop::Settings => Rect::from_min_max(pos2(all.left() + RAIL + 14.0, all.bottom() - 20.0 - high - 60.0), pos2(all.left() + RAIL + 570.0, all.bottom() - 20.0)),
            Pop::Search => Rect::from_min_size(pos2(all.center().x - 340.0, all.top() + 92.0), vec2(680.0, (110.0 + self.found().len() as f32 * 72.0).min(high))),
            Pop::Export => hang(self, "export", 430.0, listed),
            Pop::Import => hang(self, "import", 430.0, listed),
            Pop::Projects => hang(self, "projects", 470.0, listed),
            Pop::Work => hang(self, "work", 430.0, listed),
            Pop::Clips => {
                let height = (self.clips_height() + 104.0).min(all.height() - 108.0);
                hang(self, "clips", 960.0, height)
            }
            Pop::Pick(i) => {
                let middle = (all.left() + RAIL + all.right()) * 0.5;
                Rect::from_min_size(pos2(middle - 480.0, all.top() + 88.0), vec2(960.0, self.grid_height(i) + 104.0))
            }
        };
        let come = look::glide(((time - self.pop_since) / 0.24) as f32 + 0.2);
        if come < 1.0 {
            ui.ctx().request_repaint();
        }
        let r = r.translate(vec2(0.0, (1.0 - come) * -12.0));
        egui::Area::new(Id::unique("small window")).order(egui::Order::Foreground).fixed_pos(r.min).constrain(false).show(ui.ctx(), |ui| {
            ui.set_opacity(come);
            ui.allocate_rect(r, Sense::click_and_drag());
            let p = ui.painter().clone();
            look::shadow(&p, &c, r, 32.0, 28, 90, 0.3);
            p.rect_filled(r, look::round(32.0), c.panel);
            let (title, about): (&str, &str) = match pop {
                Pop::Settings => ("Settings", ""),
                Pop::Search => {
                    let q = Rect::from_min_size(r.min + Vec2::splat(18.0), vec2(r.width() - 36.0, 62.0));
                    self.search_field(ui, q);
                    self.results(ui, Rect::from_min_max(q.left_bottom(), r.max - Vec2::splat(18.0)), wish);
                    return;
                }
                Pop::Export => ("Export", "The same game, made for where people play it."),
                Pop::Import => ("Import", "Bring in what you already have."),
                Pop::Projects => ("Open a project", "A double click on a .railshot file opens it too."),
                Pop::Work => ("AI at work", "This button goes away when the work is done."),
                Pop::Clips => ("What AI changed", "Press one to open its video. The newest clips of this project."),
                Pop::Pick(i) => (self.dial_name(i), "You can also turn the dial with the mouse wheel."),
            };
            let words = if pop == Pop::Export { format!("{title} {}", self.title()) } else { title.into() };
            look::short(&p, r.min + vec2(26.0, 36.0), &words, 20.0, 600.0, c.ink, r.width() - 84.0);
            if !about.is_empty() {
                look::text(&p, r.min + vec2(26.0, 62.0), Align2::LEFT_CENTER, about, 15.0, 400.0, c.muted);
            }
            match pop {
                Pop::Settings => {
                    if look::round_button(ui, &c, "Close the settings", pos2(r.right() - 36.0, r.top() + 36.0), 38.0, icon::CLOSE, Some(c.fill)).clicked() {
                        self.pop = None;
                    }
                    let area = Rect::from_min_max(r.min + vec2(18.0, 68.0), r.max - vec2(14.0, 18.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            // The bar for scrolling gets a little room at the right.
                            let r = Rect::from_min_size(ui.cursor().min, vec2(area.width() - 10.0, area.height()));
                            let end = self.settings_list(ui, r, wish);
                            ui.allocate_space(vec2(r.width(), end - r.top()));
                        });
                    });
                }
                Pop::Clips => self.clip_grid(ui, Rect::from_min_max(r.min + vec2(24.0, 88.0), r.max - vec2(24.0, 12.0)), wish),
                Pop::Pick(i) => self.grid(ui, Rect::from_min_max(r.min + vec2(24.0, 88.0), r.max - vec2(24.0, 12.0)), i),
                _ => {
                    for (i, (path, shown, name, about, what)) in lines.into_iter().enumerate() {
                        let q = Rect::from_min_size(pos2(r.left() + 14.0, r.top() + 84.0 + i as f32 * 70.0), vec2(r.width() - 28.0, 66.0));
                        if self.row_with(ui, q, path, shown.as_ref(), &name, &about, false) {
                            *wish = Some(what);
                            self.pop = None;
                        }
                    }
                }
            }
        });
        let beside = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !r.contains(m)));
        if beside {
            (self.shut, self.pop) = (self.pop, None);
        }
    }

    fn lines(&self, pop: Pop) -> Vec<Line> {
        match pop {
            // A game with Roblox's own scripts only runs there.
            Pop::Export if self.roblox => vec![line(icon::CUBE, "Roblox", "A file for Roblox Studio, or straight to Roblox", Do::Want(Want::Export { roblox: true }))],
            Pop::Export => vec![
                line(icon::DOWNLOAD, "Windows program", "For friends, or for Steam", Do::Want(Want::Export { roblox: false })),
                line(icon::CUBE, "Roblox", "A Roblox place, with its scripts and settings", Do::Want(Want::Export { roblox: true })),
            ],
            Pop::Import => vec![
                line(icon::CUBE, "Model", "GLB, glTF, FBX, OBJ, STL or a 3D Builds export", Do::Import),
                line(icon::IMPORT, "Unreal Engine game", "Your own, with levels, models and materials", Do::Desk(Desk::Unreal)),
                line(icon::BLOCKS, "Roblox place", "An .rbxl or .rbxlx file", Do::Want(Want::BringRoblox)),
                line(icon::MOTION, "Recorded movement", "For anybody with arms and legs", Do::Want(Want::BringMotion)),
            ],
            Pop::Projects => {
                let now = project::now();
                let known = self.recent.iter().filter(|r| r.folder != self.project).take(5);
                let mut all: Vec<Line> = known
                    .map(|r| {
                        let name = if self.demo { r.folder.display().to_string() } else { project::name(&r.folder) };
                        (icon::FOLDER, Some(Shown::Scene(r.folder.clone(), r.scene.clone())), name, upper(&project::ago(r.time, now)), Do::Project(r.folder.clone()))
                    })
                    .collect();
                all.push(line(icon::SEARCH, "Find another one", "A file that ends in .railshot", Do::File));
                all.push(line(icon::FOLDER, "Open or make one in a folder", "An empty folder becomes a new project", Do::Folder));
                all
            }
            Pop::Work => {
                let tests = self.watcher.as_ref().map(Watcher::now).unwrap_or_default();
                let busy = tests.iter().filter(|t| t.entry.busy()).take(5);
                let mut all: Vec<Line> = busy
                    .map(|t| {
                        let what = [&t.entry.about, &t.scene, &t.entry.name].into_iter().find(|w| !w.is_empty()).cloned().unwrap_or_default();
                        let doing = if t.doing.is_empty() { "Getting ready".into() } else { upper(&t.doing) };
                        (for_words(&t.doing), None, doing, format!("Trying out: {what}"), Do::WatchOne(t.entry.pid))
                    })
                    .collect();
                all.push(line(icon::EYE, "Watch live", "Large pictures of everything it tries", Do::Watch));
                all
            }
            _ => vec![],
        }
    }
}
