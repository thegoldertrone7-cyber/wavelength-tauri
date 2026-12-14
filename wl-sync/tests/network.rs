use serde_json::json;
use wl_sync::Node;

#[tokio::test]
async fn pair_sync_and_revoke_over_loopback() {
    let a = Node::start(":memory:", None, true).await.unwrap();
    let b = Node::start(":memory:", None, true).await.unwrap();
    let server = a.clone();
    tokio::spawn(async move { server.accept_loop().await });
    a.engine.lock().unwrap().import(&json!({"liked":[{"ytId":"a"}]}), false).unwrap();
    b.engine.lock().unwrap().import(&json!({"liked":[{"ytId":"b"}]}), false).unwrap();

    let ticket = a.invite().unwrap();
    b.join(&ticket).await.unwrap();
    for n in [&a, &b] {
        assert_eq!(n.engine.lock().unwrap().export().unwrap()["liked"].as_array().unwrap().len(), 2);
    }
    // The ticket is single use, and a revoked device is refused.
    let c = Node::start(":memory:", None, true).await.unwrap();
    assert!(c.join(&ticket).await.is_err());
    let (id, addr, ..) = b.peers().unwrap().remove(0);
    a.revoke(&b.endpoint.id().to_string()).unwrap();
    assert!(b.sync_peer(&id, addr).await.is_err());
}
