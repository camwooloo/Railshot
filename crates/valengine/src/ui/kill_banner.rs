//! Kill banner: the animated panel shown on every kill, with the drawings, animation and sounds of the skin's collection.
//! Everything is already computed in the files: layers of pictures, and where each one is at every moment.
use crate::assets::materials::read_texture;
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::audio::Speaker;
use crate::audio::event::{SoundEvent, read_events};
use crate::files::read_whole;
use crate::render::gpu::{self, Look, Reads, see};
use crate::render::renderer::Renderer;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use wgpu::*;

/// What is used when the skin has none of its own.
const USUAL: &str = "KillBannerData_Base";
/// Kills of a round that have an animation of their own, each with and without a headshot.
const TURNS: usize = 6;
/// How many collections stay read: swapping weapons does not read again.
const KEEPS: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    m: [f32; 4],
    t: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    mat: [f32; 4],
    ex: [f32; 4],
    who: [f32; 4],
}

struct Tex {
    view: TextureView,
    /// Ready for one agent; with another one, the shader makes it in this color.
    portrait: Option<[f32; 3]>,
}

#[derive(Clone, Copy)]
struct Frame {
    tex: Option<usize>,
    uv: [f32; 4],
}

/// Matrix of the unit rectangle (6), color (4), how much has dissolved, place inside the material (4), material opacity.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instant {
    t: f32,
    v: [f32; 16],
}

/// One picture of the panel.
struct Sheet {
    tex: Option<usize>,
    /// The order it dissolves in, and what goes over it.
    dissolves: Option<(usize, usize)>,
    from: f32,
    fps: f32,
    frames: Vec<Frame>,
    instants: Vec<Instant>,
}

impl Sheet {
    /// The picture that shows now, and which part of it.
    fn picture(&self, t: f32) -> Option<(usize, [f32; 4])> {
        if self.frames.is_empty() {
            return Some((self.tex?, [0.0, 0.0, 1.0, 1.0]));
        }
        let n = ((t - self.from) * self.fps + 1e-3).floor() as i32 - 1;
        let f = self.frames[usize::try_from(n).ok()?.min(self.frames.len() - 1)];
        Some((f.tex?, f.uv))
    }

    /// Nothing before its first moment.
    fn at(&self, t: f32) -> Option<[f32; 16]> {
        let after = self.instants.partition_point(|i| i.t <= t);
        let p = &self.instants[after.checked_sub(1)?];
        let q = self.instants.get(after).unwrap_or(p);
        let u = if q.t > p.t {
            (t - p.t) / (q.t - p.t)
        } else {
            0.0
        };
        Some(std::array::from_fn(|i| p.v[i] + (q.v[i] - p.v[i]) * u))
    }
}

struct Show {
    lasts: f32,
    sheets: Vec<Sheet>,
}

struct Collection {
    name: String,
    tex: Vec<Arc<Tex>>,
    shows: Vec<Show>,
    appears: Option<Arc<SoundEvent>>,
    head: [Option<Arc<SoundEvent>>; TURNS],
}

/// How a skin chooses its banner.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    One,
    /// By the kills of the round (ORA) or by the variant that was rolled (Popmonz): in both, what the weapon shows.
    ByState,
}

#[derive(Clone, Default)]
struct Choice {
    mode: Mode,
    names: Vec<String>,
}

struct Set {
    mode: Mode,
    all: Result<Vec<Arc<Collection>>>,
}

/// Where they are, and what is already read. Each reading thread has it.
struct Store {
    device: Device,
    queue: Queue,
    folder: PathBuf,
    /// The uncensored drawing, when the game has one: the skull of the common banner.
    skull: bool,
    tex: Mutex<HashMap<String, Weak<Tex>>>,
    /// The sounds stay: they may be playing when the collection leaves.
    sounds: Arc<Mutex<HashMap<String, Arc<SoundEvent>>>>,
}

fn bytes_of(file: &Path, mark: &[u8; 4]) -> Result<Vec<u8>> {
    let name = || file.file_name().unwrap_or_default().to_string_lossy();
    let b = read_whole(file).map_err(|_| format!("missing {}", name()))?;
    if b.get(..4) != Some(mark) {
        return Err(format!("bad file {}", name()));
    }
    Ok(b)
}

impl Store {
    fn texture(&self, name: &str) -> Result<Arc<Tex>> {
        if let Some(t) = self.tex.lock().unwrap().get(name).and_then(Weak::upgrade) {
            return Ok(t);
        }
        let folder = self.folder.join("tex");
        let whole = folder.join(format!("{name}.mature.tex"));
        let file = if self.skull && whole.exists() {
            whole
        } else {
            folder.join(format!("{name}.tex"))
        };
        let b = bytes_of(&file, b"TRT1")?;
        let bad = || format!("bad texture {name}");
        let t = read_texture(&mut FileReader::new(&b[4..])).map_err(|_| bad())?;
        if t.w > 8192 || t.h > 8192 {
            return Err(bad());
        }
        let view = gpu::picture(&self.device, &self.queue, &t).ok_or_else(bad)?;
        let portrait = name.strip_prefix("Portrait_").map(|color| {
            let end = color.find(|c: char| !c.is_ascii_hexdigit());
            let color = u64::from_str_radix(&color[..end.unwrap_or(color.len())], 16).unwrap_or(0);
            std::array::from_fn(|k| ((color >> (16 - 8 * k) & 255) as f32 / 255.0).powf(2.2))
        });
        let t = Arc::new(Tex { view, portrait });
        self.tex
            .lock()
            .unwrap()
            .insert(name.into(), Arc::downgrade(&t));
        Ok(t)
    }

    fn sound(&self, name: &str) -> Result<Arc<SoundEvent>> {
        if let Some(e) = self.sounds.lock().unwrap().get(name) {
            return Ok(e.clone());
        }
        let b = bytes_of(
            &self.folder.join("sound").join(format!("{name}.sound")),
            b"TRS1",
        )?;
        let mut all = read_events(&mut FileReader::new(&b[4..]))?;
        let e = all.pop().filter(|_| all.is_empty());
        let e = Arc::new(e.ok_or_else(|| format!("bad sound {name}"))?);
        let mut sounds = self.sounds.lock().unwrap();
        Ok(sounds.entry(name.into()).or_insert(e).clone())
    }

    fn read(&self, name: &str) -> Result<Arc<Collection>> {
        let b = bytes_of(&self.folder.join(format!("{name}.banner")), b"TRV1")?;
        let l = &mut FileReader::new(&b[4..]);
        let bad = || format!("bad banner {name}");
        let place = |k: i32, of: usize| match usize::try_from(k) {
            Ok(k) if k < of => Ok(Some(k)),
            _ if k == -1 => Ok(None),
            _ => Err(bad()),
        };
        let mut tex = Vec::new();
        for _ in 0..l.count(4)? {
            tex.push(self.texture(&l.text()?)?);
        }
        let mut shows = Vec::new();
        for _ in 0..l.count(8)? {
            let lasts = l.float()?;
            let mut sheets = Vec::new();
            for _ in 0..l.count(24)? {
                let picture = place(l.int()?, tex.len())?;
                let order = place(l.int()?, tex.len())?;
                let cover = place(l.int()?, tex.len())?;
                let (from, fps) = (l.float()?, l.float()?);
                let mut frames = Vec::new();
                for _ in 0..l.count(20)? {
                    frames.push(Frame {
                        tex: place(l.int()?, tex.len())?,
                        uv: l.one()?,
                    });
                }
                let instants: Vec<Instant> = l.list()?;
                if instants.is_empty()
                    || picture.is_none() && frames.is_empty()
                    || order.is_none() != cover.is_none()
                {
                    return Err(bad());
                }
                sheets.push(Sheet {
                    tex: picture,
                    dissolves: order.zip(cover),
                    from,
                    fps,
                    frames,
                    instants,
                });
            }
            shows.push(Show { lasts, sheets });
        }
        if shows.len() != TURNS * 2 {
            return Err(bad());
        }
        // when it appears, one that nothing plays, and with a headshot by kill
        let ids: [i32; 8] = l.one()?;
        let mut sounds = Vec::new();
        for _ in 0..l.count(4)? {
            sounds.push(self.sound(&l.text()?)?);
        }
        let mut heard = Vec::new();
        for id in ids {
            heard.push(place(id, sounds.len())?.map(|k| sounds[k].clone()));
        }
        Ok(Arc::new(Collection {
            name: name.into(),
            tex,
            shows,
            appears: heard[0].clone(),
            head: std::array::from_fn(|k| heard[2 + k].clone()),
        }))
    }

    fn read_all(&self, c: &Choice) -> Set {
        let mut already: HashMap<&str, Arc<Collection>> = HashMap::new();
        let mut all = || {
            let mut r = Vec::new();
            for name in &c.names {
                let one = match already.get(name.as_str()) {
                    Some(one) => one.clone(),
                    None => self.read(name)?,
                };
                already.insert(name, one.clone());
                r.push(one);
            }
            Ok(r)
        };
        Set {
            mode: c.mode,
            all: all(),
        }
    }
}

/// The last part of the path of a skin's color, and which banners it has.
fn read_list(text: &str) -> HashMap<String, Choice> {
    let line = |l: &str| {
        let mut parts = l.split('\t');
        let (color, mode) = (parts.next()?, parts.next()?);
        let names: Vec<String> = parts.map(str::to_owned).collect();
        let by_state = mode == names::KILL || mode == names::STATE;
        let mode = if by_state { Mode::ByState } else { Mode::One };
        let color = color.rsplit('/').next()?.to_owned();
        (!names.is_empty()).then_some((color, Choice { mode, names }))
    };
    text.lines().filter_map(line).collect()
}

/// One kill.
#[derive(Clone)]
struct Request {
    turn: i32,
    head: bool,
    state: i32,
    now: f64,
}

/// What is on the screen.
struct OnScreen {
    from: Arc<Collection>,
    show: usize,
    since: f64,
    /// What each picture reads, made the first time it is drawn.
    groups: HashMap<(usize, Option<(usize, usize)>), BindGroup>,
}

pub struct KillBanner {
    store: Arc<Store>,
    list: HashMap<String, Choice>,
    color: Option<String>,
    /// The one in use is the last.
    ready: Vec<(String, Arc<OnceLock<Set>>)>,
    error: Option<String>,
    waits: Option<Request>,
    victim: Option<TextureView>,
    screen: Option<OnScreen>,
    layout: BindGroupLayout,
    numbers: BindGroup,
    plain: RenderPipeline,
    dissolving: RenderPipeline,
}

impl KillBanner {
    /// `folder`: the one with list.txt.
    pub fn new(v: &mut Renderer, folder: &Path) -> Result<Self> {
        let text = std::fs::read(folder.join("list.txt")).map_err(|_| "missing banner list")?;
        let device = v.device.clone();
        let (moving, numbers) = v.moving(size_of::<Numbers>() as u64);
        let layout = gpu::layout(
            &device,
            "kill banner",
            &[Reads::Picture, Reads::Picture, Reads::Picture, Reads::Mixes],
        );
        let shader = gpu::shader(&device, "kill banner", include_str!("kill_banner.wgsl"));
        let over = BlendState {
            alpha: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            ..gpu::OVER
        };
        let look = |pixel| {
            gpu::pipeline(
                &device,
                &Look {
                    name: "kill banner",
                    shader: &shader,
                    vertex: "vs",
                    pixel: Some(pixel),
                    groups: &[&moving, &layout],
                    buffers: &[],
                    targets: &[(v.format, Some(over))],
                    depth: None,
                    strip: true,
                    cull: None,
                    unclipped: false,
                },
            )
        };
        let (plain, dissolving) = (look("ps"), look("psM"));
        Ok(Self {
            store: Arc::new(Store {
                device: device.clone(),
                queue: v.queue.clone(),
                folder: folder.into(),
                skull: true,
                tex: Default::default(),
                sounds: Default::default(),
            }),
            list: read_list(&String::from_utf8_lossy(&text)),
            color: None,
            ready: Vec::new(),
            error: None,
            waits: None,
            victim: None,
            screen: None,
            layout,
            numbers,
            plain,
            dissolving,
        })
    }

    pub fn knows(&self, color: &str) -> bool {
        color.is_empty() || self.list.contains_key(color)
    }

    /// What went wrong the last time one was asked for.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The one on the screen.
    pub fn in_use(&self) -> Option<&str> {
        self.screen.as_ref().map(|s| s.from.name.as_str())
    }

    /// Uncensored drawing, when the game has one.
    pub fn skull(&mut self, yes: bool) {
        if yes == self.store.skull {
            return;
        }
        self.store = Arc::new(Store {
            device: self.store.device.clone(),
            queue: self.store.queue.clone(),
            folder: self.store.folder.clone(),
            skull: yes,
            tex: Default::default(),
            sounds: self.store.sounds.clone(),
        });
        self.ready.clear();
        self.screen = None;
        if let Some(color) = self.color.take() {
            self.prepare(&color);
        }
    }

    /// Reads the banner of the skin in use in the background. `color`: name of the skin color; empty, the common banner.
    pub fn prepare(&mut self, color: &str) {
        if self.color.as_deref() == Some(color) {
            return;
        }
        self.color = Some(color.into());
        if let Some(k) = self.ready.iter().position(|r| r.0 == color) {
            let one = self.ready.remove(k);
            self.ready.push(one);
            return;
        }
        let usual = || Choice {
            mode: Mode::One,
            names: vec![USUAL.into()],
        };
        let choice = self.list.get(color).cloned().unwrap_or_else(usual);
        let slot = Arc::new(OnceLock::new());
        self.ready.push((color.into(), slot.clone()));
        let store = self.store.clone();
        std::thread::spawn(move || slot.set(store.read_all(&choice)));
        while self.ready.len() > KEEPS {
            let last = self.ready.len() - 1;
            let Some(k) = self.ready[..last].iter().position(|r| r.1.get().is_some()) else {
                break;
            };
            self.ready.remove(k);
        }
    }

    pub fn loading(&self) -> bool {
        self.ready.last().is_some_and(|r| r.1.get().is_none())
    }

    /// Starts it, if it is there. True when it did, or when it never will.
    fn begin(&mut self, p: &Request) -> bool {
        let Some(set) = self.ready.last().and_then(|r| r.1.get()) else {
            return false;
        };
        match &set.all {
            Ok(all) => {
                let which = match set.mode {
                    Mode::One => 0,
                    Mode::ByState => p.state.max(0) as usize % all.len(),
                };
                let turn = p.turn.clamp(1, TURNS as i32) as usize - 1;
                self.screen = Some(OnScreen {
                    from: all[which].clone(),
                    show: turn + if p.head { TURNS } else { 0 },
                    since: p.now,
                    groups: HashMap::new(),
                });
            }
            Err(e) => self.error = Some(e.clone()),
        }
        self.waits = None;
        true
    }

    /// One kill: starts from zero, over whatever is on screen. `turn`: kill number in the round; `state`: the variant on the weapon
    /// (ORA, Popmonz). `victim`: portrait of the agent of who died, for the banner that shows it (Phaseguard).
    /// True when the collection has its own headshot sound, which was then played in place of the common one.
    pub fn show(
        &mut self,
        speaker: &mut dyn Speaker,
        turn: i32,
        head: bool,
        state: i32,
        now: f64,
        victim: Option<&TextureView>,
    ) -> bool {
        self.victim = victim.cloned();
        if let Some(s) = &mut self.screen {
            s.groups.clear();
        }
        let p = Request {
            turn,
            head,
            state,
            now,
        };
        if !self.begin(&p) {
            self.waits = Some(p);
            return false;
        }
        let Some(s) = self.screen.as_ref().filter(|s| s.since == now) else {
            return false;
        };
        if let Some(e) = &s.from.appears {
            speaker.play(e, 0.0, false);
        }
        let of_head = s.from.head[s.show % TURNS].as_ref().filter(|_| head);
        if let Some(e) = of_head {
            speaker.play(e, 0.0, false);
        }
        of_head.is_some()
    }

    /// Over the image, after `Renderer::close`.
    pub fn draw(&mut self, v: &mut Renderer, window: &TextureView, now: f64) {
        if let Some(p) = self.waits.take() {
            // the kill arrived before the read finished
            if now - p.now <= 1.0 && !self.begin(&p) {
                self.waits = Some(p);
            }
        }
        let Some(s) = &mut self.screen else { return };
        let t = (now - s.since) as f32;
        let show = &s.from.shows[s.show];
        if t >= show.lasts {
            self.screen = None;
            return;
        }
        // the game's panel stays in the middle, at 80% of the height, on a screen designed for 1080 lines
        let (width, height) = v.screen_size();
        let (e, cx, cy) = (height / 1080.0, width * 0.5, height * 0.8);
        let mut pass = None;
        for f in &show.sheets {
            let Some(v16) = f.at(t) else { continue };
            let Some((tx, uv)) = f.picture(t) else {
                continue;
            };
            if v16[9] * v16[15] < 0.001 {
                continue;
            }
            let image = &s.from.tex[tx];
            let agent = self.victim.as_ref().filter(|_| image.portrait.is_some());
            let [r, g, b] = image.portrait.unwrap_or_default();
            let n = Numbers {
                m: [v16[0] * e, v16[1] * e, v16[2] * e, v16[3] * e],
                t: [v16[4] * e + cx, v16[5] * e + cy, 2.0 / width, 2.0 / height],
                uv,
                color: [v16[6], v16[7], v16[8], v16[9]],
                mat: [v16[11], v16[12], v16[13], v16[14]],
                ex: [v16[10], v16[15], 0.0, 0.0],
                who: [r, g, b, if agent.is_some() { 1.0 } else { 0.0 }],
            };
            let at = v.put(&n);
            let group = s.groups.entry((tx, f.dissolves)).or_insert_with(|| {
                let of = |k: Option<usize>| {
                    k.map_or(see(&v.shared.nothing), |k| see(&s.from.tex[k].view))
                };
                let what = [
                    agent.map_or(see(&image.view), |a| see(a)),
                    of(f.dissolves.map(|d| d.0)),
                    of(f.dissolves.map(|d| d.1)),
                    BindingResource::Sampler(&v.shared.edge),
                ];
                gpu::group(&v.device, "kill banner", &self.layout, &what)
            });
            let pass = pass.get_or_insert_with(|| v.interface(window));
            pass.set_pipeline(match f.dissolves {
                Some(_) => &self.dissolving,
                None => &self.plain,
            });
            pass.set_bind_group(0, &self.numbers, &[at]);
            pass.set_bind_group(1, &*group, &[]);
            pass.draw(0..4, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_says_which_banners_a_color_has() {
        let list = read_list(
            "/A/B/Red\tso\tOne\r\n/A/Blue\tabate\tOne\tTwo\nbroken\tso\n/A/Green\testado\tX\n",
        );
        assert_eq!(list.len(), 3);
        assert!(list["Red"].mode == Mode::One && list["Red"].names == ["One"]);
        assert!(list["Blue"].mode == Mode::ByState && list["Blue"].names.len() == 2);
        assert!(list["Green"].mode == Mode::ByState);
    }

    #[test]
    fn a_sheet_moves_between_its_moments() {
        let of = |t, x| Instant { t, v: [x; 16] };
        let uv = |k: f32| Frame {
            tex: Some(k as usize),
            uv: [k; 4],
        };
        let s = Sheet {
            tex: None,
            dissolves: None,
            from: 1.0,
            fps: 10.0,
            frames: vec![uv(0.0), uv(1.0)],
            instants: vec![of(1.0, 0.0), of(2.0, 4.0), of(2.0, 6.0)],
        };
        assert!(s.at(0.5).is_none());
        assert_eq!(s.at(1.5).unwrap()[0], 2.0);
        assert_eq!(s.at(2.0).unwrap()[15], 6.0);
        assert_eq!(s.at(9.0).unwrap()[3], 6.0);
        assert!(s.picture(1.05).is_none());
        assert_eq!(s.picture(1.1).unwrap().0, 0);
        assert_eq!(s.picture(5.0).unwrap().0, 1);
    }
}
