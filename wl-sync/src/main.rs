//! Trial tool. It works on its own database and a copy of your library.
use anyhow::{Context, Result};
use wl_sync::Node;

#[tokio::main]
async fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: wl-sync <db> import <state.json> | export <out.json> | invite | join <ticket> | run | devices | revoke <id>";
    let (db, cmd) = (a.first().context(usage)?, a.get(1).context(usage)?);
    let relay = std::env::var("WL_RELAY").ok();
    let node = Node::start(db, relay.as_deref(), false).await?;
    let arg = || a.get(2).context(usage);
    match cmd.as_str() {
        "import" => {
            let v = serde_json::from_slice(&std::fs::read(arg()?)?)?;
            node.engine.lock().unwrap().import(&v, false)?;
        }
        "export" => {
            let v = node.engine.lock().unwrap().export()?;
            std::fs::write(arg()?, serde_json::to_vec_pretty(&v)?)?;
        }
        "invite" | "run" => {
            node.endpoint.online().await;
            if cmd == "invite" { println!("{}", node.invite()?); }
            let server = node.clone();
            tokio::spawn(async move { server.accept_loop().await });
            node.auto_sync().await?;
        }
        "join" => { node.join(arg()?).await?; println!("Paired and synced."); }
        "devices" => for (id, _, last, err) in node.peers()? { println!("{id} last_sync_ms={last} error={err:?}"); },
        "revoke" => node.revoke(arg()?)?,
        _ => println!("{usage}"),
    }
    node.endpoint.close().await;
    Ok(())
}
