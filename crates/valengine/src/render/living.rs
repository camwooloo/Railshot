//! Not in the original: the surfaces of our own skins, whose patterns move, and which can be sculpted or drawn in ink. What the patterns
//! look like comes from the program around this one. Nothing here is made before the first such skin is worn.
use crate::assets::reader::{FileReader, Result};
use crate::render::gpu::{self, Look, Reads};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use wgpu::*;

/// The functions of the patterns, and what stands in the shader of a surface.
static PATTERNS: OnceLock<String> = OnceLock::new();
/// Numbers of one surface, as `Skin` in `living.wgsl`.
pub const NUMBERS: usize = 35;
pub type Numbers = [[f32; 4]; NUMBERS];
const SHADE: usize = 31;
const SIZE: u64 = size_of::<Numbers>() as u64;

pub const MARK: &[u8; 4] = b"LIVE";

/// Gives the patterns, once. `text` has them in two parts that begin with //HELPERS and //BODY.
pub fn use_patterns(text: &str) {
    PATTERNS.get_or_init(|| text.into());
}

fn prepared(text: &str) -> [String; 2] {
    let (helpers, body) = text.split_once("//BODY").unwrap_or_default();
    let helpers = helpers.split_once("//HELPERS").map_or("", |h| h.1);
    // here the way something is turned stands in three directions, as it can be a mirror image
    let body = body
        .replace("let back = vec4(-o.rot.xyz, o.rot.w);", "")
        .replace("rotate(back, ng)", "(ng * axes)")
        .replace(
            "rotate(back, normalize(eye.cam.xyz - v.world))",
            "(normalize(eye.cam.xyz - v.world) * axes)",
        )
        .replace("rotate(o.rot, ", "(axes * ")
        .replace(
            "textureSampleBias(skin_color, skin_samp",
            "textureSample(t_color, s0",
        )
        .replace(
            "textureSampleBias(skin_fine, skin_samp",
            "textureSample(t_nor, s0",
        )
        .replace(
            "textureSampleBias(skin_extra, skin_samp",
            "textureSample(t_mra, s0",
        )
        .replace(", frame.shift.z)", ")");
    [helpers.into(), body]
}

/// The whole shader, with these patterns.
pub fn source(patterns: &str) -> String {
    let [helpers, body] = prepared(patterns);
    let own = include_str!("living.wgsl")
        .replace("//HELPERS", &helpers)
        .replace("//BODY", &body);
    format!("{}{own}", include_str!("model.wgsl"))
}

/// How one kind of surface is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Painted,
    Ink,
}

/// What shines and appears during an action, as seconds and how much.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glow {
    pub light: Vec<[f32; 2]>,
    pub reveal: Vec<[f32; 2]>,
}

/// The surfaces of one file.
#[derive(Debug, Default)]
pub struct Living {
    pub numbers: Vec<Numbers>,
    /// Of each material.
    pub of: Vec<Option<(usize, Kind)>>,
    pub glows: BTreeMap<String, Glow>,
    /// How much of it has appeared, and how bright it is now, packed as the patterns read it.
    now: AtomicU32,
}

/// Straight from one point to the next.
fn at(list: &[[f32; 2]], t: f32) -> Option<f32> {
    let (first, last) = (list.first()?, list.last()?);
    if t <= first[0] {
        return Some(first[1]);
    }
    let pair = list.windows(2).find(|w| t < w[1][0]);
    Some(pair.map_or(last[1], |w| {
        let k = (t - w[0][0]) / (w[1][0] - w[0][0]).max(1e-6);
        w[0][1] + (w[1][1] - w[0][1]) * k
    }))
}

impl Living {
    pub fn read(l: &mut FileReader, materials: usize) -> Result<Self> {
        if l.bytes(4)? != MARK {
            return Err("bad end of a weapon file".into());
        }
        let numbers: Vec<Numbers> = l.list()?;
        let mut of = Vec::new();
        for [which, kind] in l.list::<[i32; 2]>()? {
            let which = usize::try_from(which).ok();
            if which.is_some_and(|w| w >= numbers.len()) {
                return Err("bad surface of a skin".into());
            }
            let kind = if kind == 1 { Kind::Ink } else { Kind::Painted };
            of.push(which.map(|w| (w, kind)));
        }
        of.resize(materials, None);
        let mut glows = BTreeMap::new();
        for _ in 0..l.count(12)? {
            let action = l.text()?;
            let (light, reveal) = (l.list()?, l.list()?);
            glows.insert(action, Glow { light, reveal });
        }
        Ok(Self {
            numbers,
            of,
            glows,
            now: AtomicU32::new(0),
        })
    }

    /// `doing`: the actions that go on, each with its time.
    pub fn step(&self, doing: &[(&str, f32)]) {
        let (mut shown, mut bright) = (1.0f32, 0.0f32);
        for (action, t) in doing {
            if let Some(g) = self.glows.get(*action) {
                shown = shown.min(at(&g.reveal, *t).unwrap_or(1.0));
                let over = g.light.last().is_none_or(|l| *t > l[0]);
                bright += at(&g.light, *t).filter(|_| !over).unwrap_or(0.0);
            }
        }
        let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        let now = part(shown) << 16 | part(bright / 4.0) << 8;
        self.now.store(now | 1, Relaxed);
    }

    /// The numbers of a surface at this moment.
    pub fn now(&self, which: usize) -> Numbers {
        let mut n = self.numbers[which];
        n[0][3] = self.now.load(Relaxed) as f32;
        n
    }
}

/// The line around something in ink, and the two that slipped to the sides: their colour, how far, and how wide they are.
pub fn lines(n: &Numbers) -> impl Iterator<Item = ([f32; 4], f32)> {
    let [ink, left, right] = [n[SHADE + 1], n[SHADE + 2], n[SHADE + 3]];
    let wide = ink[3];
    [
        (left, -left[3], left[3]),
        (right, right[3], right[3]),
        (ink, 0.0, wide),
    ]
    .into_iter()
    .filter(|l| l.2 > 0.0)
    .map(move |(c, slips, _)| ([c[0], c[1], c[2], slips], wide))
}

pub struct LivingLook {
    pub layout: BindGroupLayout,
    pub painted: RenderPipeline,
    pub ink: RenderPipeline,
    pub line: RenderPipeline,
}

impl LivingLook {
    /// `base`: how every model is drawn. `groups`: what its shader reads. `extra`: the size of what follows a corner.
    pub fn new(d: &Device, base: &Look, groups: [&BindGroupLayout; 2], extra: u64) -> Self {
        let layout = gpu::layout(d, "living", &[Reads::Moving(SIZE)]);
        let shader = gpu::shader(d, "living", &source(PATTERNS.get().map_or("", |p| p)));
        let more = vertex_attr_array![5 => Float32x3, 6 => Float32x3, 7 => Uint32];
        // after the numbers that the materials of the original want
        let more = more.map(|a| VertexAttribute {
            offset: a.offset + 36,
            ..a
        });
        let mut buffers = base.buffers.to_vec();
        buffers.push(VertexBufferLayout {
            array_stride: extra,
            step_mode: VertexStepMode::Vertex,
            attributes: &more,
        });
        let groups = [groups[0], groups[1], &layout];
        let look = |name, vertex, pixel| {
            gpu::pipeline(
                d,
                &Look {
                    name,
                    shader: &shader,
                    vertex,
                    pixel: Some(pixel),
                    groups: &groups,
                    buffers: &buffers,
                    ..base.clone()
                },
            )
        };
        let painted = look("living", "vs_living", "ps_living");
        let ink = look("ink", "vs_living", "ps_ink");
        let line = look("ink line", "vs_line", "ps_line");
        Self {
            layout,
            painted,
            ink,
            line,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_lights_it_and_ends() {
        let glow = Glow {
            light: vec![[0.0, 0.0], [0.5, 4.0], [1.0, 0.0]],
            reveal: vec![[0.0, 0.0], [1.0, 1.0]],
        };
        let l = Living {
            numbers: vec![[[0.0; 4]; NUMBERS]],
            glows: [("a".to_string(), glow)].into(),
            ..Default::default()
        };
        let now = |doing: &[(&str, f32)]| {
            l.step(doing);
            let n = l.now(0)[0][3] as u32;
            (n >> 16, n >> 8 & 255)
        };
        assert_eq!(now(&[("a", 0.5)]), (128, 255));
        assert_eq!(now(&[("a", 2.0)]), (255, 0));
        assert_eq!(now(&[("b", 0.0)]), (255, 0));
    }

    #[test]
    fn nothing_of_the_other_shader_is_left() {
        let text = "//HELPERS\nfn f() {}\n//BODY\nlet back = vec4(-o.rot.xyz, o.rot.w);\nlet a = rotate(back, ng);\nn = normalize(rotate(o.rot, x));";
        let [helpers, body] = prepared(text);
        assert!(helpers.contains("fn f()"));
        assert!(!body.contains("rot"), "{body}");
        assert!(body.contains("normalize((axes * x))"));
    }
}
