//! Lobby fixtures: table reset, direct seeding of the Sixserver-written snapshot, and a tiny
//! stand-in for Sixserver's admin API that records what it receives.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::tourney::Ctx;
use super::Reply;

impl Ctx {
    pub async fn reset_lobbies(&self) {
        for t in ["evo_lobbies", "evo_lobbies_active"] {
            sqlx::query(&format!("DELETE FROM {t}"))
                .execute(&self.pool)
                .await
                .unwrap();
        }
    }

    pub async fn add_lobby(&self, name: &str, ty: &str) -> Reply {
        let body = json!({"name": name, "type": ty});
        self.admin_req("POST", "/api/admin/lobbies", Some(body))
            .await
    }

    pub async fn lobby_id(&self, name: &str) -> i64 {
        let r = self.add_lobby(name, "open").await;
        r.body["data"]["id"].as_i64().unwrap()
    }

    pub async fn overview(&self) -> Value {
        let r = self.admin_req("GET", "/api/admin/lobbies", None).await;
        r.body["data"].clone()
    }

    pub async fn seed_active(&self, pos: i32, name: &str, ty: &str, sm: i32, ch: i32) {
        sqlx::query(
            "INSERT INTO evo_lobbies_active \
             (`position`, name, lobby_type, show_matches, check_roster_hash, source, started_at) \
             VALUES (?, ?, ?, ?, ?, 'db', '2026-03-04 05:06:07')",
        )
        .bind(pos)
        .bind(name)
        .bind(ty)
        .bind(sm)
        .bind(ch)
        .execute(&self.pool)
        .await
        .unwrap();
    }
}

pub fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap().to_string())
        .collect()
}

/// One captured request: the request line plus the Authorization header.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub request_line: String,
    pub authorization: String,
}

pub struct Stub {
    pub url: String,
    pub seen: Arc<Mutex<Vec<Seen>>>,
}

/// Answers every request with `status` and records it. Reads only the header block.
pub async fn stub_sixserver(status: u16) -> Stub {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let log = log.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                let mut s = Seen {
                    request_line: text.lines().next().unwrap_or("").to_string(),
                    ..Seen::default()
                };
                for line in text.lines() {
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("authorization:") {
                        let idx = line.len() - v.len();
                        s.authorization = line[idx..].trim().to_string();
                    }
                }
                log.lock().unwrap().push(s);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = sock.write_all(reply.as_bytes()).await;
            });
        }
    });
    Stub { url, seen }
}

/// A URL nothing listens on: bind to get a free port, then drop the listener.
pub async fn dead_url() -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    url
}
