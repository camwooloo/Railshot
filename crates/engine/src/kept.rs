//! Files of one kind that a project keeps in a folder of its own, one for each thing by name, with ready-made ones behind them.
//! A project's file of the same name takes the place of a ready one, and every change can be undone.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What can be kept this way.
pub trait Kept: Clone + PartialEq + Serialize + DeserializeOwned + Default + 'static {
    const FOLDER: &'static str;
    /// What one is called in messages, such as "skin".
    const ONE: &'static str;
    fn ready() -> &'static [(&'static str, &'static str)];
    fn check(&self) -> Result<(), String>;

    fn from_value(v: Value) -> Result<Self, String> {
        let one: Self = serde_json::from_value(v).map_err(|e| e.to_string())?;
        one.check()?;
        Ok(one)
    }
    fn read(text: &str) -> Result<Self, String> {
        Self::from_value(
            serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?,
        )
    }
    /// Without what has its usual value.
    fn brief(&self) -> Value {
        let (all, usual) = (
            serde_json::to_value(self).unwrap_or_default(),
            serde_json::to_value(Self::default()).unwrap_or_default(),
        );
        crate::vfx::tidy(match (all, usual) {
            (Value::Object(a), Value::Object(u)) => {
                Value::Object(a.into_iter().filter(|(k, v)| u.get(k) != Some(v)).collect())
            }
            (a, _) => a,
        })
    }
    /// The same with other values: what is named replaces what was there, maps are joined, and null takes something away.
    fn changed(&self, changes: &Value) -> Result<Self, String> {
        if !changes.is_object() {
            return Err("'changes' must be an object with what should be different".into());
        }
        let mut now = serde_json::to_value(self).map_err(|e| e.to_string())?;
        join(&mut now, changes, &mut vec![])?;
        Self::from_value(now)
    }
}

/// Lists are changed by number, as {"layers": {"0": {"speed": 2}}}, "+" adds one, and a whole list replaces the old one.
fn join(into: &mut Value, from: &Value, at: &mut Vec<String>) -> Result<(), String> {
    match (into, from) {
        (Value::Array(list), Value::Object(new)) => {
            let mut gone = vec![];
            for (k, v) in new {
                if k == "+" {
                    list.push(v.clone());
                    continue;
                }
                let i = k
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < list.len())
                    .ok_or_else(|| {
                        format!(
                            "{} has {} entries, numbered from 0, and no '{k}'",
                            at.join("."),
                            list.len()
                        )
                    })?;
                if v.is_null() {
                    gone.push(i);
                } else {
                    at.push(k.clone());
                    join(&mut list[i], v, at)?;
                    at.pop();
                }
            }
            gone.sort();
            gone.into_iter().rev().for_each(|i| drop(list.remove(i)));
        }
        (Value::Object(old), Value::Object(new)) => {
            for (k, v) in new {
                if v.is_null() {
                    old.remove(k);
                } else if let Some(o) = old.get_mut(k).filter(|o| !o.is_null()) {
                    at.push(k.clone());
                    join(o, v, at)?;
                    at.pop();
                } else {
                    old.insert(k.clone(), v.clone());
                }
            }
        }
        (old, new) => *old = new.clone(),
    }
    Ok(())
}

type Own<T> = Option<Arc<T>>;

pub struct Store<T> {
    folder: PathBuf,
    own: BTreeMap<String, Arc<T>>,
    /// Goes up with every change.
    pub revision: u64,
    /// What each was before a change that isn't written down yet. None for one that the project didn't have.
    open: BTreeMap<String, Own<T>>,
    past: BTreeMap<String, Vec<Own<T>>>,
    future: BTreeMap<String, Vec<Own<T>>>,
}

impl<T: Kept> Store<T> {
    pub fn open(root: &Path) -> Self {
        let mut s = Self {
            folder: root.join(T::FOLDER),
            own: BTreeMap::new(),
            revision: 0,
            open: BTreeMap::new(),
            past: BTreeMap::new(),
            future: BTreeMap::new(),
        };
        for e in s.refresh() {
            eprintln!("{e}");
        }
        s
    }
    /// Another program may have changed the files. Gives back what is wrong with those that can't be used.
    pub fn refresh(&mut self) -> Vec<String> {
        let (mut wrong, mut own) = (vec![], BTreeMap::new());
        for f in std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = f.path();
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if path.extension().is_none_or(|e| e != "json")
                || crate::assets::plain_name(&name).is_err()
            {
                continue;
            }
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| T::read(&t))
            {
                Ok(e) => {
                    let same = self.own.get(&name).filter(|o| ***o == e).cloned();
                    own.insert(name, same.unwrap_or_else(|| Arc::new(e)));
                }
                Err(e) => wrong.push(format!("{}/{name}.json: {e}", T::FOLDER)),
            }
        }
        // Changes that somebody is in the middle of stay.
        for name in self.open.keys() {
            if let Some(e) = self.own.get(name) {
                own.insert(name.clone(), e.clone());
            }
        }
        if own != self.own {
            self.own = own;
            self.revision += 1;
        }
        wrong
    }
    pub fn get(&self, name: &str) -> Option<Arc<T>> {
        self.own.get(name).cloned().or_else(|| ready(name))
    }
    pub fn find(&self, name: &str) -> Result<Arc<T>, String> {
        self.get(name).ok_or_else(|| {
            format!(
                "there is no {} '{name}'. There are: {}",
                T::ONE,
                self.names().join(", ")
            )
        })
    }
    /// The project's own, and then the ready ones.
    pub fn names(&self) -> Vec<String> {
        let rest = T::ready()
            .iter()
            .map(|r| r.0)
            .filter(|n| !self.own.contains_key(*n))
            .map(str::to_string);
        self.own.keys().cloned().chain(rest).collect()
    }
    pub fn is_own(&self, name: &str) -> bool {
        self.own.contains_key(name)
    }
    /// Use it from now on, without writing it to its file yet. `commit` does that.
    pub fn edit(&mut self, name: &str, e: T) {
        let before = self.own.insert(name.into(), Arc::new(e));
        self.open.entry(name.into()).or_insert(before);
        self.revision += 1;
    }
    /// Write down what `edit` has changed, as one step that can be undone.
    pub fn commit(&mut self, name: &str) -> Result<(), String> {
        let Some(before) = self.open.remove(name) else {
            return Ok(());
        };
        if before == self.own.get(name).cloned() {
            return Ok(());
        }
        let past = self.past.entry(name.into()).or_default();
        past.push(before);
        if past.len() > 100 {
            past.remove(0);
        }
        self.future.remove(name);
        self.write(name)
    }
    pub fn save(&mut self, name: &str, e: T) -> Result<(), String> {
        e.check()?;
        crate::assets::plain_name(name)?;
        self.commit(name)?;
        self.edit(name, e);
        self.commit(name)
    }
    /// Bring the file in line with what is used. Without an own version there is no file.
    fn write(&self, name: &str) -> Result<(), String> {
        let path = self
            .folder
            .join(format!("{}.json", crate::assets::plain_name(name)?));
        let Some(e) = self.own.get(name) else {
            return if path.exists() {
                std::fs::remove_file(path).map_err(|e| e.to_string())
            } else {
                Ok(())
            };
        };
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(&e.brief()).map_err(|e| e.to_string())? + "\n";
        std::fs::write(&path, text).map_err(|e| format!("the {} could not be saved: {e}", T::ONE))
    }
    /// Remove the project's own one. A ready one of the same name is back then. It can be undone.
    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        self.commit(name)?;
        let old = self
            .own
            .remove(name)
            .ok_or(format!("'{name}' is not a {} of this project", T::ONE))?;
        self.past.entry(name.into()).or_default().push(Some(old));
        self.future.remove(name);
        self.revision += 1;
        self.write(name)
    }
    pub fn can(&self, name: &str) -> (bool, bool) {
        let any = |m: &BTreeMap<String, Vec<Own<T>>>| m.get(name).is_some_and(|v| !v.is_empty());
        (
            any(&self.past) || self.open.contains_key(name),
            any(&self.future),
        )
    }
    /// Take the last change back, or make it again. False if there is none.
    pub fn undo(&mut self, name: &str, again: bool) -> Result<bool, String> {
        self.commit(name)?;
        let (from, to) = if again {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        let Some(new) = from.get_mut(name).and_then(Vec::pop) else {
            return Ok(false);
        };
        let old = match new {
            Some(e) => self.own.insert(name.into(), e),
            None => self.own.remove(name),
        };
        to.entry(name.into()).or_default().push(old);
        self.revision += 1;
        self.write(name)?;
        Ok(true)
    }
    pub fn free_name(&self, like: &str) -> String {
        let taken = self.names();
        std::iter::once(like.to_string())
            .chain((2..).map(|i| format!("{like}-{i}")))
            .find(|n| !taken.contains(n))
            .unwrap_or_default()
    }
    /// The commands that all kinds share: list, read, write, change and delete, each followed by `_ONE`. `facts` is what to know about one.
    pub fn answer(
        &mut self,
        command: &str,
        args: &Value,
        facts: impl Fn(&str, &T) -> Value,
    ) -> Result<Value, String> {
        let name = || args["name"].as_str().ok_or("'name' is needed");
        let verb = command.split('_').next().unwrap_or("");
        for problem in self.refresh() {
            if args["name"]
                .as_str()
                .is_some_and(|n| problem.starts_with(&format!("{}/{n}.json", T::FOLDER)))
                && verb != "write"
            {
                return Err(problem);
            }
        }
        let tell = |s: &Self, name: &str| -> Result<Value, String> {
            let one = s.find(name)?;
            let mut v = json!({ "name": name, "file": if s.is_own(name) { json!(format!("{}/{name}.json", T::FOLDER)) } else { Value::Null } });
            if let (Value::Object(a), Value::Object(b)) = (&mut v, facts(name, &one)) {
                a.extend(b);
            }
            Ok(v)
        };
        match verb {
            "list" => self
                .names()
                .iter()
                .map(|n| tell(self, n))
                .collect::<Result<Vec<_>, _>>()
                .map(|all| json!({ T::FOLDER: all })),
            "read" => {
                let mut v = tell(self, name()?)?;
                v[T::ONE] = self.find(name()?)?.brief();
                Ok(v)
            }
            "write" => {
                self.save(name()?, T::from_value(args[T::ONE].clone())?)?;
                tell(self, name()?)
            }
            "change" if args["undo"] == true => {
                if !self.undo(name()?, false)? {
                    return Err(format!(
                        "nothing was changed about '{}' since the engine started",
                        name()?
                    ));
                }
                tell(self, name()?)
            }
            "change" => {
                let new = self.find(name()?)?.changed(&args["changes"])?;
                let to = args["save_as"].as_str().unwrap_or(name()?);
                self.save(to, new)?;
                tell(self, to)
            }
            "delete" => {
                self.remove(name()?)?;
                Ok(
                    json!({ "deleted": name()?, "back_to_the_ready_one": self.get(name()?).is_some() }),
                )
            }
            _ => Err(format!("unknown command '{command}'")),
        }
    }
}

/// A ready-made one.
pub fn ready<T: Kept>(name: &str) -> Option<Arc<T>> {
    T::ready()
        .iter()
        .find(|r| r.0 == name)
        .and_then(|r| T::read(r.1).ok())
        .map(Arc::new)
}

/// One of this project, or a ready one, without keeping a list.
pub fn load<T: Kept>(root: &Path, name: &str) -> Result<Arc<T>, String> {
    let path = root
        .join(T::FOLDER)
        .join(format!("{}.json", crate::assets::plain_name(name)?));
    match std::fs::read_to_string(&path) {
        Ok(t) => T::read(&t)
            .map(Arc::new)
            .map_err(|e| format!("{}/{name}.json: {e}", T::FOLDER)),
        Err(_) => ready(name).ok_or_else(|| format!("there is no {} called '{name}'", T::ONE)),
    }
}
