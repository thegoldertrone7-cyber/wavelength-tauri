//! Encrypted device-to-device sync over iroh (QUIC, keys as identities).
pub mod engine;
use anyhow::{anyhow, bail, ensure, Result};
use engine::{now_ms, Engine, Op, Vector};
use iroh::{endpoint::{presets, Connection}, Endpoint, EndpointAddr, RelayMode, SecretKey};
use rusqlite::{params, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ALPN: &[u8] = b"wavelength/sync/1";
const MAX: usize = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Hello { token: Option<String>, vv: Vector }
#[derive(Serialize, Deserialize)]
struct Batch { vv: Vector, ops: Vec<Op> }
#[derive(Serialize, Deserialize)]
struct Ticket { addr: EndpointAddr, token: String }

#[derive(Clone)]
pub struct Node { pub endpoint: Endpoint, pub engine: Arc<Mutex<Engine>> }

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    getrandom::getrandom(&mut b).map_err(|e| anyhow!("{e}"))?;
    Ok(b)
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Result<Vec<u8>> {
    ensure!(s.len() % 2 == 0 && s.is_ascii(), "bad hex");
    (0..s.len()).step_by(2).map(|i| Ok(u8::from_str_radix(&s[i..i + 2], 16)?)).collect()
}

async fn send<T: Serialize>(s: &mut iroh::endpoint::SendStream, v: &T) -> Result<()> {
    let b = serde_json::to_vec(v)?;
    ensure!(b.len() <= MAX, "batch too large");
    s.write_all(&(b.len() as u32).to_be_bytes()).await?;
    s.write_all(&b).await?;
    Ok(())
}
async fn recv<T: DeserializeOwned>(r: &mut iroh::endpoint::RecvStream) -> Result<T> {
    let mut n = [0; 4];
    r.read_exact(&mut n).await?;
    let n = u32::from_be_bytes(n) as usize;
    ensure!(n <= MAX, "message too large");
    let mut b = vec![0; n];
    r.read_exact(&mut b).await?;
    Ok(serde_json::from_slice(&b)?)
}

impl Node {
    /// `relay`: None = iroh's public relays, "off" = direct only, else your relay's URL.
    /// `local` skips all third-party services (tests).
    pub async fn start(db: &str, relay: Option<&str>, local: bool) -> Result<Self> {
        let mut engine = Engine::open(db, String::new())?;
        #[cfg(unix)]
        if db != ":memory:" {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(db, std::fs::Permissions::from_mode(0o600))?;
        }
        engine.db.execute("INSERT OR IGNORE INTO meta VALUES('key',?1)", [hex(&random::<32>()?)])?;
        let k: String = engine.db.query_row("SELECT v FROM meta WHERE k='key'", [], |r| r.get(0))?;
        let key = SecretKey::from_bytes(&unhex(&k)?.try_into().map_err(|_| anyhow!("bad key"))?);
        engine.device = key.public().to_string();
        let mut b = if local { Endpoint::builder(presets::Minimal) } else { Endpoint::builder(presets::N0) };
        b = b.secret_key(key).alpns(vec![ALPN.to_vec()]);
        match relay {
            Some("off") => b = b.relay_mode(RelayMode::Disabled),
            Some(url) => b = b.relay_mode(RelayMode::custom([url.parse::<iroh::RelayUrl>()?])),
            None if local => b = b.relay_mode(RelayMode::Disabled),
            None => {}
        }
        Ok(Self { endpoint: b.bind().await?, engine: Arc::new(Mutex::new(engine)) })
    }

    fn db<T>(&self, f: impl FnOnce(&Engine) -> Result<T>) -> Result<T> {
        let guard = self.engine.lock().map_err(|_| anyhow!("database lock poisoned"))?;
        f(&guard)
    }

    /// A one-time pairing ticket, valid for ten minutes.
    pub fn invite(&self) -> Result<String> {
        let token = hex(&random::<16>()?);
        let v = format!("{token}:{}", now_ms() + 600_000);
        self.db(|e| Ok(e.db.execute("INSERT OR REPLACE INTO meta VALUES('invite',?1)", [v])?))?;
        Ok(hex(&serde_json::to_vec(&Ticket { addr: self.endpoint.addr(), token })?))
    }

    pub async fn join(&self, ticket: &str) -> Result<()> {
        let t: Ticket = serde_json::from_slice(&unhex(ticket.trim())?)?;
        self.dial(t.addr, Some(t.token)).await
    }

    fn paired(&self, id: &str) -> Result<bool> {
        self.db(|e| Ok(e.db.query_row("SELECT 1 FROM peers WHERE id=?1", [id], |_| Ok(())).optional()?.is_some()))
    }

    fn save_peer(&self, id: &str, addr: &EndpointAddr) -> Result<()> {
        let a = serde_json::to_string(addr)?;
        self.db(|e| Ok(e.db.execute("INSERT OR REPLACE INTO peers VALUES(?1,?2,?3,NULL)", params![id, a, now_ms()])?))?;
        Ok(())
    }

    pub fn revoke(&self, id: &str) -> Result<()> {
        self.db(|e| Ok(e.db.execute("DELETE FROM peers WHERE id=?1", [id])?))?;
        Ok(())
    }

    pub fn peers(&self) -> Result<Vec<(String, EndpointAddr, i64, Option<String>)>> {
        self.db(|e| {
            let mut q = e.db.prepare("SELECT id,addr,last_sync,error FROM peers")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?)))?;
            let mut out = vec![];
            for row in rows { let (id, a, t, err) = row?; out.push((id, serde_json::from_str(&a)?, t, err)); }
            Ok(out)
        })
    }

    async fn dial(&self, addr: EndpointAddr, token: Option<String>) -> Result<()> {
        let conn = tokio::time::timeout(Duration::from_secs(30), self.endpoint.connect(addr.clone(), ALPN)).await??;
        let id = conn.remote_id().to_string();
        ensure!(token.is_some() || self.paired(&id)?, "not a paired device");
        tokio::time::timeout(Duration::from_secs(120), async {
            let (mut tx, mut rx) = conn.open_bi().await?;
            let vv = self.db(|e| e.vector())?;
            send(&mut tx, &Hello { token, vv }).await?;
            let theirs: Batch = recv(&mut rx).await?;
            let mine = self.db(|e| {
                let mine = Batch { vv: e.vector()?, ops: e.changes_since(&theirs.vv)? };
                e.apply(&theirs.ops, &theirs.vv)?;
                Ok(mine)
            })?;
            send(&mut tx, &mine).await?;
            let ack: bool = recv(&mut rx).await?;
            ensure!(ack, "peer did not acknowledge");
            self.save_peer(&id, &addr)?;
            conn.close(0u32.into(), b"done");
            anyhow::Ok(())
        }).await?
    }

    async fn serve(&self, conn: Connection) -> Result<()> {
        let id = conn.remote_id().to_string();
        let (mut tx, mut rx) = conn.accept_bi().await?;
        let hello: Hello = recv(&mut rx).await?;
        if !self.paired(&id)? {
            let Some(token) = hello.token else { bail!("unpaired device") };
            self.db(|e| {
                let v: String = e.db.query_row("SELECT v FROM meta WHERE k='invite'", [], |r| r.get(0))?;
                let (t, expiry) = v.split_once(':').ok_or_else(|| anyhow!("no invite"))?;
                ensure!(t == token && now_ms() < expiry.parse::<i64>()?, "invalid or expired ticket");
                e.db.execute("DELETE FROM meta WHERE k='invite'", [])?;
                Ok(())
            })?;
            // Dialling back relies on address lookup from the peer's public key.
            self.save_peer(&id, &EndpointAddr::new(conn.remote_id()))?;
        }
        let mine = self.db(|e| Ok(Batch { vv: e.vector()?, ops: e.changes_since(&hello.vv)? }))?;
        send(&mut tx, &mine).await?;
        let theirs: Batch = recv(&mut rx).await?;
        ensure!(self.paired(&id)?, "revoked");
        self.db(|e| e.apply(&theirs.ops, &theirs.vv))?;
        send(&mut tx, &true).await?;
        conn.closed().await;
        Ok(())
    }

    pub async fn accept_loop(&self) {
        let slots = Arc::new(tokio::sync::Semaphore::new(8));
        while let Some(incoming) = self.endpoint.accept().await {
            let Ok(slot) = slots.clone().try_acquire_owned() else { continue };
            let node = self.clone();
            tokio::spawn(async move {
                let _slot = slot;
                let work = async { node.serve(incoming.await?).await };
                match tokio::time::timeout(Duration::from_secs(150), work).await {
                    Ok(Err(e)) => eprintln!("incoming sync failed: {e}"),
                    Err(_) => eprintln!("incoming sync timed out"),
                    _ => {}
                }
            });
        }
    }

    pub async fn sync_peer(&self, id: &str, addr: EndpointAddr) -> Result<()> {
        let result = self.dial(addr, None).await;
        let err = result.as_ref().err().map(|e| e.to_string());
        self.db(|e| Ok(e.db.execute("UPDATE peers SET error=?1 WHERE id=?2", params![err, id])?))?;
        result
    }

    /// Sync with every paired device: every 30 s, backing off to 15 min on failure.
    pub async fn auto_sync(&self) -> Result<()> {
        let mut wait = std::collections::HashMap::<String, (u64, i64)>::new();
        loop {
            for (id, addr, _, _) in self.peers()? {
                let (delay, due) = wait.get(&id).copied().unwrap_or((30, 0));
                if now_ms() < due { continue; }
                let delay = match self.sync_peer(&id, addr).await { Ok(()) => 30, Err(_) => (delay * 2).min(900) };
                wait.insert(id, (delay, now_ms() + delay as i64 * 1000));
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}
