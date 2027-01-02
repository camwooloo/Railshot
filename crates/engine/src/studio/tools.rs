//! What AI tools can do with music and sound effects.
//!
//! They work on the piece that is open in the studio when it is the same one, so that a person sees and hears every
//! change, and can take it back.

use super::panel::Studio;
use super::piece::{self, Piece};
use super::{READY, desk, guide, load, measure, mix, tidy};
use crate::doc::Doc;
use crate::remote::{Reply, Request};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

/// So many notes are shown at once. More would only fill the memory of who asked.
const MANY: usize = 500;

pub fn knows(command: &str) -> bool {
    matches!(
        command,
        "sound_guide"
            | "list_sounds"
            | "read_sound"
            | "write_sound"
            | "change_sound"
            | "check_sound"
            | "export_sound"
            | "open_studio"
    )
}

pub fn request(doc: &mut Doc, studio: &mut Studio, r: Request) {
    match answer(doc, studio, &r.command, &r.args) {
        Ok(Answer::Now(v)) => drop(r.reply.send(Ok(v))),
        Ok(Answer::Check {
            piece,
            folder,
            done,
            write,
        }) => check(piece, folder, done, write, r.reply),
        Err(e) => drop(r.reply.send(Err(e))),
    }
}

enum Answer {
    Now(Value),
    /// Work out the sound without holding up the engine, and tell what it is like.
    Check {
        piece: Arc<Piece>,
        folder: PathBuf,
        done: Value,
        write: Option<PathBuf>,
    },
}

fn answer(
    doc: &mut Doc,
    studio: &mut Studio,
    command: &str,
    args: &Value,
) -> Result<Answer, String> {
    let folder = doc.sounds();
    if command == "sound_guide" {
        return Ok(Answer::Now(json!({ "guide": guide::guide() })));
    }
    if command == "list_sounds" {
        let about = |n: &str| match load(&folder, n) {
            Ok(p) => {
                json!({ "name": n, "about": p.about, "seconds": (p.seconds() * 100.0).round() / 100.0, "endless": p.endless, "tracks": p.tracks.len() })
            }
            Err(e) => json!({ "name": n, "problem": e }),
        };
        let own = super::own(&folder);
        return Ok(Answer::Now(tidy(json!({
            "in_this_project": own.iter().map(|n| about(n)).collect::<Vec<_>>(),
            "ready_to_use": READY.iter().filter(|r| !own.iter().any(|o| o == r.name)).map(|r| about(r.name)).collect::<Vec<_>>(),
            "sound_files": crate::audio::files(&folder).into_iter().map(|f| f.0).collect::<Vec<_>>(),
            "simple_built_in_sounds": crate::sound::SOUNDS.iter().map(|s| format!("{}: {}", s.name, s.about)).collect::<Vec<_>>(),
            "music_of_the_open_scene": doc.scene.sound.music,
        }))));
    }
    let name = match args["name"].as_str() {
        Some(n) => crate::assets::plain_name(n)?.to_string(),
        None if command == "open_studio" => String::new(),
        None => return Err("'name' is needed".into()),
    };
    // A person may be in the middle of changing it.
    let here = doc.desk.is_open() && doc.desk.name == name;
    let now = |doc: &Doc| {
        if here {
            Ok((*doc.desk.piece).clone())
        } else {
            load(&folder, &name)
        }
    };
    match command {
        "read_sound" => {
            let p = now(doc)?;
            let mut v = tidy(json!(p));
            let only = args["track"].as_str();
            let list = v["tracks"].as_array_mut().ok_or("internal error")?;
            if let Some(t) = only {
                list.retain(|x| x["name"] == t);
                if list.is_empty() {
                    return Err(format!("there is no track '{t}'"));
                }
            }
            let count = |t: &Value| {
                t["patterns"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p.1["notes"].as_array())
                    .map(Vec::len)
                    .sum::<usize>()
            };
            if only.is_none() && list.iter().map(count).sum::<usize>() > MANY {
                for p in list
                    .iter_mut()
                    .filter_map(|t| t["patterns"].as_object_mut())
                    .flatten()
                {
                    p.1["notes"] = json!(format!(
                        "{} notes. Name a track to see them",
                        p.1["notes"].as_array().map_or(0, Vec::len)
                    ));
                }
            }
            v["seconds"] = tidy(json!(p.seconds()));
            Ok(Answer::Now(v))
        }
        "write_sound" | "change_sound" => {
            let (new, back) = if command == "write_sound" {
                (
                    piece::read(&args["piece"]).map_err(|e| format!("{e}. Nothing was saved"))?,
                    false,
                )
            } else if args["undo"] == true {
                (Piece::default(), true)
            } else {
                (
                    piece::change(&now(doc)?, &args["changes"])
                        .map_err(|e| format!("{e}. Nothing was changed"))?,
                    false,
                )
            };
            // Notice a missing sound file now, and not when a game needs it.
            mix::samples(&new, &folder)?;
            if back && !(here && doc.desk.undo()) {
                return Err(format!("there is no change of '{name}' to take back"));
            }
            let saved = if back {
                doc.desk.save()?
            } else if here || !doc.desk.unsaved() {
                if !here && doc.desk.open(&name).is_err() {
                    doc.desk.begin(&name, new.clone());
                }
                doc.desk.replace(new.clone());
                doc.desk.save()?
            } else {
                // Something else is open and not saved. Leave that alone.
                super::save(&folder, &name, &new)?;
                format!("sounds/{name}.json")
            };
            let piece = if back {
                doc.desk.piece.clone()
            } else {
                Arc::new(new)
            };
            let done = json!({ "saved": saved });
            Ok(if args["check"] == false {
                Answer::Now(done)
            } else {
                Answer::Check {
                    piece,
                    folder,
                    done,
                    write: None,
                }
            })
        }
        "check_sound" => {
            let mut p = now(doc)?;
            if let Some(tracks) = args["only_tracks"].as_array() {
                for t in tracks {
                    if !p.tracks.iter().any(|x| t == &x.name) {
                        return Err(format!("there is no track {t}"));
                    }
                }
                p.tracks
                    .iter_mut()
                    .for_each(|t| t.solo = tracks.iter().any(|x| x == &t.name));
            }
            Ok(Answer::Check {
                piece: Arc::new(p),
                folder,
                done: json!({}),
                write: None,
            })
        }
        "export_sound" => {
            let write = doc.root.join("reports").join(format!("{name}.wav"));
            Ok(Answer::Check {
                piece: Arc::new(now(doc)?),
                folder,
                done: json!({ "written": format!("reports/{name}.wav") }),
                write: Some(write),
            })
        }
        _ => {
            if !name.is_empty() && !here {
                if doc.desk.unsaved() {
                    return Err(format!(
                        "'{}' is open there with changes that are not saved",
                        doc.desk.name
                    ));
                }
                doc.desk.open(&name)?;
            }
            let track = args["track"]
                .as_str()
                .map(|t| {
                    doc.desk
                        .piece
                        .tracks
                        .iter()
                        .position(|x| x.name == t)
                        .ok_or(format!("there is no track '{t}'"))
                })
                .transpose()?;
            studio.follow(doc);
            studio.point(&doc.desk.piece, track, args["show"].as_str());
            let open = args["close"] != true;
            studio.wanted = Some(open);
            if !open {
                studio.silence();
            }
            Ok(Answer::Now(
                json!({ "studio": if open { "open" } else { "closed" }, "piece": doc.desk.name }),
            ))
        }
    }
}

fn check(
    piece: Arc<Piece>,
    folder: PathBuf,
    mut done: Value,
    write: Option<PathBuf>,
    reply: Reply,
) {
    std::thread::spawn(move || {
        let work = || -> Result<Value, String> {
            let samples = mix::samples(&piece, &folder)?;
            let sound = mix::render(&piece, 0, &samples, (super::cores() / 2).clamp(1, 6));
            if let Some(file) = write {
                std::fs::create_dir_all(file.parent().ok_or("no folder")?)
                    .map_err(|e| e.to_string())?;
                std::fs::write(&file, measure::wav(&sound.data)).map_err(|e| e.to_string())?;
            }
            if let (Some(d), Value::Object(r)) =
                (done.as_object_mut(), tidy(measure::report(&piece, &sound)))
            {
                d.extend(r);
            }
            use base64::Engine;
            done["png"] =
                json!(base64::prelude::BASE64_STANDARD.encode(desk::png(&piece, &sound)?));
            Ok(done)
        };
        let _ = reply.send(work());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn ask(
        doc: &mut Doc,
        studio: &mut Studio,
        command: &str,
        args: Value,
    ) -> Result<Value, String> {
        assert!(knows(command));
        let (reply, answer) = mpsc::channel();
        request(
            doc,
            studio,
            Request {
                command: command.into(),
                args,
                reply,
            },
        );
        answer
            .recv_timeout(std::time::Duration::from_secs(60))
            .unwrap()
    }

    #[test]
    fn an_ai_tool_makes_checks_and_changes_a_sound() {
        let root =
            std::env::temp_dir().join(format!("railshot-sound-tools-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (mut doc, mut studio) = (Doc::open(&root, None).unwrap(), Studio::new());
        let mut ask = |command: &str, args: Value| ask(&mut doc, &mut studio, command, args);
        assert!(
            ask("sound_guide", json!({})).unwrap()["guide"]
                .as_str()
                .unwrap()
                .contains("felt-piano")
        );
        let piece = json!({ "tempo": 60, "loudness": -18, "tracks": [
            { "name": "Bell", "instrument": "celesta", "patterns": { "a": { "line": "C5:0.1 G5:0.4" } } }] });
        let v = ask("write_sound", json!({ "name": "ding", "piece": piece })).unwrap();
        assert_eq!(v["saved"], "sounds/ding.json");
        assert!(
            (v["loudness_lufs"].as_f64().unwrap() + 18.0).abs() < 1.5
                && v["png"].as_str().unwrap().len() > 1000,
            "{v}"
        );
        let v = ask("change_sound", json!({ "name": "ding", "changes": { "loudness": -24, "tracks": [{ "name": "Bell", "pan": 0.5 }] }, "check": false })).unwrap();
        assert_eq!(v, json!({ "saved": "sounds/ding.json" }));
        let v = ask("read_sound", json!({ "name": "ding" })).unwrap();
        assert_eq!(
            (v["loudness"].as_f64(), v["tracks"][0]["pan"].as_f64()),
            (Some(-24.0), Some(0.5))
        );
        ask("change_sound", json!({ "name": "ding", "undo": true })).unwrap();
        assert_eq!(
            ask("read_sound", json!({ "name": "ding" })).unwrap()["loudness"],
            -18.0
        );
        // Mistakes are explained, and change nothing.
        let e = ask("change_sound", json!({ "name": "ding", "changes": { "tracks": [{ "name": "Bell", "instrument": "banjo" }] } })).unwrap_err();
        assert!(
            e.contains("no instrument 'banjo'") && e.contains("Nothing was changed"),
            "{e}"
        );
        assert!(ask("write_sound", json!({ "name": "../x", "piece": {} })).is_err());
        let v = ask("list_sounds", json!({})).unwrap();
        assert_eq!(v["in_this_project"][0]["name"], "ding");
        assert!(v["ready_to_use"].as_array().unwrap().len() >= 15);
        // The notes of a large piece only come when a track is named.
        let v = ask("read_sound", json!({ "name": "ember-ruins" })).unwrap();
        assert!(v["tracks"][0]["patterns"]["low"]["notes"].is_string());
        let v = ask(
            "read_sound",
            json!({ "name": "ember-ruins", "track": "Piano" }),
        )
        .unwrap();
        assert_eq!(v["tracks"][0]["patterns"]["low"]["notes"][0][1], "D3");
        assert_eq!(
            ask("open_studio", json!({ "name": "ember-ruins" })).unwrap()["studio"],
            "open"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
