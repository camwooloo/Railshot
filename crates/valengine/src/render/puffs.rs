//! Not in the original: round clouds of smoke, fire and light that are worked out in the shader, so that they need no pictures. Each
//! costs only the part of the image that it covers, and nothing is made or copied while there are none.
use crate::math::*;
use crate::render::gpu::{self, ADDED, Look, Reads, WORLD, see};
use crate::render::renderer::{Camera, Renderer};
use wgpu::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Smoke = 0,
    Light = 1,
    Shell = 2,
    Solid = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub kind: Kind,
    pub center: Vec3,
    pub radius: f32,
    pub color: [f32; 4],
    /// Of smoke, from 0 to 1: fire.
    pub heat: f32,
    /// Of smoke how thick it is, and of light how much it hides.
    pub dense: f32,
}

/// What lights them.
#[derive(Clone, Copy, Debug)]
pub struct Under {
    pub sun: Vec3,
    pub air: Vec3,
    pub now: f32,
}

#[derive(Default)]
pub struct Puffs {
    made: Option<Made>,
}

struct Made {
    look: RenderPipeline,
    numbers: BindGroup,
    reads: BindGroupLayout,
    /// The copy of the depth it was made for.
    depth: Option<(TextureView, BindGroup)>,
}

const NEARBY: f32 = 5.0;

impl Made {
    fn new(v: &mut Renderer) -> Self {
        let (layout, numbers) = v.moving(144);
        let d = &v.device;
        let reads = gpu::layout(d, "puffs", &[Reads::Depth]);
        let shader = gpu::shader(d, "puffs", include_str!("puffs.wgsl"));
        let look = Look {
            name: "puffs",
            shader: &shader,
            vertex: "vs",
            pixel: Some("ps"),
            groups: &[&layout, &reads],
            buffers: &[],
            targets: &[(WORLD, Some(ADDED))],
            depth: gpu::depth(false, CompareFunction::Always),
            strip: true,
            cull: None,
            unclipped: false,
        };
        Self {
            look: gpu::pipeline(d, &look),
            numbers,
            reads,
            depth: None,
        }
    }
}

/// The part of the image, from -1 to 1, that a ball can be seen on. `c`: its middle ahead, to the right and up.
fn covers(c: Vec3, r: f32, tx: f32, ty: f32) -> Option<[f32; 4]> {
    if c.x < -r {
        return None;
    }
    let near = c.x - r;
    if near < r * 0.05 + 1.0 {
        return Some([-1.0, -1.0, 1.0, 1.0]);
    }
    let of = |side: f32, t: f32| {
        // the nearer end of the ball makes each side reach further
        let ends = [(side - r) / near, (side - r) / (c.x + r)];
        let tops = [(side + r) / near, (side + r) / (c.x + r)];
        let (a, b) = (ends[0].min(ends[1]) / t, tops[0].max(tops[1]) / t);
        (a.max(-1.0), b.min(1.0))
    };
    let (x, y) = (of(c.y, tx), of(c.z, ty));
    (x.0 < x.1 && y.0 < y.1).then_some([x.0, y.0, x.1, y.1])
}

impl Puffs {
    /// What is further away comes first.
    pub fn draw(&mut self, v: &mut Renderer, cam: &Camera, under: &Under, all: &mut [Puff]) {
        if all.is_empty() {
            return;
        }
        let away = |p: &Puff| length(p.center - cam.eye);
        all.sort_by(|a, b| away(b).total_cmp(&away(a)));
        let (cy, sy) = (cam.yaw.cos(), cam.yaw.sin());
        let (cp, sp) = (cam.tilt.cos(), cam.tilt.sin());
        #[allow(clippy::excessive_precision)]
        let ty = (cam.fov_h * 0.00872664626).tan() * 9.0 / 16.0;
        let tx = ty * v.aspect();
        let (x, y) = (vec3(cy * cp, sy * cp, sp), vec3(-sy, cy, 0.0));
        let z = vec3(-cy * sp, -sy * sp, cp);
        let of = |p: Vec3, w: f32| [p.x, p.y, p.z, w];
        let seen: Vec<_> = all
            .iter()
            .filter_map(|p| {
                let to = p.center - cam.eye;
                let on = vec3(dot(to, x), dot(to, y), dot(to, z));
                let part = covers(on, p.radius, tx, ty)?;
                Some([
                    of(x, 0.0),
                    of(y * tx, 0.0),
                    of(z * ty, 0.0),
                    of(to, p.radius),
                    p.color,
                    of(under.sun, p.kind as i32 as f32),
                    of(under.air, under.now),
                    part,
                    [p.heat, p.dense, NEARBY, 0.0],
                ])
            })
            .collect();
        if seen.is_empty() {
            return;
        }
        let m = self.made.get_or_insert_with(|| Made::new(v));
        let (depth, _) = v.copy_depth();
        if m.depth.as_ref().is_none_or(|d| d.0 != depth) {
            let g = gpu::group(&v.device, "puffs", &m.reads, &[see(&depth)]);
            m.depth = Some((depth, g));
        }
        for numbers in &seen {
            let at = v.put(numbers);
            let pass = v.pass();
            pass.set_pipeline(&m.look);
            pass.set_bind_group(0, &m.numbers, &[at]);
            pass.set_bind_group(1, m.depth.as_ref().map(|d| &d.1), &[]);
            pass.draw(0..4, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_seen_is_drawn() {
        assert!(covers(vec3(-500.0, 0.0, 0.0), 100.0, 1.0, 1.0).is_none());
        assert!(covers(vec3(500.0, 2000.0, 0.0), 100.0, 1.0, 1.0).is_none());
        let inside = covers(vec3(10.0, 0.0, 0.0), 100.0, 1.0, 1.0);
        assert_eq!(inside, Some([-1.0, -1.0, 1.0, 1.0]));
        let [a, b, c, d] = covers(vec3(1000.0, 0.0, 0.0), 100.0, 1.0, 1.0).unwrap();
        assert!(a < -0.1 && a > -0.13 && b < -0.1 && c > 0.1 && d > 0.1);
    }
}
