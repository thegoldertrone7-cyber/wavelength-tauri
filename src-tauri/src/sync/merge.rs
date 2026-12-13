//! Additive library merge shared by the sync host and guest.
//! There are no deletion tombstones yet, so a merge can bring back an item
//! that was removed on only one side.
use crate::store::merge_listening;
use serde_json::{json, Value};
use std::collections::HashSet;

const LISTS: [&str; 2] = ["liked", "history"];

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn track_key(t: &Value) -> String {
    for (field, prefix) in [("localId", "local"), ("spId", "sp"), ("ytId", "yt")] {
        if let Some(v) = text(t, field) {
            return format!("{prefix}:{v}");
        }
    }
    let low = |k| text(t, k).unwrap_or("").to_lowercase();
    format!("x:{}|{}", low("title"), low("artist"))
}

fn playlist_key(p: &Value) -> Option<&str> {
    text(p, "id").or_else(|| text(p, "spId"))
}

fn array(v: &Value, key: &str) -> Vec<Value> {
    v.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Append the items of `from` that `into` lacks, and return them.
fn union(into: &mut Vec<Value>, from: &[Value]) -> Vec<Value> {
    let mut seen: HashSet<String> = into.iter().map(track_key).collect();
    let added: Vec<Value> = from.iter().filter(|t| seen.insert(track_key(t))).cloned().collect();
    into.extend(added.iter().cloned());
    added
}

struct Added {
    playlists: Vec<Value>,
    songs: Vec<Value>,
    liked: Vec<Value>,
    history: usize,
}

fn run(local: &Value, remote: &Value) -> (Value, Added) {
    let mut out = if local.is_object() { local.clone() } else { json!({}) };
    let mut added = Added { playlists: vec![], songs: vec![], liked: vec![], history: 0 };

    for key in LISTS {
        let mut list = array(&out, key);
        let new = union(&mut list, &array(remote, key));
        if key == "history" {
            list.truncate(400);
            added.history = new.len();
        } else {
            added.liked = new;
        }
        out[key] = Value::Array(list);
    }

    // Playlists match by id. The local name and order win; songs that only the
    // other copy has are appended.
    let mut playlists = array(&out, "playlists");
    for theirs in array(remote, "playlists") {
        let Some(id) = playlist_key(&theirs) else { continue };
        match playlists.iter_mut().find(|p| playlist_key(p) == Some(id)) {
            Some(mine) => {
                let mut tracks = array(mine, "tracks");
                let new = union(&mut tracks, &array(&theirs, "tracks"));
                if !new.is_empty() {
                    added.songs.extend(new);
                    mine["tracks"] = Value::Array(tracks);
                }
            }
            None => {
                added.playlists.push(theirs.clone());
                playlists.push(theirs);
            }
        }
    }
    out["playlists"] = Value::Array(playlists);

    out["listening"] = merge_listening(
        local.get("listening").unwrap_or(&Value::Null),
        remote.get("listening").unwrap_or(&Value::Null),
    );
    (out, added)
}

pub fn merge_library_state(local: &Value, remote: &Value) -> Value {
    run(local, remote).0
}

/// What a merge would add, in the shape the web UI's merge dialog reads.
pub fn preview(local: &Value, remote: &Value) -> Value {
    let a = run(local, remote).1;
    json!({
        "ok": true,
        "add": { "playlists": a.playlists, "songs": a.songs, "liked": a.liked, "history": a.history },
        "removed": { "playlists": [], "songs": [], "liked": [] }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib(tracks: &[&str]) -> Value {
        let t: Vec<Value> = tracks.iter().map(|i| json!({ "ytId": i })).collect();
        json!({ "playlists": [{ "id": "p", "name": "Mix", "tracks": t }] })
    }

    #[test]
    fn songs_added_on_both_sides_survive() {
        let m = merge_library_state(&lib(&["a", "b"]), &lib(&["a", "c"]));
        assert_eq!(m["playlists"][0]["tracks"], lib(&["a", "b", "c"])["playlists"][0]["tracks"]);
    }

    #[test]
    fn merging_twice_changes_nothing() {
        let once = merge_library_state(&lib(&["a"]), &lib(&["b"]));
        assert_eq!(merge_library_state(&once, &lib(&["b"])), once);
    }

    #[test]
    fn preview_lists_new_items() {
        let p = preview(&lib(&["a"]), &lib(&["a", "b"]));
        assert_eq!(p["add"]["songs"].as_array().unwrap().len(), 1);
        assert!(p["add"]["playlists"].as_array().unwrap().is_empty());
    }
}
