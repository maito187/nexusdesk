//! Unit and loopback integration tests for host authorization, file integrity, and capture.

use anyhow::Result;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Mutex as AsyncMutex,
    time::timeout,
};

use nexus_core::{Channel, Message, Permissions};

use crate::{
    files::save_file,
    host::{handle_request, serve_client},
    input::InputGuard,
    network::{
        code_lookup_tag, parse_lan_id, resolve_by_code_on_port, resolve_lan_id_on_port,
        serve_lan_discovery_on,
    },
    screen::bgra_to_rgb,
    state::{new_pairing_code, AppState, InnerState, SharedApp},
    updater::{is_newer_version, parse_semver, parse_sha256_digest},
};

struct TempInbox(PathBuf);

impl Drop for TempInbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> (SharedApp, TempInbox) {
    let inbox = std::env::temp_dir().join(format!("nexusdesk-test-{}", new_pairing_code()));
    std::fs::create_dir_all(&inbox).unwrap();

    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE audit(peer TEXT, event TEXT);")
        .unwrap();

    let app = Arc::new(AppState {
        inner: Mutex::new(InnerState {
            id: "123456789".into(),
            code: new_pairing_code(),
            listening: true,
            pending: None,
            decision: None,
            active: None,
            db,
        }),
        listener: AsyncMutex::new(None),
        viewer: AsyncMutex::new(None),
        inbox: inbox.clone(),
    });

    (app, TempInbox(inbox))
}

#[test]
fn backend_denies_all_ungranted_actions() {
    let (app, _dir) = fixture();
    let mut guard = InputGuard::default();

    for message in [
        Message::Frame,
        Message::Key { vk: 65, down: true },
        Message::Pointer {
            x: 0.5,
            y: 0.5,
            button: None,
            down: false,
            wheel: 0,
        },
        Message::ClipboardGet,
        Message::ClipboardSet("test".into()),
        Message::ListFiles,
        Message::GetFile("a.txt".into()),
        Message::PutFile {
            name: "a.txt".into(),
            bytes: vec![],
            sha256: String::new(),
        },
    ] {
        assert!(handle_request(message, &Permissions::default(), &app, &mut guard).is_err());
    }
}

#[test]
fn files_enforce_integrity_and_no_overwrite() {
    let (app, _dir) = fixture();
    let bytes = b"authorized test";
    let hash = hex::encode(Sha256::digest(bytes));

    assert!(save_file(&app.inbox, "a.txt", bytes, "bad").is_err());
    assert!(!app.inbox.join("a.txt").exists());

    save_file(&app.inbox, "a.txt", bytes, &hash).unwrap();
    assert!(save_file(&app.inbox, "a.txt", bytes, &hash).is_err());
    assert_eq!(std::fs::read(app.inbox.join("a.txt")).unwrap(), bytes);
}

#[tokio::test]
async fn encrypted_host_consent_files_and_disconnect() -> Result<()> {
    let (app, _dir) = fixture();
    let code = app.lock_inner()?.code.clone();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;

    let host = app.clone();
    let task = tokio::spawn(async move {
        let (socket, peer) = listener.accept().await?;
        serve_client(socket, peer.to_string(), host).await
    });

    let mut channel = Channel::handshake(
        TcpStream::connect(addr).await?,
        &nexus_core::pairing_key(&code)?,
        true,
    )
    .await?;
    channel
        .send(&Message::Hello {
            name: "Integration test".into(),
        })
        .await?;

    timeout(Duration::from_secs(5), async {
        while app.lock_inner().unwrap().pending.is_none() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await?;

    assert!(app.lock_inner()?.active.is_none());
    assert_ne!(app.lock_inner()?.code, code);

    app.lock_inner()?
        .decision
        .take()
        .unwrap()
        .send(Some(Permissions {
            files: true,
            ..Permissions::default()
        }))
        .unwrap();

    assert!(matches!(channel.recv().await?, Message::Accepted(_)));

    channel.send(&Message::Frame).await?;
    assert!(matches!(channel.recv().await?, Message::Error(_)));

    let bytes = b"loopback encrypted transfer".to_vec();
    let hash = hex::encode(Sha256::digest(&bytes));
    channel
        .send(&Message::PutFile {
            name: "roundtrip.txt".into(),
            bytes: bytes.clone(),
            sha256: hash.clone(),
        })
        .await?;
    assert!(matches!(channel.recv().await?, Message::Ok));

    channel
        .send(&Message::GetFile("roundtrip.txt".into()))
        .await?;
    match channel.recv().await? {
        Message::File {
            bytes: received,
            sha256: received_hash,
            ..
        } => {
            assert_eq!(received, bytes);
            assert_eq!(received_hash, hash);
        }
        _ => panic!("missing file"),
    }

    channel.send(&Message::Bye).await?;
    task.await??;
    assert!(app.lock_inner()?.active.is_none());
    Ok(())
}

#[tokio::test]
async fn abort_cleans_pending_consent() -> Result<()> {
    let (app, _dir) = fixture();
    let code = app.lock_inner()?.code.clone();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;

    let host = app.clone();
    let task = tokio::spawn(async move {
        let (socket, peer) = listener.accept().await?;
        serve_client(socket, peer.to_string(), host).await
    });

    let mut channel = Channel::handshake(
        TcpStream::connect(addr).await?,
        &nexus_core::pairing_key(&code)?,
        true,
    )
    .await?;
    channel
        .send(&Message::Hello {
            name: "abort test".into(),
        })
        .await?;

    timeout(Duration::from_secs(5), async {
        while app.lock_inner().unwrap().pending.is_none() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await?;

    task.abort();
    let _ = task.await;

    assert!(app.lock_inner()?.pending.is_none());
    assert!(app.lock_inner()?.decision.is_none());
    assert!(timeout(Duration::from_secs(1), channel.recv())
        .await?
        .is_err());
    Ok(())
}

#[test]
#[ignore = "Requires an interactive Windows desktop; captures one real frame into memory"]
fn native_capture_decodes_as_jpeg() -> Result<()> {
    let (app, _dir) = fixture();
    let start = Instant::now();
    let message = handle_request(
        Message::Frame,
        &Permissions {
            screen: true,
            ..Permissions::default()
        },
        &app,
        &mut InputGuard::default(),
    )?;

    match message {
        Message::Image {
            jpeg,
            width,
            height,
        } => {
            let decoded = image::load_from_memory(&jpeg)?;
            assert_eq!((decoded.width(), decoded.height()), (width, height));
            assert!(width <= 1920 && height <= 1080 && width > 0 && height > 0);
            println!(
                "Native capture: {width}x{height}, {} JPEG bytes, {} ms capture+encode",
                jpeg.len(),
                start.elapsed().as_millis()
            );
        }
        _ => panic!("missing image"),
    }
    Ok(())
}

#[test]
fn parses_nine_digit_lan_ids() {
    assert_eq!(parse_lan_id("123 456 789").as_deref(), Some("123456789"));
    assert_eq!(parse_lan_id("123-456-789").as_deref(), Some("123456789"));
    assert_eq!(parse_lan_id("123456789").as_deref(), Some("123456789"));
    assert!(parse_lan_id("192.168.1.10").is_none());
    assert!(parse_lan_id("12345").is_none());
}

#[tokio::test]
async fn lan_discovery_resolves_matching_id_over_udp() -> Result<()> {
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await?;
    let port = socket.local_addr()?.port();
    let code = "0123456789abcdef0123456789abcdef".to_string();
    let server = tokio::spawn(serve_lan_discovery_on(
        socket,
        "987654321".into(),
        move || Some(code.clone()),
    ));

    let resolved = resolve_lan_id_on_port("987654321", port).await?;
    assert_eq!(
        resolved,
        std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
    );

    let resolved_by_code =
        resolve_by_code_on_port("0123-4567-89ab-cdef-0123-4567-89ab-cdef", port).await?;
    assert_eq!(
        resolved_by_code,
        std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
    );

    assert_ne!(
        code_lookup_tag("0123456789abcdef0123456789abcdef")?,
        "0123456789abcdef"
    );

    server.abort();
    let _ = server.await;
    Ok(())
}

#[test]
fn bgra_to_rgb_swaps_channels_cleanly() {
    let bgra = [10u8, 20, 30, 255, 40, 50, 60, 255];
    let mut rgb = Vec::new();
    bgra_to_rgb(&bgra, &mut rgb);
    assert_eq!(rgb, vec![30, 20, 10, 60, 50, 40]);
}

#[test]
fn semver_comparison_detects_updates() {
    assert_eq!(parse_semver("v0.1.0"), Some((0, 1, 0)));
    assert_eq!(parse_semver("0.2.1-beta"), Some((0, 2, 1)));
    assert!(is_newer_version("v0.1.1", "0.1.0"));
    assert!(is_newer_version("0.2.0", "0.1.9"));
    assert!(!is_newer_version("v0.1.0", "0.1.0"));
    assert!(!is_newer_version("0.0.9", "0.1.0"));
    assert_eq!(
        parse_sha256_digest(
            "sha256:1F55C1C43BCF2568AFA62C1BF43533AB4BFC0F042AC3E21A01C24F7CC867ACB9"
        )
        .as_deref(),
        Some("1f55c1c43bcf2568afa62c1bf43533ab4bfc0f042ac3e21a01c24f7cc867acb9")
    );
    assert!(parse_sha256_digest("sha256:bad").is_none());
}
