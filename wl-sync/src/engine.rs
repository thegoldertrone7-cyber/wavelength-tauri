//! Operation log: one last-writer-wins register per item, with tombstones.
use anyhow::{bail, ensure, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Vector = HashMap<String, i64>;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Op { pub key: String, pub value: Option<Value>, pub pos: f64, pub hlc: i64, pub origin: String, pub seq: i64 }

pub struct Engine { pub db: Connection, pub device: String }

pub fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }

fn track_key(t: &Value) -> String {
    let s = |k: &str| t[k].as_str().unwrap_or("");
    for f in ["localId", "spId", "ytId"] { if !s(f).is_empty() { return format!("{f}:{}", s(f)); } }
    format!("x:{}|{}", s("title").to_lowercase(), s("artist").to_lowercase())
}

/// List prefix -> ordered (key, value). Playlist details live in the "pl/" list.
fn flatten(state: &Value) -> BTreeMap<String, Vec<(String, Value)>> {
    let mut out = BTreeMap::new();
    let mut list = |prefix: String, items: &Value| {
        let mut seen = std::collections::HashSet::new();
        let v: Vec<_> = items.as_array().into_iter().flatten()
            .map(|t| (format!("{prefix}{}", track_key(t)), t.clone()))
            .filter(|(k, _)| seen.insert(k.clone())).collect();
        out.insert(prefix, v);
    };
    list("liked/".into(), &state["liked"]);
    list("hist/".into(), &state["history"]);
    let mut playlists = vec![];
    for p in state["playlists"].as_array().into_iter().flatten() {
        let Some(id) = p["id"].as_str().or(p["spId"].as_str()) else { continue };
        let id = id.replace('/', "_");
        list(format!("pl/{id}/t/"), &p["tracks"]);
        let mut meta = p.clone();
        if let Some(m) = meta.as_object_mut() { m.remove("tracks"); }
        playlists.push((format!("pl/{id}"), meta));
    }
    out.insert("pl/".into(), playlists);
    out
}

impl Engine {
    pub fn open(path: &str, device: String) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS reg(key TEXT PRIMARY KEY, value TEXT, pos REAL, hlc INTEGER, origin TEXT, seq INTEGER);
            CREATE TABLE IF NOT EXISTS vv(origin TEXT PRIMARY KEY, seq INTEGER);
            CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT);
            CREATE TABLE IF NOT EXISTS peers(id TEXT PRIMARY KEY, addr TEXT, last_sync INTEGER, error TEXT);")?;
        Ok(Self { db, device })
    }

    pub fn vector(&self) -> Result<Vector> {
        let mut q = self.db.prepare("SELECT origin, seq FROM vv")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn get(&self, key: &str) -> Result<Option<Op>> {
        Ok(self.all()?.into_iter().find(|o| o.key == key))
    }

    fn all(&self) -> Result<Vec<Op>> {
        let mut q = self.db.prepare("SELECT key,value,pos,hlc,origin,seq FROM reg")?;
        let rows = q.query_map([], |r| Ok(Op {
            key: r.get(0)?,
            value: r.get::<_, Option<String>>(1)?.and_then(|s| serde_json::from_str(&s).ok()),
            pos: r.get(2)?, hlc: r.get(3)?, origin: r.get(4)?, seq: r.get(5)?,
        }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn put(&self, o: &Op) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO reg VALUES(?1,?2,?3,?4,?5,?6)",
            params![o.key, o.value.as_ref().map(|v| v.to_string()), o.pos, o.hlc, o.origin, o.seq])?;
        Ok(())
    }

    fn advance(&self, origin: &str, seq: i64) -> Result<()> {
        self.db.execute("INSERT INTO vv VALUES(?1,?2) ON CONFLICT(origin) DO UPDATE SET seq=max(seq,?2)", params![origin, seq])?;
        Ok(())
    }

    fn write(&self, key: &str, value: Option<Value>, pos: f64) -> Result<()> {
        let last: i64 = self.db.query_row("SELECT coalesce(max(hlc),0) FROM reg", [], |r| r.get(0))?;
        let seq = self.vector()?.get(&self.device).copied().unwrap_or(0) + 1;
        self.put(&Op { key: key.into(), value, pos, hlc: (now_ms() << 16).max(last + 1), origin: self.device.clone(), seq })?;
        self.advance(&self.device, seq)
    }

    /// Record what the app changed since it last saw the library. Diffing
    /// against that snapshot means a stale save cannot delete peers' additions.
    pub fn import(&self, next: &Value, allow_mass_delete: bool) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        let seen: Option<String> = self.db.query_row("SELECT v FROM meta WHERE k='seen'", [], |r| r.get(0)).optional()?;
        let prev = flatten(&seen.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})));
        let new = flatten(next);
        let keys = |m: &BTreeMap<String, Vec<(String, Value)>>| -> HashMap<String, Value> { m.values().flatten().cloned().collect() };
        let (old_k, new_k) = (keys(&prev), keys(&new));
        let gone: Vec<&String> = old_k.keys().filter(|k| !new_k.contains_key(*k)).collect();
        if !allow_mass_delete && gone.len() > 20 && gone.len() * 2 > old_k.len() {
            bail!("refusing to delete {} of {} items", gone.len(), old_k.len());
        }
        for k in gone { self.write(k, None, 0.0)?; }
        for (prefix, items) in &new {
            let before: Vec<&String> = prev.get(prefix).into_iter().flatten().map(|x| &x.0).filter(|k| new_k.contains_key(*k)).collect();
            let after: Vec<&String> = items.iter().map(|x| &x.0).filter(|k| old_k.contains_key(*k)).collect();
            let moved = before != after;
            let mut last: Option<f64> = None;
            for (i, (key, value)) in items.iter().enumerate() {
                let cur = self.get(key)?;
                let live = cur.as_ref().filter(|o| o.value.is_some()).map(|o| o.pos);
                let pos = match live {
                    _ if moved => i as f64,
                    Some(p) => p,
                    None => {
                        let mut following = None;
                        for (k, _) in &items[i + 1..] {
                            if let Some(o) = self.get(k)?.filter(|o| o.value.is_some()) { following = Some(o.pos); break; }
                        }
                        match (last, following) {
                            (Some(a), Some(b)) => (a + b) / 2.0,
                            (Some(a), None) => a + 1.0,
                            (None, Some(b)) => b - 1.0,
                            (None, None) => 0.0,
                        }
                    }
                };
                last = Some(pos);
                if old_k.get(key) != Some(value) || (moved && live != Some(pos)) {
                    self.write(key, Some(value.clone()), pos)?;
                }
            }
        }
        self.remember(next)?;
        tx.commit()?;
        Ok(())
    }

    fn remember(&self, state: &Value) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO meta VALUES('seen',?1)", [state.to_string()])?;
        Ok(())
    }

    /// Build the library from the registers.
    pub fn export(&self) -> Result<Value> {
        let mut ops = self.all()?;
        ops.sort_by(|a, b| a.pos.total_cmp(&b.pos).then(b.hlc.cmp(&a.hlc)).then(a.key.cmp(&b.key)));
        let under = |prefix: &str| -> Vec<Value> { ops.iter().filter(|o| o.key.starts_with(prefix)).filter_map(|o| o.value.clone()).collect() };
        let mut playlists = vec![];
        for o in ops.iter().filter(|o| o.key.starts_with("pl/") && !o.key.contains("/t/")) {
            let Some(mut p) = o.value.clone() else { continue };
            p["tracks"] = Value::Array(under(&format!("{}/t/", o.key)));
            playlists.push(p);
        }
        let mut history = under("hist/");
        history.truncate(400);
        let state = json!({ "liked": under("liked/"), "history": history, "playlists": playlists });
        self.remember(&state)?;
        Ok(state)
    }

    pub fn changes_since(&self, theirs: &Vector) -> Result<Vec<Op>> {
        Ok(self.all()?.into_iter().filter(|o| o.seq > theirs.get(&o.origin).copied().unwrap_or(0)).collect())
    }

    /// Apply a peer's batch atomically; its vector acts as the checkpoint.
    pub fn apply(&self, ops: &[Op], sender: &Vector) -> Result<()> {
        let limit = (now_ms() + 86_400_000) << 16;
        let tx = self.db.unchecked_transaction()?;
        for o in ops {
            let known = ["liked/", "hist/", "pl/"].iter().any(|p| o.key.starts_with(p));
            ensure!(known && o.key.len() < 1024 && o.pos.is_finite() && o.hlc < limit, "invalid operation");
            let newer = self.get(&o.key)?.map_or(true, |m| (o.hlc, &o.origin) > (m.hlc, &m.origin));
            if newer { self.put(o)?; }
        }
        for (origin, seq) in sender { self.advance(origin, *seq)?; }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dev(n: &str) -> Engine { Engine::open(":memory:", n.into()).unwrap() }
    fn lib(ids: &[&str]) -> Value {
        json!({"playlists":[{"id":"p","name":"Mix","tracks": ids.iter().map(|i| json!({"ytId":i})).collect::<Vec<_>>()}]})
    }
    fn sync(a: &Engine, b: &Engine) {
        let (av, bv) = (a.vector().unwrap(), b.vector().unwrap());
        a.apply(&b.changes_since(&av).unwrap(), &bv).unwrap();
        b.apply(&a.changes_since(&bv).unwrap(), &av).unwrap();
    }
    fn ids(e: &Engine) -> Vec<String> {
        e.export().unwrap()["playlists"][0]["tracks"].as_array().unwrap().iter().map(|t| t["ytId"].as_str().unwrap().into()).collect()
    }

    #[test]
    fn offline_edits_merge_and_removals_stick() {
        let (a, b) = (dev("a"), dev("b"));
        a.import(&lib(&["1", "2"]), false).unwrap();
        sync(&a, &b);
        b.export().unwrap();
        a.import(&lib(&["2"]), false).unwrap();
        b.import(&lib(&["1", "2", "3"]), false).unwrap();
        sync(&a, &b);
        sync(&a, &b);
        assert_eq!(ids(&a), ["2", "3"]);
        assert_eq!(ids(&b), ["2", "3"]);
        assert!(a.changes_since(&b.vector().unwrap()).unwrap().is_empty());
    }

    #[test]
    fn stale_save_keeps_peer_additions_and_third_device_catches_up() {
        let (a, b, c) = (dev("a"), dev("b"), dev("c"));
        a.import(&lib(&["1"]), false).unwrap();
        b.import(&lib(&["2"]), false).unwrap();
        sync(&a, &b);
        a.import(&lib(&["1"]), false).unwrap(); // app has not reloaded yet
        sync(&b, &c);
        assert_eq!(ids(&a).len(), 2);
        assert_eq!(ids(&c).len(), 2);
    }
}
