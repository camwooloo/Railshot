//! Where everything of the weapon is now, and its drawing on screen.
use crate::assets::names;
use crate::math::{DEGREES, Vec3, dot, length, vec3};
use crate::render::model::{Coat, Model, ModelFrame, Painter, Parts};
use crate::render::paint::{MARK_HANDS, MARK_WEAPON, PaintFrame};
use crate::render::renderer::{Camera, Light, Renderer, camera_matrix};
use crate::skeleton::{IDENTITY, Matrix, mirrored, times, transform_point};
use crate::weapons::clip_pose::eye_of;
use crate::weapons::effects::{FxPlace, FxPoint};
use crate::weapons::glows::Doing;
use crate::weapons::hands::{Hands, HandsPose};
use crate::weapons::load::{Package, Piece};
use crate::weapons::particles::{Particles, WhereIs, place_of};
use crate::weapons::particles_draw::{Layer, Own};
use crate::weapons::pose::{INSPECT_STEPS, between, globals, in_socket};
use crate::weapons::weapon::{ARMS_EYE, Item, OtherState, WEAPON_FOV, Weapon, id_of};
use std::collections::BTreeMap;
use std::sync::Arc;

/// While aiming, the file's Fov1P times a correction applies, with the aim point at the distance the weapon declares (AdsForwardOffset). The
/// correction is a reference measurement of the original: three rifles and the Sheriff have their own value, the rest use cos2(Fov1P / 2).
fn aiming_fov(weapon: &str, fov_1p: f32) -> f32 {
    #[allow(clippy::excessive_precision)]
    let m = fov_1p * 0.00872664626;
    let c = m.cos();
    let k = match weapon {
        "Vandal" | "Sheriff" => 0.75,
        "Phantom" => 0.774,
        "Guardian" => 0.955,
        _ => c * c,
    };
    2.0 * (m.tan() * k).atan() * 57.295_78
}

pub(super) fn scaled(s: f32) -> Matrix {
    let mut m = IDENTITY;
    (m[0], m[5], m[10]) = (s, s, s);
    m
}

/// Three matrices, one after the other.
pub(super) fn chain(all: &[&Matrix]) -> Matrix {
    let mut all = all.iter();
    let first = **all.next().expect("something to multiply");
    all.fold(first, |a, b| times(&a, b))
}

/// Named place of a model: a bone, a socket or, unknown, its root.
pub(super) fn place_on(m: &Model, points: &[FxPoint], g: &[Matrix], n: &str) -> Matrix {
    if let Some(o) = m.bone(n) {
        return g[o];
    }
    points
        .iter()
        .filter(|k| k.name.eq_ignore_ascii_case(n))
        .find_map(|k| Some(times(&k.local.matrix(), &g[m.bone(&k.bone)?])))
        .unwrap_or(IDENTITY)
}

/// The bones from the model at rest to the world.
fn posed(m: &Model, g: &[Matrix], world: &Matrix) -> Vec<Matrix> {
    let bones = m.inverse.iter().zip(g);
    bones.map(|(i, g)| times(&times(i, g), world)).collect()
}

/// Where arms and weapon are in this frame.
pub(super) struct Placed {
    pub arms: Vec<Matrix>,
    pub weapon: Vec<Matrix>,
    /// The magazines are pieces of the common weapon even when the skin covers it with its own model: they follow the common pose. On the
    /// RGX, whose own model does not move on reload, the hand came back empty.
    pub common: Vec<Matrix>,
    /// Of the hand that carries the weapon, in arms space.
    pub socket: Matrix,
    /// From arms space to the world, and from weapon space.
    pub world_b: Matrix,
    pub world_a: Matrix,
    pub eye: Matrix,
    /// The eye, mirrored for the left hand.
    pub in_hand: Matrix,
    /// The sight covers the screen.
    pub in_lens: bool,
    /// The one the weapon is drawn with.
    pub fov: f32,
}

/// Something to draw.
struct Part<'a> {
    m: &'a Model,
    bones: Vec<Matrix>,
    coat: &'a Coat,
    /// What the materials of its owner change for now; empty: nothing.
    wears: &'a [i32],
    root: Matrix,
    hands: bool,
}

/// The pieces on the weapon that effects can ask for.
#[derive(Default)]
struct Sights<'a> {
    /// The one that is looked through.
    sight: Option<(&'a Model, Vec<Matrix>, Matrix)>,
    /// The tip of the silencer.
    barrel: Option<Matrix>,
    muted: bool,
    lens: Option<(&'a Piece, Matrix)>,
}

/// Finds the places that effects are attached to.
struct Places<'a> {
    item: &'a Item,
    at: &'a Placed,
    hands: Option<&'a Arc<Hands>>,
    hands_pose: &'a HandsPose,
    others: &'a [OtherState],
    sights: &'a Sights<'a>,
}

impl Places<'_> {
    fn find(&self, request: &str) -> Option<Matrix> {
        let item = self.item;
        let at = self.at;
        let mut n = request;
        if n == "MuzzlePoint_Silencer" {
            // the tip of the silencer is in its own model
            if let Some(b) = self.sights.barrel {
                return Some(b);
            }
            n = "MuzzlePoint";
        }
        if let Some(bone) = n.strip_prefix(names::HANDS_PREFIX) {
            let o = self.hands?.model.bone(bone)?;
            return Some(times(self.hands_pose.now().get(o)?, &at.world_b));
        }
        if let Some((slot, point)) = n
            .strip_prefix(names::OTHER_PREFIX)
            .and_then(|n| n.split_once('>'))
        {
            // attached to another weapon of the skin; without a slot, to the first one
            for (o, s) in item.package(1).others.iter().zip(self.others) {
                if slot.is_empty() || o.slot == slot {
                    let m = place_on(&o.model, &o.points, &s.g, point);
                    return Some(times(&m, &s.world));
                }
            }
            n = point;
        }
        if let Some((_, bone)) = n.split_once('>') {
            // attached to the sight or to the arms. An unknown name stays at the piece's root, as in Unreal
            let (d, g, w) = if n.starts_with("co") {
                (item.model(0), &at.arms, &at.world_b)
            } else if n.starts_with('m') {
                let (d, g, w) = self.sights.sight.as_ref()?;
                (*d, g, w)
            } else {
                return None;
            };
            if bone.is_empty() || bone == "None" {
                return Some(*w);
            }
            let m = item.place_on(d, bone, n, g);
            return Some(m.map_or(*w, |m| times(&m, w)));
        }
        if n.is_empty() || n == "None" {
            return Some(at.world_a);
        }
        // socket whose bone the weapon lacks: in Unreal the whole piece applies (the laser that grows in the Solarstride inspection)
        let m = item.place(n, &at.weapon);
        Some(m.map_or(at.world_a, |m| times(&m, &at.world_a)))
    }
}

/// Starts the effects of an action: the skin's, if it replaces that action, or the common weapon's.
fn effect(
    fx: &mut Particles,
    item: &Item,
    aims: bool,
    inspects: usize,
    request: &str,
    errors: [f32; 3],
) {
    let kill = request.starts_with(names::KILL) || request.starts_with(names::CLOSE);
    let (a, sight) = match request.strip_suffix('+') {
        _ if kill => (request, aims),
        Some(a) => (a, true),
        None => (request, request == names::SHOOT_AIMING),
    };
    let of_skin = |s: &&Arc<Package>| {
        a == names::ALWAYS
            || kill
            || if a.starts_with(names::SIGHT) {
                !s.pieces.is_empty()
            } else {
                s.fx().swaps(a)
            }
    };
    let p = item.skin.as_ref().filter(of_skin).unwrap_or(&item.base);
    let mut which = a;
    if a == names::INSPECT {
        for step in INSPECT_STEPS.iter().take(inspects.saturating_sub(1)) {
            if p.effects.places.iter().any(|l| l.action == *step) {
                which = step;
            }
        }
    }
    fx.bind(&p.fx(), &p.coat, which, sight, errors);
}

pub(crate) fn sun_color(light: &Light, sun_visible: f32) -> Vec3 {
    vec3(1.0, 0.9, 0.75) * (light.sun * (0.2 + 0.8 * sun_visible))
}

fn draw_part(pi: &mut Painter, v: &mut Renderer, p: &Part, priority: Option<i32>) {
    pi.originals.mark = if p.hands { MARK_HANDS } else { MARK_WEAPON };
    let parts = Parts {
        translucent: priority.is_some(),
        swap: p.swap(),
        priority,
    };
    pi.draw(v, p.m, &p.bones, p.coat, &p.root, parts);
}

impl Part<'_> {
    fn swap(&self) -> Option<&[i32]> {
        Some(self.wears).filter(|w| !w.is_empty())
    }
}

/// How the scene is lit, for what the weapon draws.
#[derive(Clone, Copy)]
pub(super) struct Lit {
    pub light: Light,
    /// The light in the air there.
    pub air: Vec3,
    pub sun_visible: f32,
    pub sun: Vec3,
}

impl Weapon {
    fn paint_frame(&self, v: &Renderer, cam: &Camera, fov: f32, l: &Lit, now: f32) -> PaintFrame {
        let (width, height) = v.size();
        let mut q = PaintFrame {
            cam: *cam,
            aspect: v.aspect(),
            fov,
            width,
            height,
            sun: l.sun,
            sun_color: sun_color(&l.light, l.sun_visible),
            reflection: self.reflection().cloned(),
            time: now,
            dt: now - self.t_drawn,
            ..Default::default()
        };
        q.air(l.air);
        q
    }

    /// What the bullets left in the air. They live in the world, and the weapon is drawn over them.
    fn draw_air(&mut self, v: &mut Renderer, cam: &Camera, l: &Lit, now: f32) {
        self.flying.step(self.dt_fx, 0, &|_| None, &[0.0; 16]);
        if self.flying.count() == 0 {
            return;
        }
        let q = self.paint_frame(v, cam, 0.0, l, now);
        let pi = &mut self.pi;
        pi.originals.frame(&q);
        let scene = v.copy_scene();
        pi.originals.scene(Some(scene));
        let depth = v.copy_depth();
        pi.originals.depth(Some(depth));
        self.flying.draw(v, pi, cam, &[], &mut |_, _, _| {});
        pi.originals.depth(None);
    }

    /// The pose of arms and weapon and where the eye sees them. While aiming, the piece's aim point (ScopeTarget) stays at the center of the
    /// view. The game blends the weapon at the hip with the weapon already centered, on the curve of the weapon (`view`). The pose does that
    /// way by itself, except for what the raised pose lacks to reach the center: that is what comes in here, with the same weight.
    fn placed(&mut self, cam: &Camera, aspect: f32, in_lens: bool, fov: f32) -> Option<Placed> {
        let item = self.item.clone()?;
        let (arms, weapon) = (item.model(0), item.model(1));
        let carrier = self.carrier(arms)?;
        let gb = globals(arms, &self.pose(0, false));
        let ga = globals(weapon, &self.pose(1, false));
        let mut common = ga.clone();
        if !item.package(1).attachment.is_empty() {
            let g = globals(weapon, &self.layer(1, false));
            for n in ["Magazine_Main", "Magazine_Extra"] {
                if let Some(o) = weapon.bone(n) {
                    common[o] = g[o];
                }
            }
        }
        // On equip and reload the game shrinks the right hand (down to 0.8). The weapon does not shrink along: the left hand, which stays at
        // normal size, only fits it at size 1.
        let socket_of = |arms: &[Matrix]| {
            let mut m = arms[carrier];
            for l in 0..3 {
                let r = &mut m[l * 4..l * 4 + 3];
                let e = 1.0 / (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt().max(1e-3);
                r.iter_mut().for_each(|x| *x *= e);
            }
            m
        };
        let socket = socket_of(&gb);
        let eye = eye_of(cam);
        let mut of_cam = IDENTITY;
        of_cam[14] = -ARMS_EYE;
        let in_hand = if self.left_handed {
            mirrored(&eye)
        } else {
            eye
        };
        let mut world_b = times(&of_cam, &in_hand);
        let mv = self.view;
        if mv > 0.0 {
            // the aim center comes from the pose without the shot: the kick shows on the weapon, not on the camera
            let still = |w: &Self| {
                let g = globals(weapon, &w.pose(1, true));
                (g, socket_of(&globals(arms, &w.pose(0, true))))
            };
            let raised = if mv < 1.0 && !in_lens {
                self.view = 1.0;
                let r = still(self);
                self.view = mv;
                r
            } else if self.t_shot < 2.0 {
                still(self)
            } else {
                (ga.clone(), socket)
            };
            let n = item.num();
            let has_lens = item.lens().is_some();
            for p in item.pieces().1 {
                let (Some(o), Some(st)) = (weapon.bone(&p.bone), p.model.bone("ScopeTarget"))
                else {
                    continue;
                };
                let k = chain(&[
                    &globals(&p.model, &self.aim_pose(p, true))[st],
                    &scaled(p.scale),
                    &raised.0[o],
                    &in_socket(),
                    &raised.1,
                    &of_cam,
                ]);
                let mut c = of_cam;
                // the border that covers the screen is in place from its first frame (the original's choice)
                let goes = if in_lens { 1.0 } else { mv };
                if in_lens || !has_lens {
                    // in scopes the file's distance is for the border: before it, it brought the cropped shoulder into the screen
                    c[12] += (n.sight_distance - k[12]) * goes;
                }
                c[12] += self.recoil.sight_kick() * mv;
                c[13] -= k[13] * goes;
                c[14] -= k[14] * goes;
                world_b = times(&c, &in_hand);
            }
            // While aiming the weapon turns with the recoil, around the eye, so the aim point lands where the bullet goes. The weapon is drawn with
            // another field of view, so the angle is corrected by it.
            let turns = self.recoil.weapon(mv);
            let f = (fov * DEGREES / 2.0).tan() / (cam.fov_h * DEGREES / 2.0).tan();
            let seen = |a: f32| ((a * DEGREES).tan() * f).atan().sin_cos();
            let ((si, ci), (sg, cg)) = (seen(turns.vertical), seen(turns.lateral));
            let o = cam.eye;
            let mut back = IDENTITY;
            for l in 0..3 {
                for c in 0..3 {
                    back[l * 4 + c] = eye[c * 4 + l];
                }
            }
            for c in 0..3 {
                back[12 + c] = -(o.x * eye[c * 4] + o.y * eye[c * 4 + 1] + o.z * eye[c * 4 + 2]);
            }
            #[rustfmt::skip]
            let kicks = [
                cg * ci, sg * ci, si, 0.0,
                -sg, cg, 0.0, 0.0,
                -cg * si, -sg * si, ci, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ];
            world_b = chain(&[&world_b, &back, &kicks, &eye]);
        }
        if self.display.is_some() {
            if self.seen_of != id_of(item.package(1)) {
                self.pose_others(0.0, &gb, &ga, &world_b);
                self.see_side(&ga);
            }
            let stage = self.on_display(cam, aspect);
            let back = crate::skeleton::rigid_inverse(&times(&in_socket(), &socket));
            world_b = chain(&[&back, &self.sides[0].turned, &stage]);
        }
        Some(Placed {
            world_a: chain(&[&in_socket(), &socket, &world_b]),
            arms: gb,
            weapon: ga,
            common,
            socket,
            world_b,
            eye,
            in_hand,
            in_lens,
            fov,
        })
    }

    /// The weapon over the scene, as the eye of `cam` sees it. `air`: the light in the air there.
    pub fn draw(
        &mut self,
        v: &mut Renderer,
        cam: &Camera,
        light: &Light,
        air: Vec3,
        sun_visible: f32,
        sun: Vec3,
    ) {
        let hidden = self.away || self.leaving && self.name() != self.asked_name();
        let Some(item) = self.item.clone().filter(|_| !hidden) else {
            return;
        };
        let lit = Lit {
            light: *light,
            air,
            sun_visible,
            sun,
        };
        let now = self.now();
        let seconds = now.as_secs_f32();
        let mut q: Box<ModelFrame> = bytemuck::zeroed_box();
        q.vp = camera_matrix(cam, v.aspect());
        q.eye = [cam.eye.x, cam.eye.y, cam.eye.z, seconds];
        q.sun = [sun.x, sun.y, sun.z, sun_visible];
        q.light[..3].copy_from_slice(&[light.sun, light.ambient, light.exposure]);
        if !self.marks.is_empty() {
            for (to, (p, n)) in q.mark.chunks_exact_mut(2).zip(&self.marks) {
                to[0][..3].copy_from_slice(&[p.x, p.y, p.z]);
                to[1][..3].copy_from_slice(&[n.x, n.y, n.z]);
            }
            self.pi.frame(v, &q);
            self.pi.marks(v, self.marks.len() as u32);
        }
        if !self.no_effects && self.display.is_none() {
            self.draw_air(v, cam, &lit, seconds);
        }
        // The weapon is drawn over the scene, with the depth cleared, so it does not go through walls.
        let in_lens = self.scope(); // at full zoom the game hides the weapon and shows the scope border
        v.clear_depth();
        let n = item.num();
        let mut fov = if self.display.is_some() {
            cam.fov_h
        } else {
            WEAPON_FOV
        };
        if let Some(zoom) = n.zoom.get(self.level) {
            // in scopes the weapon's field of view only narrows together with the border; narrowing earlier would show the whole weapon up to 14
            // times larger in the last frames of the opening. Swapping both on the same frame is the original's choice
            let much = match (item.lens().is_some(), in_lens) {
                (true, true) => 1.0,
                (true, false) => 0.0,
                (false, _) => self.aim,
            };
            fov += (aiming_fov(&item.name, zoom.fov_1p) - WEAPON_FOV) * much;
        }
        let cam1 = Camera { fov_h: fov, ..*cam };
        q.vp = camera_matrix(&cam1, v.aspect());
        self.pi.frame(v, &q);
        let pf = self.paint_frame(v, cam, fov, &lit, seconds);
        self.pi.originals.frame(&pf);
        self.t_drawn = seconds;

        let Some(mut at) = self.placed(cam, v.aspect(), in_lens, fov) else {
            return;
        };
        let dt = self.dt_fx;
        self.release(&item, &mut at.weapon, &at.world_a, dt);
        if self.trace.is_some() {
            self.write_trace(&item, &at, cam);
        }
        let hands = self.hands.clone();
        if self.display.is_none()
            && let Some(h) = &hands
        {
            self.hands_pose
                .of(h, item.model(0), &at.arms, &at.world_b, dt);
        }
        // smaller: the game draws what fell with the scene's field of view, not the weapon's, so it shrinks when it leaves it
        let smaller = (fov * DEGREES / 2.0).tan() / (cam.fov_h * DEGREES / 2.0).tan();
        self.fall(&item, dt, &at, smaller);
        self.pose_others(dt, &at.arms, &at.weapon, &at.world_b);
        if self.display.is_some() {
            let stage = self.on_display(cam, v.aspect());
            for (o, side) in self.others.iter_mut().zip(self.sides.iter().skip(1)) {
                o.world = times(&side.turned, &stage);
            }
        }
        if self.trace.is_some() {
            self.write_trace_of_others(&item, &at, cam);
        }
        self.dress(&item, &at, dt);

        let wears = item.skin.as_ref().map_or(Vec::new(), |s| {
            let fx = s.fx();
            fx.wears.clone()
        });
        let clear = self.clear_glass(&item, &wears);
        let mut sights = Sights::default();
        let mut parts = self.parts(&item, hands.as_ref(), &at, &wears, &clear, &mut sights);
        if let Some((p, place)) = &sights.lens
            && let Some(scope) = &p.scope
        {
            let owner = item.pieces().0;
            parts.clear();
            parts.push(Part {
                m: scope,
                bones: vec![*place],
                coat: &owner.coat,
                wears: wears_of(&item, owner, &wears),
                root: *place,
                hands: false,
            });
        }
        if self.unseen < 4 && !in_lens {
            let p = item.package(1);
            let owner = item.pieces().0;
            let (m, of) = match self.unseen {
                0 => (
                    p.ammo.released[0].as_ref().and_then(|e| e.model.as_ref()),
                    p,
                ),
                1 => (p.ammo.bullet.as_ref(), p),
                2 => (p.ammo.second_model.as_ref(), p),
                _ => (item.lens().and_then(|l| l.scope.as_ref()), owner),
            };
            if let Some(m) = m {
                let mut nowhere = [0.0; 16];
                nowhere[12..].copy_from_slice(&at.world_a[12..]);
                parts.push(Part {
                    m,
                    bones: vec![nowhere; m.names.len().max(1)],
                    coat: &of.coat,
                    wears: wears_of(&item, of, &wears),
                    root: at.world_a,
                    hands: false,
                });
            }
            self.unseen += 1;
        }
        for p in &parts {
            draw_part(&mut self.pi, v, p, None);
        }

        // Effects of the skin or of the weapon. Each one is attached to a named bone or socket.
        let places = Places {
            item: &item,
            at: &at,
            hands: hands.as_ref(),
            hands_pose: &self.hands_pose,
            others: &self.others,
            sights: &sights,
        };
        let find = |n: &str| places.find(n);
        let state = self.state_of_effects();
        let holds = hands.as_ref().is_none_or(|h| self.hands_pose.holds(h));
        let (t_shot, burst) = (self.t_shot, self.recoil.current_burst());
        let knife = n.knife.exists;
        let mut turning = Turning {
            fx: &mut self.fx,
            item: &item,
            aims: self.aim > 0.5,
            inspects: self.inspects,
        };
        if turning.grew(self.game.total) && !self.new_fx && turning.fx.has(names::ALWAYS) {
            turning.fx.turn_off(names::ALWAYS);
            turning.start(names::ALWAYS, [0.0; 3]);
        }
        if std::mem::take(&mut self.new_fx) {
            self.smoking = false;
            self.smokes = 0.0;
            turning.start(names::ALWAYS, [0.0; 3]);
            turning.start(names::AIM_IDLE, [0.0; 3]);
            self.fx_hands = 0;
        }
        // after they were placed once: an effect that finds no bone ends for good
        let these = hands.as_ref().map_or(0, id_of);
        if holds && these != std::mem::replace(&mut self.fx_hands, these) {
            turning.fx.turn_off(names::OF_HANDS);
            if let Some(h) = &hands {
                turning
                    .fx
                    .bind(&h.fx, &h.coat, names::OF_HANDS, false, [0.0; 3]);
            }
        }
        // the variant changed: what stays on all the time belongs to the old one
        let (variant, varies) = item.skin.as_ref().map_or((0, false), |s| {
            let fx = s.fx();
            (fx.is_new, fx.varies())
        });
        if variant != std::mem::replace(&mut self.fx_variant, variant) && varies {
            for n in [names::ALWAYS, names::AIM_IDLE, names::SIGHT] {
                if turning.fx.has(n) {
                    turning.fx.turn_off(n);
                    turning.start(n, [0.0; 3]);
                }
            }
        }
        for (n, error) in std::mem::take(&mut self.asked_fx) {
            if n.starts_with(names::SHOOT) {
                turning.start(n, error);
            } else if n.starts_with(names::KILL) {
                turning.kill(n, self.kill_fx, varies);
            } else if n == names::SIGHT_OPEN {
                turning.start(n, [0.0; 3]);
                turning.start(names::SIGHT, [0.0; 3]);
            } else if n == names::SIGHT_CLOSE {
                turning.fx.turn_off(names::SIGHT_OPEN);
                turning.fx.turn_off(names::SIGHT);
                turning.start(n, [0.0; 3]);
            } else {
                if knife {
                    turning.fx.destroy(names::INSPECT);
                }
                if !self.action_fx.is_empty() && !self.lives_fx.contains_key(self.action_fx) {
                    turning.fx.turn_off(self.action_fx);
                }
                // an attack or an inspection interrupts the previous ones; what the equip lit goes on
                self.lives_fx.retain(|k, _| {
                    let stays = *k == names::EQUIP && n != names::EQUIP;
                    if !stays {
                        turning.fx.turn_off(k);
                    }
                    stays
                });
                turning.start(n, [0.0; 3]);
                self.action_fx = n;
                if let Some(l) = item.skin.as_ref().and_then(|s| s.lives.get(n)) {
                    self.lives_fx.insert(n, *l);
                }
                self.finished_fx = false;
            }
        }
        self.lives_fx.retain(|k, left| {
            *left -= dt;
            if *left <= 0.0 {
                turning.fx.turn_off(k);
            }
            *left > 0.0
        });
        if self.action.is_empty()
            && !self.action_fx.is_empty()
            && !self.lives_fx.contains_key(self.action_fx)
        {
            if self.action_fx == names::INSPECT || self.t_shot < 0.1 {
                turning.fx.turn_off(self.action_fx);
                self.action_fx = "";
            } else if !self.finished_fx {
                turning.fx.finish_up(self.action_fx);
                self.finished_fx = true;
            }
        }
        // Barrel smoke: starts when the burst passes the weapon's limit and stays until some time after the last shot
        // (FXC_Gun_WhileEquipped_1P_Base).
        let of = [item.skin.as_ref(), Some(&item.base)];
        let smoke = of.into_iter().flatten().find_map(|p| {
            let s = p.effects.places.iter().find(|l| l.action == names::SMOKE)?;
            Some((p, s))
        });
        if let Some((p, s)) = smoke {
            if burst > s.min_error && t_shot < s.max_error.max(0.12) {
                self.smokes = s.max_error;
            } else {
                self.smokes -= dt;
            }
            if (self.smokes > 0.0) != self.smoking {
                self.smoking = !self.smoking;
                if self.smoking {
                    turning
                        .fx
                        .bind(&p.fx(), &p.coat, names::SMOKE, false, [0.0; 3]);
                } else {
                    turning.fx.turn_off(names::SMOKE);
                }
            }
        }
        let flights = std::mem::take(&mut self.flights);
        if !flights.is_empty()
            && let Some(m) = find("MuzzlePoint")
        {
            // The weapon is drawn with its own field of view: the tracer starts at the point of the world that shows in the same place.
            let e = &at.eye;
            let axis = |i: usize| vec3(e[i * 4], e[i * 4 + 1], e[i * 4 + 2]);
            let (x, y, z) = (axis(0), axis(1), axis(2));
            let d = place_of(&m) - cam.eye;
            let k = (cam.fov_h * DEGREES / 2.0).tan() / (fov * DEGREES / 2.0).tan();
            let from = cam.eye + x * dot(d, x) + y * (dot(d, y) * k) + z * (dot(d, z) * k);
            for f in &flights {
                if let Some((p, place)) = tracer_of(&item, f.alt) {
                    self.flying
                        .trace(&p.fx(), &p.coat, place, from, f.to, f.shot);
                }
            }
        }
        let find: WhereIs = &find;
        self.fx.step(dt, state, find, &at.eye);
        self.dt_fx = 0.0;
        if !in_lens {
            self.fx.warm(v, &mut self.pi);
        }

        // The transparent parts and the effects go in one queue.
        let mut layers: Vec<(Layer, usize)> = Vec::new();
        let mut levels = BTreeMap::new();
        for (k, p) in parts.iter().enumerate() {
            levels.clear();
            Painter::priorities(p.m, p.coat, p.swap(), &mut levels);
            let middle = (p.m.smallest + p.m.largest) * 0.5;
            let distance = length(transform_point(middle, &p.root) - cam.eye);
            layers.extend(levels.iter().map(|(&priority, &bends)| {
                let l = Layer {
                    priority,
                    distance,
                    bends,
                };
                (l, k)
            }));
        }
        layers.sort_by_key(|l| l.0.priority);
        let (layers, owners): (Vec<Layer>, Vec<usize>) = layers.into_iter().unzip();
        let pi = &mut self.pi;
        if in_lens {
            pi.originals.scene(None);
        } else {
            let scene = v.copy_scene();
            pi.originals.scene(Some(scene));
            let depth = v.copy_depth();
            pi.originals.depth(Some(depth));
        }
        let mut own = |o: Own, v: &mut Renderer, pi: &mut Painter| {
            if let Own::Layer(k) = o {
                draw_part(pi, v, &parts[owners[k]], Some(layers[k].priority));
            }
        };
        // the ones of a knife are made for the view of the hands: on display they would cover it
        let bare = self.display.is_some() && knife;
        if self.no_effects || in_lens || bare {
            for k in 0..layers.len() {
                own(Own::Layer(k), v, pi);
            }
        } else {
            self.fx.draw(v, pi, cam, &layers, &mut own);
        }
        pi.originals.depth(None);
        if let Some((p, _)) = sights.lens {
            let owner = item.pieces().0;
            for t in &p.traces {
                if self.no_scope_dot && t.size[0] <= 24.0 {
                    continue;
                }
                if let (Some(paint), Some(look)) = (owner.coat.paint(t.mat), &t.look) {
                    // reticle: the size comes from the game, for a 1080-line screen
                    let size = [t.size[0] / 1080.0 / v.aspect(), t.size[1] / 1080.0];
                    pi.originals.on_screen(v, paint, look, size);
                }
            }
        }
        const FLASH: f32 = 0.045;
        let flashes = |p: &Arc<Package>| p.effects.places.iter().any(|l| l.action == names::SHOOT);
        if !in_lens
            && self.t_shot < FLASH
            && let Some(barrel) = item.model(1).bone("Muzzle")
            && !of.into_iter().flatten().any(flashes)
        {
            let m = times(&at.weapon[barrel], &at.world_a);
            let size = if sights.muted { 0.05 } else { 0.16 } * (1.0 - self.aim * 0.4);
            q.mark[0] = [m[12], m[13], m[14], size];
            let turn = (self.shots % 97) as f32 * 2.4;
            q.mark[1] = [turn, 1.0 - self.t_shot / FLASH, 0.0, v.aspect()];
            pi.frame(v, &q);
            pi.flash(v);
        }
    }

    /// The glows of the skin, its variant and what hangs in it.
    fn dress(&mut self, item: &Item, at: &Placed, dt: f32) {
        let Some(s) = &item.skin else { return };
        let hangs = item
            .model(1)
            .bone("Dynamic_Anchor")
            .map(|o| self.hang(dt, &at.weapon[o], &at.world_a));
        let doing = Doing {
            now: self.now(),
            // the action that changed the form lit the old one
            action: if item.acting.is_some() {
                ""
            } else {
                self.action
            },
            t: self.t_action,
            shot: self.shot_anim,
            t_shot: self.t_shot,
            kills: self.game.total,
            interval: 1.0 / item.num().shot.fire_rate.max(0.5),
        };
        let mut fx = s.fx();
        if let Some(l) = &s.coat.living {
            let (shot, kill) = (self.t_shot, fx.t_kill);
            l.step(&[
                (self.action, self.t_action),
                (self.shot_anim, shot),
                (names::KILL, kill),
            ]);
        }
        if self.game.mvp && !fx.mvp {
            fx.t_crown = 0.0;
        }
        fx.mvp = self.game.mvp;
        fx.sight = self.aim > 0.5;
        if let Some(h) = hangs {
            fx.hangs = h;
        }
        if !self.no_effects {
            fx.apply(&self.painting().kit, &s.coat, &doing);
        }
        fx.killed = self.game.total;
        fx.dress(s.coat.mat.len(), &doing);
    }

    /// The materials of the weapon while the eye is at the scope, without its glass; empty: they are all there.
    fn clear_glass(&self, item: &Item, wears: &[i32]) -> Vec<i32> {
        let owner = item.pieces().0;
        if self.aim <= 0.5 || item.lens().is_none() || !owner.glass.contains(&true) {
            return Vec::new();
        }
        let wears = wears_of(item, owner, wears);
        (0..owner.glass.len())
            .map(|k| wears.get(k).copied().unwrap_or(k as i32))
            .map(|k| match usize::try_from(k) {
                Ok(at) if !owner.glass[at] => k,
                _ => -1,
            })
            .collect()
    }

    /// Everything of the weapon that is seen now.
    fn parts<'a>(
        &self,
        item: &'a Item,
        hands: Option<&'a Arc<Hands>>,
        at: &Placed,
        wears: &'a [i32],
        clear: &'a [i32],
        sights: &mut Sights<'a>,
    ) -> Vec<Part<'a>> {
        let (wa, wb) = (&at.world_a, &at.world_b);
        let weapon = item.model(1);
        let skin = item.package(1);
        let mut parts: Vec<Part<'a>> = Vec::with_capacity(16);
        let make = |m: &'a Model, of: &'a Arc<Package>, bones: Vec<Matrix>, root: Matrix| Part {
            m,
            bones,
            coat: &of.coat,
            wears: wears_of(item, of, wears),
            root,
            hands: false,
        };
        let attach =
            |m: &'a Model, of: &'a Arc<Package>, place: Matrix| make(m, of, vec![place], place);
        if self.display.is_none() {
            if let Some(h) = hands {
                parts.push(Part {
                    m: &h.model,
                    bones: posed(&h.model, self.hands_pose.now(), wb),
                    coat: &h.coat,
                    wears: &[],
                    root: *wb,
                    hands: true,
                });
            } else {
                let m = item.model(0);
                let mut p = make(m, &item.base, posed(m, &at.arms, wb), *wb);
                p.hands = true;
                parts.push(p);
            }
        }
        // each piece has its own local space, as in the game: materials that measure distance (Ayakashi materialization) count from it
        parts.push(make(weapon, skin, posed(weapon, &at.weapon, wa), *wa));
        if let (Some(o), Some(m), true) = (
            weapon.bone("Magazine_Main"),
            &skin.models[2],
            self.shown_magazine,
        ) {
            parts.push(attach(m, skin, times(&at.common[o], wa)));
        }
        let ammo = &skin.ammo;
        if let (Some(o), Some(m)) = (weapon.bone("Magazine_Extra"), &ammo.second_model)
            && self.shown_hold
            && (ammo.second == 1 || self.reloading())
        {
            parts.push(attach(m, skin, times(&at.common[o], wa)));
        }
        if let Some(m) = &ammo.bullet {
            for k in 0..ammo.count.min(self.shown_bullets) {
                let place = if k > 0 {
                    item.place(&format!("{}{}", ammo.point, k + 1), &at.weapon)
                } else {
                    item.place(&ammo.point, &at.weapon)
                };
                if let Some(p) = place {
                    parts.push(attach(m, skin, times(&p, wa)));
                }
            }
        }
        for c in self.falling.iter().filter(|c| Arc::ptr_eq(&c.owner, skin)) {
            let m = if c.magazine {
                skin.models[2].as_ref()
            } else {
                ammo.released[0].as_ref().and_then(|e| e.model.as_ref())
            };
            if let Some(m) = m {
                parts.push(attach(m, skin, c.m));
            }
        }
        if let Some(m) = &skin.joined {
            // attachment with its own bones: those with the same name follow the weapon
            let mut g: Vec<Matrix> = Vec::with_capacity(m.names.len());
            for (i, n) in m.names.iter().enumerate() {
                let own = m.base[i].matrix();
                g.push(match (weapon.bone(n), usize::try_from(m.parents[i])) {
                    (Some(o), _) => at.weapon[o],
                    (None, Ok(p)) => times(&own, &g[p]),
                    (None, Err(_)) => own,
                });
            }
            parts.push(make(m, skin, posed(m, &g, wa), *wa));
        }
        for (o, s) in skin.others.iter().zip(&self.others) {
            parts.push(make(
                &o.model,
                skin,
                posed(&o.model, &s.g, &s.world),
                s.world,
            ));
            for e in &o.extras {
                let on = place_on(&o.model, &o.points, &s.g, &e.point);
                let place = chain(&[&e.local.matrix(), &on, &s.world]);
                parts.push(attach(&e.model, skin, place));
            }
        }
        for e in &skin.extras {
            let chosen = e.options == 0 || (self.side % e.options as u32) as i32 == e.option;
            if e.point.starts_with(names::PIECE) || !chosen {
                continue;
            }
            // extra skin pieces: attached to a bone or to a socket of the weapon
            let on = place_on(weapon, &skin.effects.points, &at.weapon, &e.point);
            let root = chain(&[&e.local.matrix(), &on, wa]);
            if e.action.is_empty() {
                parts.push(attach(&e.model, skin, root));
                continue;
            }
            // character with its own bones: only appears during its action
            if self.action != e.action || self.t_action >= e.clip.dur || e.clip.frames.is_empty() {
                continue;
            }
            let last = e.clip.frames.len() - 1;
            let f = self.t_action / e.clip.dur.max(1e-3) * last as f32;
            let i = (f as usize).min(last);
            let k = (i + 1).min(last);
            let pose = between(&e.clip.frames[i], &e.clip.frames[k], f - i as f32);
            let g = globals(&e.model, &pose);
            parts.push(make(&e.model, skin, posed(&e.model, &g, &root), root));
        }
        let (owner, pieces) = item.pieces();
        for p in pieces {
            let Some(o) = weapon.bone(&p.bone) else {
                continue;
            };
            sights.muted |= p.silencer;
            let g = if p.silencer {
                globals(&p.model, &p.model.base)
            } else {
                globals(&p.model, &self.aim_pose(p, false))
            };
            let mp = chain(&[&scaled(p.scale), &at.weapon[o], wa]);
            if p.silencer
                && let Some(k) = p.model.bone("Muzzle")
            {
                sights.barrel = Some(times(&g[k], &mp));
            }
            let mut part = make(&p.model, owner, posed(&p.model, &g, &mp), mp);
            if p.scope.is_some() && !clear.is_empty() {
                part.wears = clear;
            }
            parts.push(part);
            let mine = if p.silencer {
                names::PIECE1_PREFIX
            } else {
                names::PIECE0_PREFIX
            };
            for x in &owner.extras {
                // outline of the sight and of the silencer
                let Some(bone) = x.point.strip_prefix(mine) else {
                    continue;
                };
                let on = p.model.bone(bone).map_or(mp, |b| times(&g[b], &mp));
                parts.push(attach(&x.model, owner, times(&x.local.matrix(), &on)));
            }
            if p.silencer {
                continue;
            }
            if at.in_lens
                && p.scope.is_some()
                && let Some(st) = p.model.bone("ScopeTarget")
            {
                let b = times(&g[st], &mp);
                let mut place = at.in_hand;
                place[12..].copy_from_slice(&[b[12], b[13], b[14], 1.0]);
                sights.lens = Some((p, place));
            }
            sights.sight = Some((&p.model, g, mp));
        }
        parts
    }

    /// What the effects ask about. The game changes state at the equip or reload time, before the animation ends; hidden effects return at that
    /// moment.
    fn state_of_effects(&self) -> i32 {
        let aims = self.aim > 0.5;
        let doing = if self.action == names::EQUIP && self.t_action < self.num().equip {
            4
        } else if self.reloading() && self.still_loading() {
            8
        } else if self.action == names::INSPECT {
            16
        } else if self.firing() {
            2 | if aims { 512 } else { 128 }
        } else {
            1 | if aims { 256 } else { 64 }
        };
        doing | if aims { 32 } else { 0 }
    }
}

fn wears_of<'a>(item: &Item, owner: &Arc<Package>, wears: &'a [i32]) -> &'a [i32] {
    match &item.skin {
        Some(s) if Arc::ptr_eq(s, owner) => wears,
        _ => &[],
    }
}

/// Which effect a bullet leaves on its way: one for each color the skin rolls.
fn tracer_of(item: &Item, alt: bool) -> Option<(&Arc<Package>, usize)> {
    let actions = [
        if alt {
            names::TRACER_ALT
        } else {
            names::TRACER
        },
        names::TRACER,
    ];
    for action in actions {
        for p in [item.skin.as_ref(), Some(&item.base)].into_iter().flatten() {
            let places = p.effects.places.iter().enumerate();
            let of: Vec<usize> = places
                .filter(|(_, l)| l.action == action)
                .map(|(k, _)| k)
                .collect();
            if let Some(&first) = of.first() {
                let color = usize::try_from(p.fx().color).ok();
                let k = color.and_then(|c| of.get(c)).copied().unwrap_or(first);
                return Some((p, k));
            }
        }
    }
    None
}

/// Starts and stops effects for what the weapon does.
struct Turning<'a> {
    fx: &'a mut Particles,
    item: &'a Item,
    aims: bool,
    inspects: usize,
}

impl Turning<'_> {
    fn start(&mut self, n: &str, errors: [f32; 3]) {
        effect(self.fx, self.item, self.aims, self.inspects, n, errors);
    }

    /// Another number of kills lights other permanent effects.
    fn grew(&self, total: i32) -> bool {
        let Some(s) = &self.item.skin else {
            return false;
        };
        let before = std::mem::replace(&mut s.fx().kills_now, total);
        let fits = |l: &FxPlace, k: i32| k as f32 >= l.min_error && (k as f32) < l.max_error;
        before != total
            && s.effects.places.iter().any(|l| {
                l.error_type == 3 && l.action == names::ALWAYS && fits(l, before) != fits(l, total)
            })
    }

    /// The effects of a kill, and the ones of that kill of the round.
    fn kill(&mut self, n: &str, turn: i32, varies: bool) {
        // the swap brings the same sparks here as in the inspection
        if n == names::FINAL_KILL && varies {
            self.start(names::INSPECT, [0.0; 3]);
        }
        if n != names::FINAL_KILL || !self.kill_number(names::CLOSE, turn) {
            self.start(names::KILL, [0.0; 3]);
            self.kill_number(names::KILL, turn);
        }
    }

    fn kill_number(&mut self, q: &str, turn: i32) -> bool {
        let Some(s) = &self.item.skin else {
            return false;
        };
        let (own, later) = (format!("{q}{turn}"), format!("{q}6+"));
        let fits = |l: &&FxPlace| l.action == own || turn >= 6 && l.action == later;
        let Some(l) = s.effects.places.iter().find(fits) else {
            return false;
        };
        self.start(&l.action, [0.0; 3]);
        true
    }
}
