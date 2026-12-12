//! The artists a person plays most. Yours are published to the Dang Worker; a friend's are read back for their profile.
use super::*;
use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const REFRESH: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Book {
    seen: HashMap<String, (Vec<(String, u32)>, Instant)>,
    asked: HashSet<String>,
    published: Option<Vec<(String, u32)>>,
    last_try: Option<Instant>,
    last_check: Option<Instant>,
}
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);
fn book() -> std::sync::MutexGuard<'static, Book> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A person's top artists, most played first. Empty until the server answers; asked again after ten minutes.
pub fn of(ctx: &egui::Context, id: &str) -> Vec<(String, u32)> {
    if id.is_empty() {
        return Vec::new();
    }
    let mut b = book();
    let known = b.seen.get(id).cloned();
    let stale = known.as_ref().is_none_or(|(_, at)| at.elapsed() > REFRESH);
    if stale && b.asked.insert(id.to_owned()) {
        let (ctx, id) = (ctx.clone(), id.to_owned());
        let before = known.clone().map(|(list, _)| list);
        std::thread::spawn(move || {
            let reply = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(8))
                .build()
                .ok()
                .and_then(|c| c.get(format!("{}/artists", riff_core::dang::base())).query(&[("id", &id)]).send().ok()?.error_for_status().ok()?.json::<Value>().ok());
            let mut b = book();
            b.asked.remove(&id);
            match reply {
                Some(v) => {
                    let list = v["artists"].as_array().map(|a| a.iter().filter_map(|x| Some((x["name"].as_str()?.to_owned(), x["count"].as_u64()? as u32))).collect()).unwrap_or_default();
                    b.seen.insert(id, (list, Instant::now()));
                }
                // Keep what we had and try again in a minute.
                None => { b.seen.insert(id, (before.unwrap_or_default(), Instant::now() - REFRESH + Duration::from_secs(60))); }
            }
            drop(b);
            ctx.request_repaint();
        });
    }
    known.map(|(list, _)| list).unwrap_or_default()
}

/// True at most once every half minute, so the list is worked out that often rather than every frame.
pub fn due() -> bool {
    let mut b = book();
    if b.last_check.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
        return false;
    }
    b.last_check = Some(Instant::now());
    true
}

/// Sends your own list when it has changed since the last time it went out.
pub fn publish(token: &str, list: &[(String, u32)]) {
    let mut b = book();
    if list.is_empty() || b.published.as_deref() == Some(list) || b.last_try.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
        return;
    }
    b.last_try = Some(Instant::now());
    b.published = Some(list.to_vec());
    let (token, body) = (token.to_owned(), json!({"artists": list.iter().map(|(name, count)| json!({"name": name, "count": count})).collect::<Vec<_>>()}));
    std::thread::spawn(move || {
        let ok = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .ok()
            .and_then(|c| c.put(format!("{}/artists/me", riff_core::dang::base())).bearer_auth(token).json(&body).send().ok()?.error_for_status().ok())
            .is_some();
        if !ok {
            book().published = None;
        }
    });
}
