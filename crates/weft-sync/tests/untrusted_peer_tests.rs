//! What someone on the network, or a web page open in a browser on this computer, must not be
//! able to do to the LAN Sync listener.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::AsyncReadExt as _;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::Error as WsError;
use weft_core::{InMemoryStore, PeerAddress, SyncTransport as _, WeftService};
use weft_sync::{format_ws_url, LanSyncClient, LanSyncServer};

async fn listening(timeout_ms: u64) -> (weft_sync::LanSyncServerHandle, PeerAddress) {
    let mut svc = WeftService::new(InMemoryStore::new()).expect("service");
    svc.set_local_profile("Avery".into()).expect("profile");
    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".into(),
            port: 0,
        },
        Arc::new(Mutex::new(svc)),
    )
    .await
    .expect("bind")
    .with_io_timeout_ms(timeout_ms);
    let addr = server.local_addr().clone();
    (server.spawn(), addr)
}

/// Browsers let any page open a WebSocket to this computer, and say which page it was in
/// `Origin`. Weft itself never sends one.
#[tokio::test]
async fn a_web_page_cannot_talk_to_the_listener() {
    let (_handle, addr) = listening(2_000).await;
    let mut request = format_ws_url(&addr).into_client_request().expect("request");
    request
        .headers_mut()
        .insert("Origin", "https://example.com".parse().expect("header"));
    let refused = tokio_tungstenite::connect_async(request)
        .await
        .expect_err("a request from a web page is refused");
    assert!(
        matches!(&refused, WsError::Http(r) if r.status() == StatusCode::FORBIDDEN),
        "expected 403, got {refused:?}"
    );
    LanSyncClient::new(2_000)
        .list_shared_docs(&addr)
        .await
        .expect("another Weft is still served");
}

/// Connections that say nothing are cheap to open, so only so many are held at once.
#[tokio::test(flavor = "multi_thread")]
async fn silent_connections_are_limited_and_do_not_stop_the_listener() {
    // Long enough that none of them ends by itself during the test.
    let (_handle, addr) = listening(60_000).await;
    let mut silent = tokio::task::JoinSet::new();
    for _ in 0..200 {
        let mut stream = TcpStream::connect((addr.host.as_str(), addr.port))
            .await
            .expect("connect");
        silent.spawn(async move {
            // Ends once Weft closes the connection.
            let _ = stream.read(&mut [0u8; 1]).await;
        });
    }
    let turned_away = async {
        for _ in 0..200 - 32 {
            silent.join_next().await.expect("one").expect("no panic");
        }
    };
    tokio::time::timeout(Duration::from_secs(10), turned_away)
        .await
        .expect("all but 32 are turned away");
    assert_eq!(silent.len(), 32);

    // The rest hang up, and there is room for others again.
    silent.shutdown().await;
    let catalog = async {
        while LanSyncClient::new(2_000)
            .list_shared_docs(&addr)
            .await
            .is_err()
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), catalog)
        .await
        .expect("served again");
}
