//! Paints whatever is already drawn inside a ball, by its place in the world: how the explosion of the spike darkens what it reaches.
//! The game does it with materials that read the image, X_Bomb_Decal and X_Bomb_domeglow; this has the same formula.
use crate::math::*;
use crate::render::gpu::{self, Look, OVER, Reads, WORLD, see};
use crate::render::renderer::{Camera, Renderer};
use wgpu::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub center: Vec3,
    pub radius: f32,
    /// How sharp it is.
    pub edge: f32,
    pub color: [f32; 4],
    /// Of the color, whatever the place; with a negative edge it paints what is outside instead.
    pub always: f32,
}

impl Default for Ball {
    fn default() -> Self {
        Self {
            center: Vec3::default(),
            radius: 0.0,
            edge: 1.0,
            color: [0.0; 4],
            always: 0.0,
        }
    }
}

/// What hides everything far from the eye: Nearsight_Dome_Fade and, where it ends, Nearsight_Occluder. What is drawn later does not show
/// beyond the end either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// From where it begins.
    pub from: f32,
    /// In how much it covers all.
    pub fades: f32,
    /// Where nothing else is drawn.
    pub ends: f32,
    /// From the first color to the second.
    pub turns: f32,
    pub color: [f32; 3],
    pub deep: [f32; 3],
}

impl Default for Sight {
    fn default() -> Self {
        Self {
            from: 0.0,
            fades: 1.0,
            ends: 0.0,
            turns: 1.0,
            color: [0.0; 3],
            deep: [0.0; 3],
        }
    }
}

pub struct BallPaint {
    ball: RenderPipeline,
    sight: RenderPipeline,
    numbers: BindGroup,
    reads: BindGroupLayout,
    /// The copy of the depth it was made for.
    depth: Option<(TextureView, BindGroup)>,
}

const NEARBY: f32 = 5.0;

impl BallPaint {
    pub fn new(v: &mut Renderer) -> Self {
        let (layout, numbers) = v.moving(96);
        let d = &v.device;
        let reads = gpu::layout(d, "ball", &[Reads::Depth]);
        let shader = gpu::shader(d, "ball", include_str!("ball_paint.wgsl"));
        let look = Look {
            name: "ball",
            shader: &shader,
            vertex: "vs",
            pixel: Some("ps"),
            groups: &[&layout, &reads],
            buffers: &[],
            targets: &[(WORLD, Some(OVER))],
            depth: gpu::depth(false, CompareFunction::Always),
            strip: false,
            cull: None,
            unclipped: false,
        };
        let sight = Look {
            name: "sight",
            pixel: Some("ps_sight"),
            depth: gpu::depth(true, CompareFunction::Always),
            ..look.clone()
        };
        Self {
            ball: gpu::pipeline(d, &look),
            sight: gpu::pipeline(d, &sight),
            numbers,
            reads,
            depth: None,
        }
    }

    pub fn ball(&mut self, v: &mut Renderer, cam: &Camera, b: &Ball) {
        let to = b.center - cam.eye;
        let what = [
            [to.x, to.y, to.z, b.radius],
            b.color,
            [b.edge, NEARBY, b.always, 0.0],
        ];
        self.paint(v, cam, what, false);
    }

    pub fn sight(&mut self, v: &mut Renderer, cam: &Camera, s: &Sight) {
        let ([x, y, z], [r, g, b]) = (s.deep, s.color);
        let what = [
            [x, y, z, s.fades],
            [r, g, b, s.from],
            [s.turns, NEARBY, s.ends, 0.0],
        ];
        self.paint(v, cam, what, true);
    }

    fn paint(&mut self, v: &mut Renderer, cam: &Camera, what: [[f32; 4]; 3], sight: bool) {
        // the inverse of the camera's matrix
        let (cy, sy) = (cam.yaw.cos(), cam.yaw.sin());
        let (cp, sp) = (cam.tilt.cos(), cam.tilt.sin());
        #[allow(clippy::excessive_precision)]
        let ty = (cam.fov_h * 0.00872664626).tan() * 9.0 / 16.0;
        let tx = ty * v.aspect();
        let at = v.put(&[
            [cy * cp, sy * cp, sp, 0.0],
            [-sy * tx, cy * tx, 0.0, 0.0],
            [-cy * sp * ty, -sy * sp * ty, cp * ty, 0.0],
            what[0],
            what[1],
            what[2],
        ]);
        let (depth, _) = v.copy_depth();
        if self.depth.as_ref().is_none_or(|d| d.0 != depth) {
            let g = gpu::group(&v.device, "ball", &self.reads, &[see(&depth)]);
            self.depth = Some((depth, g));
        }
        let pass = v.pass();
        pass.set_pipeline(if sight { &self.sight } else { &self.ball });
        pass.set_bind_group(0, &self.numbers, &[at]);
        pass.set_bind_group(1, self.depth.as_ref().map(|d| &d.1), &[]);
        pass.draw(0..3, 0..1);
    }
}
