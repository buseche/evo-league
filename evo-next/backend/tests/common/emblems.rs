//! Emblem fixtures: a scripted Transport behind the real SafeFetcher (so allowlist, redirect and
//! size rules run for real) and a Ctx built with it. Nothing here can reach the network.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use evo_next::emblems::fetch::{BoxFut, FetchError, RawResponse, SafeFetcher, Transport};
use evo_next::emblems::index::SITEMAP_URL;
use evo_next::emblems::url::AllowedUrl;
use evo_next::emblems::EmblemRuntime;
use evo_next::routes::build_router;

use super::tourney::Ctx;
use super::{build_state_with, register_player, unique_name};

pub const RM_PAGE: &str = "https://football-logos.cc/spain/real-madrid/";
pub const RM_ASSET: &str =
    "https://assets.football-logos.cc/logos/spain/700x700/real-madrid.81d3d699.png";
pub const AR_PAGE: &str = "https://football-logos.cc/argentina/argentina-national-team/";
pub const AR_ASSET: &str =
    "https://assets.football-logos.cc/logos/argentina/700x700/argentina-national-team.83b3320e.png";

pub fn png(tag: u8) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&700u32.to_be_bytes());
    b.extend_from_slice(&700u32.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, tag, tag, tag, tag]);
    b
}

fn page(loc: &str, asset: &str, title: &str) -> String {
    format!(
        "<url><loc>{loc}</loc><image:image><image:loc>{asset}</image:loc>\
         <image:title>{title}</image:title></image:image></url>"
    )
}

pub fn sitemap_gz() -> Vec<u8> {
    let body = [
        page(RM_PAGE, RM_ASSET, "Real Madrid Logo"),
        page(
            "https://football-logos.cc/spain/atletico-madrid/",
            "https://assets.football-logos.cc/logos/spain/700x700/atletico-madrid.2bb560a3.png",
            "Atletico Madrid Logo",
        ),
        page(AR_PAGE, AR_ASSET, "Argentina National Team Logo"),
    ]
    .concat();
    let xml = format!("<urlset>{body}</urlset>");
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(xml.as_bytes()).unwrap();
    e.finish().unwrap()
}

type Canned = (u16, Option<String>, Vec<u8>);

#[derive(Clone, Default)]
pub struct Script {
    routes: Arc<Mutex<HashMap<String, Canned>>>,
    pub calls: Arc<Mutex<Vec<String>>>,
}

impl Script {
    pub fn ok(&self, url: &str, body: Vec<u8>) -> &Self {
        self.routes
            .lock()
            .unwrap()
            .insert(url.into(), (200, None, body));
        self
    }
    pub fn redirect(&self, url: &str, to: &str) -> &Self {
        self.routes
            .lock()
            .unwrap()
            .insert(url.into(), (302, Some(to.into()), vec![]));
        self
    }
    pub fn call_count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl Transport for Script {
    fn send<'a>(
        &'a self,
        url: &'a AllowedUrl,
        _max: usize,
    ) -> BoxFut<'a, Result<RawResponse, FetchError>> {
        self.calls.lock().unwrap().push(url.as_str().to_string());
        let found = self.routes.lock().unwrap().get(url.as_str()).cloned();
        Box::pin(async move {
            let (status, location, body) = found.unwrap_or((404, None, vec![]));
            Ok(RawResponse {
                status,
                location,
                body,
            })
        })
    }
}

pub fn default_script() -> Script {
    let s = Script::default();
    s.ok(SITEMAP_URL, sitemap_gz())
        .ok(RM_ASSET, png(1))
        .ok(AR_ASSET, png(2));
    s
}

/// Same fixture as `tourney::ctx` but with the emblem runtime wired to `script`.
pub async fn emblem_ctx(script: Script) -> Option<Ctx> {
    let (pool, state) = build_state_with(true, false, &[]).await?;
    let rt = EmblemRuntime::new(Arc::new(SafeFetcher::new(script)), Duration::ZERO);
    let app = build_router(state.with_emblems(rt));
    let (admin_id, admin) = register_player(&app, &pool, &unique_name()).await;
    sqlx::query("INSERT INTO weblm_admin (player_id, admin_full) VALUES (?, 'yes')")
        .bind(admin_id)
        .execute(&pool)
        .await
        .unwrap();
    let (user_id, user) = register_player(&app, &pool, &unique_name()).await;
    Some(Ctx {
        pool,
        app,
        admin,
        user,
        user_id,
    })
}
