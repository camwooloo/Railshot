//! The agents the bots can be. All of them together take too much video memory, so only a few are loaded: the ones on the map and the next
//! ones. Whoever leaves the map gives its place to another, read in the background.
use crate::assets::reader::{FileReader, Result};
use crate::random::Random;
use crate::render::model::{Coat, Model, Painting};
use crate::weapons::glows::WeaponEffects;
use crate::weapons::hands::{Agent, load_agents, open_look, read_look};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::thread::{JoinHandle, spawn};
use wgpu::TextureView;

pub const VERSION: &[u8; 4] = b"TRA4";
/// On the map at the same time; more bots than this repeat them.
pub const MOST: usize = 12;
/// How many are ready besides those on the map.
const NEXT: usize = 3;
/// The agent of the player, for the body it leaves: apart from the others, which no bot takes.
pub const PLAYER: i32 = 1000;

pub struct AgentBody {
    pub model: Model,
    pub coat: Arc<Coat>,
    /// Which of the two bodies of `BotSkeleton` it copies.
    pub body: usize,
    pub file: String,
    /// The one of the interface.
    pub portrait: Option<TextureView>,
    /// Always on: the face of KAY/O.
    pub fx: WeaponEffects,
    /// Bone of the shared body that each bone copies, filled when first drawn.
    pub(super) from: OnceLock<Vec<Option<usize>>>,
}

pub fn read_agent(painting: &Painting, file: &Path, name: &str) -> Result<AgentBody> {
    let b = open_look(file, VERSION)?;
    let l = &mut FileReader::new(&b[4..]);
    let (model, coat) = read_look(l, painting)?;
    let body = l.int()?.clamp(0, 1) as usize;
    let portrait = usize::try_from(l.int()?).ok();
    let portrait = portrait.and_then(|k| coat.textures().get(k)?.clone());
    let fx = WeaponEffects::read(l, Some(&painting.kit), coat.mat.len(), false)?;
    Ok(AgentBody {
        model,
        coat,
        body,
        file: name.into(),
        portrait,
        fx,
        from: OnceLock::new(),
    })
}

type Load = JoinHandle<Result<AgentBody>>;

fn result(l: Load) -> Result<AgentBody> {
    l.join()
        .unwrap_or_else(|_| Err("reading the agent failed".into()))
}

pub struct AgentPool {
    painting: Arc<Painting>,
    folder: PathBuf,
    known: Vec<Agent>,
    /// Could not be read.
    bad: Vec<String>,
    places: Vec<Option<Arc<AgentBody>>>,
    /// Was on the map: gives its place when it leaves.
    worn: Vec<bool>,
    load: Option<Load>,
    loading: usize,
    loading_file: String,
    random: Random,
    player: Option<Arc<AgentBody>>,
    /// The one in `player`, or being read.
    player_file: String,
    player_load: Option<Load>,
    /// For tests: just this agent.
    pub only: String,
}

impl AgentPool {
    pub fn new(painting: &Arc<Painting>, folder: &Path, seed: u32) -> Self {
        let mut a = Self {
            painting: painting.clone(),
            folder: folder.into(),
            known: Vec::new(),
            bad: Vec::new(),
            places: Vec::new(),
            worn: Vec::new(),
            load: None,
            loading: 0,
            loading_file: String::new(),
            random: Random::new(seed),
            player: None,
            player_file: String::new(),
            player_load: None,
            only: String::new(),
        };
        a.refresh();
        a
    }

    /// Reads the list again: the extraction adds agents one by one.
    pub fn refresh(&mut self) {
        self.known = load_agents(&self.folder);
        if !self.only.is_empty() {
            self.known
                .retain(|a| a.name == self.only || a.file == self.only);
        }
    }

    pub fn known(&self) -> usize {
        self.known.len()
    }

    pub fn at(&self, place: i32) -> Option<&Arc<AgentBody>> {
        if place == PLAYER {
            return self.player.as_ref();
        }
        self.places.get(usize::try_from(place).ok()?)?.as_ref()
    }

    pub fn portrait(&self, place: i32) -> Option<&TextureView> {
        self.at(place)?.portrait.as_ref()
    }

    /// Of one of the loaded ones, by lot.
    pub fn any_portrait(&mut self) -> Option<&TextureView> {
        let all = self.places.iter().flatten();
        let loaded: Vec<_> = all.filter_map(|a| a.portrait.as_ref()).collect();
        (!loaded.is_empty()).then(|| loaded[self.random.pick(loaded.len())])
    }

    /// For `Bots::agents`.
    pub fn bodies(&self) -> Vec<i32> {
        let body = |p: &Option<Arc<AgentBody>>| p.as_ref().map_or(-1, |p| p.body as i32);
        self.places.iter().map(body).collect()
    }

    fn read(&self, file: &str) -> Load {
        let (painting, name) = (self.painting.clone(), file.to_owned());
        let path = self.folder.join(format!("{file}.agent"));
        spawn(move || read_agent(&painting, &path, &name))
    }

    /// Which agent the player is, once per frame; reads it in the background.
    pub fn wear(&mut self, file: &str) {
        if let Some(l) = self.player_load.take() {
            if !l.is_finished() {
                self.player_load = Some(l);
                return;
            }
            self.player = result(l).ok().map(Arc::new);
        }
        if file == self.player_file || self.known.iter().all(|a| a.file != file) {
            return;
        }
        self.player_file = file.into();
        self.player_load = Some(self.read(file));
    }

    fn start(&mut self, place: usize) -> bool {
        let is_new = |a: &&Agent| {
            self.places.iter().flatten().all(|p| p.file != a.file) && !self.bad.contains(&a.file)
        };
        let choices: Vec<_> = self.known.iter().filter(is_new).collect();
        if choices.is_empty() {
            return false;
        }
        self.loading_file = choices[self.random.pick(choices.len())].file.clone();
        self.loading = place;
        self.load = Some(self.read(&self.loading_file));
        true
    }

    /// One step: receives what finished loading and starts the next one. `used`: places on the map now. `living`: bots of the match.
    /// `wait`: until all are there.
    pub fn step(&mut self, used: &[i32], living: usize, wait: bool) {
        let all = living.min(MOST) + NEXT;
        if self.places.len() < all {
            self.places.resize(all, None);
            self.worn.resize(all, false);
        }
        let on_map = |i: usize| used.contains(&(i as i32));
        for (i, worn) in self.worn.iter_mut().enumerate() {
            *worn |= on_map(i);
        }
        loop {
            if let Some(l) = self.load.take() {
                if !wait && !l.is_finished() {
                    self.load = Some(l);
                    return;
                }
                match result(l) {
                    Ok(_) if on_map(self.loading) => return, // its place was taken meanwhile; another one will come
                    Ok(fresh) => {
                        self.places[self.loading] = Some(Arc::new(fresh));
                        self.worn[self.loading] = false;
                    }
                    Err(_) => self.bad.push(std::mem::take(&mut self.loading_file)),
                }
            }
            let empty = self.places.iter().position(Option::is_none);
            let left = || (0..self.places.len()).find(|&i| self.worn[i] && !on_map(i));
            let Some(place) = empty.or_else(left) else {
                return;
            };
            if !self.start(place) || !wait {
                return;
            }
        }
    }

    /// Enough for everybody, or nothing else to load.
    pub fn ready(&self, living: usize) -> bool {
        self.places.iter().flatten().count() >= living.min(MOST) || self.load.is_none()
    }
}
