//! The weapon on display, as the Collection shows it: turned to be seen from the side, whatever way its file has it.
use crate::math::{DEGREES, Vec3, vec3};
use crate::render::model::Model;
use crate::render::renderer::{Camera, Light, Renderer};
use crate::skeleton::{Matrix, times, transform_point};
use crate::weapons::draw::{chain, scaled};
use crate::weapons::pose::{corners, globals};
use crate::weapons::weapon::{Display, SideView, Weapon, id_of};

type OnIt<'a> = (&'a Model, Vec<Matrix>);

/// The box around everything that was added.
struct Around {
    low: [f32; 3],
    high: [f32; 3],
}

impl Around {
    fn add(&mut self, (least, most): (Vec3, Vec3), w: &Matrix) {
        for p in corners(least, most) {
            let p = transform_point(p, w);
            for (e, x) in [p.x, p.y, p.z].into_iter().enumerate() {
                self.low[e] = self.low[e].min(x);
                self.high[e] = self.high[e].max(x);
            }
        }
    }

    fn size(&self, e: usize) -> f32 {
        self.high[e] - self.low[e]
    }
}

/// The longest side goes across the screen, with the muzzle or the tip to the left as in the pictures of the game, and the second one up.
/// `on_it`: silencer, scope.
fn side_of(m: &Model, g: &[Matrix], muzzle: Option<usize>, on_it: &[OnIt]) -> SideView {
    let mut all = Around {
        low: [1e9; 3],
        high: [-1e9; 3],
    };
    // a chain hangs out of the picture: only what it holds is framed
    let size_of = |b: usize| {
        let d = m.boxes[b].1 - m.boxes[b].0;
        d.x.max(d.y).max(d.z)
    };
    let largest = (0..m.boxes.len()).map(size_of).fold(0.0f32, f32::max);
    // a bone without vertices
    let is_empty = |b: &(Vec3, Vec3)| b.0.x > b.1.x;
    let mut hangs = false;
    for (b, (g, size)) in g.iter().zip(&m.boxes).enumerate() {
        let w = times(&m.inverse[b], g);
        // or hidden
        if is_empty(size) || w[0] * w[0] + w[1] * w[1] + w[2] * w[2] < 0.01 {
            continue;
        }
        if m.names[b].starts_with("Chain") && size_of(b) < largest {
            hangs = true;
            continue;
        }
        all.add(*size, &w);
    }
    for (m, g) in on_it {
        for ((g, size), inverse) in g.iter().zip(&m.boxes).zip(&m.inverse) {
            if !is_empty(size) {
                all.add(*size, &times(inverse, g));
            }
        }
    }
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| all.size(*b).total_cmp(&all.size(*a)));
    let [across, up, away] = order;
    // the hand holds a knife at the origin, and the muzzle of a gun is its far end
    let middle = (all.low[across] + all.high[across]) / 2.0;
    let tip = muzzle.map_or(middle, |o| g[o][12 + across] - middle);
    let mut t: Matrix = [0.0; 16];
    t[across * 4 + 1] = if tip > 0.0 { -1.0 } else { 1.0 };
    t[up * 4 + 2] = 1.0;
    // the third side goes where nothing is mirrored
    let even = (across + 1) % 3 == up;
    t[away * 4] = if even { 1.0 } else { -1.0 } * t[across * 4 + 1];
    t[15] = 1.0;
    for e in 0..3 {
        for c in 0..3 {
            t[12 + c] -= (all.low[e] + all.high[e]) / 2.0 * t[e * 4 + c];
        }
    }
    let room = if hangs { 1.5 } else { 1.0 };
    SideView {
        turned: t,
        half: vec3(
            all.size(away) / 2.0,
            all.size(across) / 2.0 * room,
            all.size(up) / 2.0 * room,
        ),
    }
}

impl Weapon {
    /// The weapon by itself, where `d` says.
    #[allow(clippy::too_many_arguments)]
    pub fn display(
        &mut self,
        v: &mut Renderer,
        cam: &Camera,
        light: &Light,
        air: Vec3,
        sun: Vec3,
        d: &Display,
        dt: f32,
    ) {
        if self.item.is_none() {
            return;
        }
        if !self.action.is_empty() {
            // it was born being drawn
            self.cut(true);
            for e in &mut self.splice {
                e.clear();
            }
            self.asked_fx.clear();
            self.action_fx = "";
            self.shown_bullets = 99;
            self.shown_magazine = true;
        }
        self.shown_hold = false; // the spare magazine waits out of the view of the hands
        self.t_step += dt;
        self.t_rest += dt;
        self.t_idle += dt;
        self.dt_fx = dt;
        self.run(dt);
        if let Some(s) = self.skin() {
            s.fx().walk(dt);
        }
        self.display = Some(*d);
        self.draw(v, cam, light, air, 1.0, sun);
        self.display = None;
    }

    /// Those of a pair go one under the other.
    pub(super) fn see_side(&mut self, ga: &[Matrix]) {
        let Some(item) = self.item.clone() else {
            return;
        };
        let p = item.package(1);
        self.seen_of = id_of(p);
        let weapon = item.model(1);
        let mut on_it: Vec<OnIt> = Vec::new();
        for p in item.pieces().1 {
            let Some(o) = weapon.bone(&p.bone) else {
                continue;
            };
            let mut g = globals(&p.model, &self.aim_pose(p, false));
            for g in &mut g {
                *g = chain(&[g, &scaled(p.scale), &ga[o]]);
            }
            on_it.push((&p.model, g));
        }
        let muzzle = if item.num().knife.exists {
            None
        } else {
            weapon.bone("Muzzle")
        };
        let mut sides = vec![side_of(weapon, ga, muzzle, &on_it)];
        for (o, s) in p.others.iter().zip(&self.others) {
            sides.push(side_of(&o.model, &s.g, None, &[]));
        }
        // much smaller than the first, it is a piece the hands put away, such as the shrunken staff: it is not shown
        let least = sides[0].half.y * 0.4;
        for s in sides.iter_mut().skip(1).filter(|s| s.half.y < least) {
            *s = SideView::default();
        }
        let mut seen = Vec3::default();
        let (mut tall, mut shown) = (0.0, 0);
        for s in sides.iter().filter(|s| s.half.y > 0.0) {
            shown += 1;
            seen = vec3(seen.x.max(s.half.x), seen.y.max(s.half.y), 0.0);
            tall += 2.0 * s.half.z;
        }
        let gap = seen.y * 0.12;
        seen.z = (tall + gap * (shown - 1) as f32) / 2.0;
        let mut top = seen.z;
        for s in sides.iter_mut().filter(|s| s.half.y > 0.0) {
            s.turned[14] += top - s.half.z;
            top -= 2.0 * s.half.z + gap;
        }
        self.sides = sides;
        self.seen = seen;
    }

    pub(super) fn on_display(&self, cam: &Camera, aspect: f32) -> Matrix {
        let d = self.display.unwrap_or_default();
        let y = (cam.fov_h * DEGREES / 2.0).tan() * 9.0 / 16.0;
        let x = y * aspect;
        let away = (self.seen.y / (d.wide * x)).max(self.seen.z / (d.tall * y)) + self.seen.x;
        let (st, ct) = d.turn.sin_cos();
        let (sl, cl) = d.lift.sin_cos();
        let at = cam.eye + vec3(away, d.x * x * away, d.y * y * away);
        #[rustfmt::skip]
        let turn = [
            ct, st, 0.0, 0.0,
            -st, ct, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        #[rustfmt::skip]
        let lift = [
            cl, 0.0, sl, 0.0,
            0.0, 1.0, 0.0, 0.0,
            -sl, 0.0, cl, 0.0,
            at.x, at.y, at.z, 1.0,
        ];
        times(&turn, &lift)
    }
}
