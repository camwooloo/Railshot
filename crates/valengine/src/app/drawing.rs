//! The 3D image of the frame.
use crate::abilities::view::Walks;
use crate::app::App;
use crate::app::combat::BONES;
use crate::bots::draw::Around as AroundBots;
use crate::math::up;
use crate::render::air_light::BELOW_EYES;
use crate::render::renderer::{Finish, Light};
use crate::spike::view::Frame;
use crate::weapons::impacts::Around;
use wgpu::TextureView;

impl App {
    /// `advance`: effects only move while playing.
    pub(super) fn render_world(&mut self, window: &TextureView, advance: bool) {
        let light = Light::default();
        let now = self.seconds_drawn();
        let (v, view) = (&mut self.v, self.camera);
        if let Some(s) = &mut self.scene {
            s.draw(v, &view, &light, now);
        } else if let Some(r) = &mut self.fight.rhythm {
            r.draw(v, &mut self.painter, &view, light.exposure, now.into());
        } else {
            v.draw(&self.level.blocks, &view, &light);
        }
        if let Some(s) = self.sign.as_ref().filter(|_| self.scene.is_none()) {
            s.draw(v, &view, light.exposure, self.time as f32);
        }
        let marks = self.marks_of_deathmatch();
        if !marks.is_empty() {
            self.v.draw_more(&marks, &view, &light);
        }
        let v = &mut self.v;
        let sun = self.level.sun;
        let dt = if advance { self.dt } else { 0.0 };
        // the built-in rooms reflect what the weapons do
        let reflection = match &self.scene {
            Some(s) => s.reflection.clone(),
            None => self.weapon.reflection().cloned(),
        };
        let active = {
            let living = self.fight.bots.rules.living as usize;
            (self.fight.look.as_ref()).is_some_and(|l| l.agents.ready(living))
                && self.mode.has_bots(&self.settings)
        };
        let f = &mut self.fight;
        if active && let Some(l) = &mut f.look {
            l.highlight.on = self.settings.outline > 0.0;
            l.highlight.color = self.settings.outline_color as usize;
            let around = AroundBots {
                light: &light,
                world: self.level.world(),
                sun: self.level.has_sun().then_some(sun),
                sun_way: sun,
                air: &self.level.air,
                reflection: reflection.as_ref(),
                scene: self.scene.as_ref(),
                defuser: self.spike_view.as_ref().map(|s| s.look.defuser()),
                now,
                dt,
            };
            l.draw(v, &f.bots, f.alpha, &view, &around);
        }
        let air = self.level.air.at(view.eye - up(BELOW_EYES));
        let mut frame = Frame {
            cam: &view,
            light: &light,
            air,
            sun_visible: self.sun_visible,
            sun,
            reflection: reflection.as_ref(),
            now,
            dt,
            left_handed: false,
        };
        let stands = f.bots.fallen.is_none();
        let edits = self.editor.is_some();
        let uses = self.abilities.is_some()
            && !edits
            && !self.level.is_menu
            && self.level.screen.is_none();
        let kit = self.abilities.as_ref().filter(|_| uses);
        if let Some(s) = &mut self.spike_view {
            s.draw_solid(v, &frame);
        }
        if let (Some(_), Some(a)) = (kit, &mut self.ability_view) {
            a.draw_solid(v, &frame);
        }
        // what one sees through goes over the solid things behind it
        if let Some(s) = &mut self.scene {
            s.draw_translucent(v);
            if let Some(g) = &self.glass {
                g.draw(v, &view, self.level.sun);
            }
            if let Some(s) = &self.sign {
                s.draw(v, &view, light.exposure, self.time as f32);
            }
        }
        let around = Around {
            light: &light,
            air,
            sun_visible: self.sun_visible,
            sun,
            reflection: reflection.as_ref(),
            now,
            dt,
        };
        let (bots, alpha) = (&f.bots, f.alpha);
        let carrier = |rider: i32| {
            let b = bots.list.get((rider / BONES) as usize)?;
            if !b.alive {
                return None;
            }
            (bots.bones(b, alpha).get((rider % BONES) as usize)).copied()
        };
        f.impacts.draw(v, &view, &around, &carrier);
        if let Some(s) = &mut self.spike_view {
            s.draw(v, &frame);
        }
        if let (Some(k), Some(a)) = (kit, &mut self.ability_view) {
            a.draw(v, &frame, k.kit(), self.shown.pos);
        }
        if let (Some(k), Some(o)) = (kit, &mut self.own_view) {
            o.draw(v, &frame, k.kit(), f.alpha);
        }
        frame.left_handed = self.settings.left_handed > 0.0;
        let hands = self.weapon.hands.clone();
        let in_hand = kit.filter(|k| k.takes_hands());
        if let (Some(t), Some(h), Some(s), true) = (
            self.defuse.since,
            &hands,
            &mut self.spike_view,
            stands && !edits,
        ) {
            let spike = self.fight.drill.as_mut().and_then(|d| d.spike());
            let progress = spike.map_or(0.0, |s| s.progress());
            s.draw_hands(v, &frame, h, t, self.defuse.leaves, progress);
        } else if let (Some(k), Some(h), Some(a), true) =
            (in_hand, &hands, &mut self.ability_view, stands)
        {
            let walks = Walks {
                pace: self.hands_pace,
                slowly: self.slowly || self.player.height < self.movement.height - 1.0,
                on_ground: self.player.on_ground,
            };
            a.draw_hands(v, &frame, h, k.kit(), walks);
        } else if stands && !edits && !self.level.is_menu {
            let by = if self.hand == 2 {
                &mut self.knife
            } else {
                &mut self.weapon
            };
            by.draw(v, &view, &light, air, self.sun_visible, sun);
        } else {
            let by = if self.hand == 2 {
                &mut self.knife
            } else {
                &mut self.weapon
            };
            by.unseen();
        }
        frame.left_handed = false;
        if let (Some(_), Some(a), true) = (kit, &mut self.ability_view, stands) {
            a.draw_over(v, &frame);
        }
        self.render_showcase(&light);
        // Bloom is off, as on VALORANT's low graphics. Only the space of the rhythm mode, which is ours, has it, and not in front of the video.
        let rhythm = self.fight.rhythm.as_ref();
        let bloom = match rhythm {
            Some(r) if !r.shows_video() => light.bloom,
            _ => 0.0,
        };
        let finish = if rhythm.is_some() && !self.ui.menu_open {
            Finish::Soft
        } else {
            Finish::Game
        };
        let shows = self.shows_banner() && !edits && !self.level.is_menu;
        let v = &mut self.v;
        v.close(window, light.exposure, finish, bloom);
        if let (true, Some(b)) = (shows, &mut self.fight.banner) {
            b.draw(v, window, self.time);
        }
    }
}
