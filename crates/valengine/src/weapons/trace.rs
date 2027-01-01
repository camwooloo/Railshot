//! Measurement: where everything shows, frame by frame, in the lines the original writes. Only tests ask for it.
use crate::render::renderer::Camera;
use crate::skeleton::{Matrix, times};
use crate::weapons::draw::{Placed, chain, scaled};
use crate::weapons::pose::globals;
use crate::weapons::weapon::{Item, Weapon};
use std::fmt::Write;

fn in_view(w: &Matrix, cam: &Camera, eye: &Matrix) -> [f32; 3] {
    let p = [w[12] - cam.eye.x, w[13] - cam.eye.y, w[14] - cam.eye.z];
    std::array::from_fn(|a| p[0] * eye[a * 4] + p[1] * eye[a * 4 + 1] + p[2] * eye[a * 4 + 2])
}

/// A place in the space of another.
fn inside(r: &Matrix, e: &Matrix) -> [f32; 3] {
    let w = [r[12] - e[12], r[13] - e[13], r[14] - e[14]];
    std::array::from_fn(|a| w[0] * e[a * 4] + w[1] * e[a * 4 + 1] + w[2] * e[a * 4 + 2])
}

fn put(r: &mut String, name: &str, all: &[f32]) {
    if !name.is_empty() {
        let _ = write!(r, " | {name}");
    }
    for x in all {
        let _ = write!(r, " {x}");
    }
}

impl Weapon {
    pub(super) fn write_trace(&mut self, item: &Item, at: &Placed, cam: &Camera) {
        let weapon = item.model(1);
        let view = |m: &Matrix| in_view(m, cam, &at.eye);
        let mut sight = [0.0; 3];
        for p in item.pieces().1 {
            if let (Some(o), Some(st)) = (weapon.bone(&p.bone), p.model.bone("ScopeTarget")) {
                let g = globals(&p.model, &self.aim_pose(p, false));
                sight = view(&chain(&[
                    &g[st],
                    &scaled(p.scale),
                    &at.weapon[o],
                    &at.world_a,
                ]));
                break;
            }
        }
        let action = if self.action.is_empty() {
            "-"
        } else {
            self.action
        };
        let mut r = format!("{} {} {}", self.t_step, self.aim, self.shots);
        put(&mut r, "", &sight);
        let root = times(&at.weapon[0], &at.world_a);
        if self.short_trace {
            // only what moves the screen: sight, weapon, camera and zoom
            let c = self.camera();
            let d = |l: usize, e: usize| {
                let (g, eye) = (&root, &at.eye);
                57.3 * (g[l * 4] * eye[e * 4]
                    + g[l * 4 + 1] * eye[e * 4 + 1]
                    + g[l * 4 + 2] * eye[e * 4 + 2])
            };
            put(&mut r, "", &view(&root));
            put(&mut r, "", &[d(0, 0), d(0, 1), d(0, 2), d(1, 1)]);
            put(&mut r, "", &[c.vertical, c.lateral, self.zoom()]);
            let _ = writeln!(
                r,
                " {} {} {} {action}",
                i32::from(at.in_lens),
                at.fov,
                cam.fov_h
            );
            self.write(&r);
            return;
        }
        let arms = item.model(0);
        let e = &at.socket;
        let left = &at.arms[arms.bone("L_Hand").unwrap_or(0)];
        put(&mut r, "", &inside(left, e));
        let _ = write!(r, " {action}");
        put(&mut r, "", &self.turned);
        for p in item.pieces().1 {
            if let Some(o) = weapon.bone(&p.bone) {
                put(&mut r, &p.bone, &view(&times(&at.weapon[o], &at.world_a)));
            }
        }
        let z = view(&root);
        put(&mut r, "root", &z);
        for a in 0..3 {
            let mut m = scaled(1.0);
            m[12 + a] = 10.0;
            let t = view(&times(&m, &root));
            put(&mut r, "", &[t[0] - z[0], t[1] - z[1], t[2] - z[2]]);
        }
        put(&mut r, "left", &view(&times(left, &at.world_b)));
        // the right hand in weapon space: still while the grip does not change
        if let Some(h) = arms.bone("R_Hand") {
            put(&mut r, "right", &inside(&at.arms[h], e));
        }
        // the whole left hand, finger by finger, in weapon space
        if let Some(h) = arms.bone("L_Hand") {
            let mut of = vec![false; at.arms.len()];
            for o in h..at.arms.len() {
                if o == h || usize::try_from(arms.parents[o]).is_ok_and(|p| of[p]) {
                    of[o] = true;
                    put(
                        &mut r,
                        &format!("m:{}", arms.names[o]),
                        &inside(&at.arms[o], e),
                    );
                }
            }
        }
        for (n, g) in weapon.names.iter().zip(&at.weapon).skip(1) {
            let first = &at.weapon[0];
            let all = [
                g[12] - first[12],
                g[13] - first[13],
                g[14] - first[14],
                g[0] * 10.0,
                g[5] * 10.0,
            ];
            put(&mut r, &format!("b:{n}"), &all);
        }
        r.push('\n');
        self.write(&r);
    }

    /// The other weapons, bone by bone, in the space of the view.
    pub(super) fn write_trace_of_others(&mut self, item: &Item, at: &Placed, cam: &Camera) {
        if self.short_trace || self.others.is_empty() {
            return;
        }
        let mut r = format!("others {}", self.t_step);
        let all = item.package(1).others.iter().zip(&self.others);
        for (i, (o, s)) in all.enumerate() {
            for (n, g) in o.model.names.iter().zip(&s.g) {
                let p = in_view(&times(g, &s.world), cam, &at.eye);
                put(&mut r, &format!("o{i}:{n}"), &p);
            }
        }
        r.push('\n');
        self.write(&r);
    }

    fn write(&mut self, line: &str) {
        if let Some(t) = &mut self.trace {
            t.push_str(line);
        }
    }
}
