use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex, OnceLock, mpsc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

/// googlevideo refuses a whole-file request ("Range: bytes=0-") on the larger tracks from the iOS client
/// with 403, but serves bounded ranges. FFmpeg always asks for the whole file, so playback goes through a
/// small loopback server that turns its requests into bounded ranges.
struct Upstream {
    url: String,
    agent: String,
    length: u64,
    at: Instant,
}

fn relay_table() -> &'static Mutex<HashMap<String, Upstream>> {
    static TABLE: OnceLock<Mutex<HashMap<String, Upstream>>> = OnceLock::new();
    TABLE.get_or_init(Default::default)
}

fn relay_port() -> Option<u16> {
    static PORT: OnceLock<Option<u16>> = OnceLock::new();
    *PORT.get_or_init(|| {
        let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = serve(stream);
                });
            }
        });
        Some(port)
    })
}

/// A loopback address FFmpeg can read; the secret path keeps other local programs from using it.
fn relay(url: &str, agent: &str) -> Option<String> {
    let length = url::Url::parse(url)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == "clen")?
        .1
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0)?;
    let port = relay_port()?;
    let token = format!("{:032x}", rand::random::<u128>());
    let mut table = relay_table().lock().ok()?;
    table.retain(|_, entry| entry.at.elapsed() < CACHE_TTL + Duration::from_secs(600));
    table.insert(
        token.clone(),
        Upstream {
            url: url.to_owned(),
            agent: agent.to_owned(),
            length,
            at: Instant::now(),
        },
    );
    Some(format!("http://127.0.0.1:{port}/{token}"))
}

fn serve(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let (mut method, mut path) = (request.split(' ').next().unwrap_or(""), "");
    if let Some(p) = request.split(' ').nth(1) {
        path = p;
    }
    let mut range: Option<(u64, Option<u64>)> = None;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("range:")
            && let Some(spec) = value.trim().strip_prefix("bytes=")
            && let Some((a, b)) = spec.split_once('-')
        {
            range = a.trim().parse().ok().map(|a| (a, b.trim().parse().ok()));
        }
    }
    if method != "GET" && method != "HEAD" {
        method = "";
    }
    let entry = {
        let table = relay_table().lock().map_err(|_| std::io::ErrorKind::Other)?;
        table
            .get(path.trim_start_matches('/'))
            .map(|e| (e.url.clone(), e.agent.clone(), e.length))
    };
    // HTTP header lines end in CR LF; building them from parts keeps that visible.
    let reply = |lines: &[String]| lines.join("\r\n") + "\r\n\r\n";
    let (Some((url, agent, length)), false) = (entry, method.is_empty()) else {
        return stream.write_all(
            reply(&["HTTP/1.1 404 Not Found".into(), "Content-Length: 0".into(), "Connection: close".into()])
                .as_bytes(),
        );
    };
    let (start, end) = match range {
        Some((a, b)) => (a.min(length), b.unwrap_or(length - 1).min(length - 1)),
        None => (0, length - 1),
    };
    if start > end {
        return stream.write_all(
            reply(&[
                "HTTP/1.1 416 Range Not Satisfiable".into(),
                format!("Content-Range: bytes */{length}"),
                "Content-Length: 0".into(),
                "Connection: close".into(),
            ])
            .as_bytes(),
        );
    }
    let mut lines = vec![if range.is_some() { "HTTP/1.1 206 Partial Content" } else { "HTTP/1.1 200 OK" }.to_owned()];
    if range.is_some() {
        lines.push(format!("Content-Range: bytes {start}-{end}/{length}"));
    }
    lines.extend([
        "Content-Type: audio/mp4".into(),
        format!("Content-Length: {}", end - start + 1),
        "Accept-Ranges: bytes".into(),
        "Connection: close".into(),
    ]);
    if method == "HEAD" {
        return stream.write_all(reply(&lines).as_bytes());
    }
    // The probes already opened a connection to this media host.
    let client = client().ok_or(std::io::ErrorKind::Other)?;
    // The network side runs ahead of the decoder (up to six chunks queued), so a slow or
    // stalled request is retried and absorbed here instead of freezing the sound. A small first chunk
    // gets sound out quickly; later chunks are larger to keep the request count low.
    // A chunk that never arrives is sent on as `Err`, so the connection is cut and FFmpeg reconnects from where
    // it stopped, instead of the sound ending early as if the song were over.
    let (queue, chunks) = std::sync::mpsc::sync_channel::<Result<Vec<u8>, ()>>(6);
    std::thread::spawn(move || {
        let (mut at, mut size) = (start, 32 * 1024);
        while at <= end {
            let deadline = Instant::now() + Duration::from_secs(8);
            let mut data = None;
            for attempt in 0..3u64 {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                let to = at.saturating_add(size - 1).min(end);
                let response = client
                    .get(&url)
                    .timeout(remaining.min(Duration::from_secs(4)))
                    .header("User-Agent", &agent)
                    .header("Range", format!("bytes={at}-{to}"))
                    .send();
                if let Ok(response) = response {
                    // Repeating the identical denied or expired URL cannot refresh it.
                    if matches!(response.status().as_u16(), 401 | 403 | 404 | 410 | 416) {
                        break;
                    }
                    if response.status().as_u16() == 206 {
                        data = response.bytes().ok()
                            .filter(|bytes| bytes.len() as u64 == to - at + 1);
                    }
                }
                if data.is_some() {
                    break;
                }
                if attempt < 2 {
                    size = (size / 2).max(32 * 1024);
                    let backoff = Duration::from_millis(150 * (attempt + 1));
                    std::thread::sleep(backoff.min(deadline.saturating_duration_since(Instant::now())));
                }
            }
            let Some(data) = data else {
                let _ = queue.send(Err(()));
                break;
            };
            at += data.len() as u64;
            // Ramp up gradually. Slow connections can finish smaller requests.
            size = (size * 2).min(256 * 1024);
            // FFmpeg hung up (a seek or a skip): stop fetching.
            if queue.send(Ok(data.to_vec())).is_err() {
                break;
            }
        }
    });
    // Do not signal a successful empty song when the very first range failed.
    let Ok(Ok(first)) = chunks.recv() else {
        return stream.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    stream.write_all(reply(&lines).as_bytes())?;
    stream.write_all(&first)?;
    for chunk in chunks {
        match chunk {
            Ok(chunk) => stream.write_all(&chunk)?,
            Err(()) => {
                let _ = stream.shutdown(std::net::Shutdown::Both);
                return Err(std::io::ErrorKind::ConnectionReset.into());
            }
        }
    }
    Ok(())
}

/// Stream links stay valid for hours; twenty minutes is plenty and keeps a "warmed" track instant to start.
const CACHE_TTL: Duration = Duration::from_secs(20 * 60);

/// Why the last lookups failed, for the error shown when a song cannot be opened.
static NOTES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn note(text: String) {
    if let Ok(mut notes) = NOTES.lock() {
        if notes.len() > 8 {
            notes.clear();
        }
        notes.push(text);
    }
}

pub fn last_notes() -> String {
    NOTES.lock().map(|notes| notes.join("; ")).unwrap_or_default()
}

fn cache() -> &'static Mutex<HashMap<String, (Instant, Value)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, Value)>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn cached(id: &str) -> Option<Value> {
    let mut cache = cache().lock().ok()?;
    cache.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
    cache.get(id).map(|(_, value)| value.clone())
}

fn client() -> Option<&'static reqwest::blocking::Client> {
    static CLIENT: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                // The first request also pays for DNS and TLS, so it gets more room than a warm one.
                .connect_timeout(Duration::from_secs(4))
                .timeout(Duration::from_millis(6000))
                .build()
                .ok()
        })
        .as_ref()
}

/// Open the connections playback will need (DNS, TLS) before anyone presses Play.
pub fn preconnect() {
    if let Some(client) = client() {
        std::thread::scope(|scope| {
            for url in ["https://www.youtube.com/", "https://music.youtube.com/"] {
                scope.spawn(move || {
                    let _ = client.head(url).send();
                });
            }
        });
    }
}

/// Resolve stream links ahead of time (three at a time) so Play on these tracks starts at once.
pub fn warm(sources: Vec<String>) {
    std::thread::spawn(move || {
        let mut ids: Vec<String> = sources.iter().filter_map(|s| video_id(s)).collect();
        let mut seen = std::collections::HashSet::new();
        ids.retain(|id| seen.insert(id.clone()) && cached(id).is_none());
        for chunk in ids.chunks(3) {
            std::thread::scope(|scope| {
                for id in chunk {
                    scope.spawn(move || {
                        let _ = resolve_id(id);
                    });
                }
            });
        }
    });
}

struct Profile {
    endpoint: &'static str,
    agent: &'static str,
    context: fn() -> Value,
    /// Web-style clients (visionOS) identify themselves with headers and ask for a player-version stamp.
    web: Option<(&'static str, &'static str)>,
}

const PROFILES: [Profile; 4] = [
    Profile {
        endpoint: "https://www.youtube.com/youtubei/v1/player",
        agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        context: || json!({"clientName":"IOS","clientVersion":"20.10.4","deviceMake":"Apple","deviceModel":"iPhone16,2","osName":"iOS","osVersion":"18.3.2.22D60","hl":"en","gl":"US"}),
        web: None,
    },
    Profile {
        endpoint: "https://music.youtube.com/youtubei/v1/player",
        agent: "com.google.android.apps.youtube.music/7.27.52 (Linux; U; Android 14; en_US; Quest 3) gzip",
        context: || json!({"clientName":"ANDROID_MUSIC","clientVersion":"7.27.52","androidSdkVersion":34,"hl":"en","gl":"US"}),
        web: None,
    },
    // The visionOS client: no sign-in and no proof-of-origin token needed, and its links are not limited to the first
    // megabyte (the same one yt-dlp uses).
    Profile {
        endpoint: "https://www.youtube.com/youtubei/v1/player",
        agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
        context: || json!({"clientName":"VISIONOS","clientVersion":"1.02","deviceMake":"Apple","deviceModel":"RealityDevice17,1","userAgent":"Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15","osName":"visionOS","osVersion":"26.5.23O471","hl":"en","timeZone":"UTC","utcOffsetMinutes":0}),
        web: Some(("101", "1.02")),
    },
    // Meta Quest's YouTube app: its links are not limited to the first megabyte and need no sign-in.
    Profile {
        endpoint: "https://www.youtube.com/youtubei/v1/player",
        agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        context: || json!({"clientName":"ANDROID_VR","clientVersion":"1.65.10","deviceMake":"Oculus","deviceModel":"Quest 3","osName":"Android","osVersion":"12L","androidSdkVersion":32,"hl":"en","gl":"US"}),
        web: None,
    },
];

pub(crate) fn video_id(source: &str) -> Option<String> {
    let source = url::Url::parse(source).ok()?;
    let id = match source.host_str()? {
        "youtube.com" | "www.youtube.com" | "music.youtube.com" if source.path() == "/watch" => {
            source
                .query_pairs()
                .find(|(key, _)| key == "v")?
                .1
                .into_owned()
        }
        "youtu.be" => source.path().strip_prefix('/')?.to_owned(),
        _ => return None,
    };
    crate::youtube::validate_video(&id).ok()?;
    Some(id)
}

pub(crate) fn resolve(source: &str) -> Option<Value> {
    resolve_id(&video_id(source)?)
}

/// Public Piped servers, tried when YouTube's own clients are refused or slow. Many of them come and go, so a server
/// that failed is left alone for ten minutes.
const PIPED: [&str; 3] = ["https://api.piped.private.coffee", "https://pipedapi.kavin.rocks", "https://pipedapi.leptons.xyz"];

fn piped(client: &reqwest::blocking::Client, id: &str) -> Option<Value> {
    static DEAD: Mutex<Vec<(&'static str, Instant)>> = Mutex::new(Vec::new());
    let started = Instant::now();
    for base in PIPED {
        if started.elapsed() > Duration::from_secs(4) {
            break;
        }
        if DEAD.lock().ok()?.iter().any(|(b, at)| *b == base && at.elapsed() < Duration::from_secs(600)) {
            continue;
        }
        let response = client.get(format!("{base}/streams/{id}")).timeout(Duration::from_secs(3)).send().ok();
        // The video itself being refused (not found, private) says nothing about the server: do not blame it.
        if response.as_ref().is_some_and(|r| r.status().is_client_error() && r.status() != reqwest::StatusCode::TOO_MANY_REQUESTS) {
            return None;
        }
        let reply = response.filter(|r| r.status().is_success()).and_then(|r| r.json::<Value>().ok());
        let Some(reply) = reply else {
            if let Ok(mut dead) = DEAD.lock() {
                dead.retain(|(b, _)| *b != base);
                dead.push((base, Instant::now()));
            }
            note(format!("piped {base}: no answer"));
            continue;
        };
        let duration = reply["duration"].as_u64().filter(|d| *d > 0)?;
        let best = reply["audioStreams"]
            .as_array()?
            .iter()
            .filter(|s| s["videoOnly"] != true && s["mimeType"].as_str().is_some_and(|m| m.starts_with("audio/")))
            .filter_map(|s| Some((s["mimeType"].as_str()?.starts_with("audio/mp4"), s["bitrate"].as_u64().unwrap_or(0), s["url"].as_str()?)))
            .filter(|(_, _, url)| url.starts_with("https://"))
            .max_by_key(|(mp4, bitrate, _)| (*mp4, *bitrate));
        let Some((mp4, _, url)) = best else { continue };
        let ok = client.get(url).header("Range", "bytes=0-1").timeout(Duration::from_secs(4)).send().ok().is_some_and(|r| r.status().is_success());
        if ok {
            return Some(json!({"url":url,"headers":{},"duration":duration,"format":if mp4 {"m4a"} else {"webm"},"resolver":"piped"}));
        }
    }
    None
}

pub(crate) fn forget_failed(source: &str, failed_url: &Value) {
    if let Some(id) = video_id(source)
        && let Ok(mut entries) = cache().lock()
        && entries.get(&id).is_some_and(|(_, v)| &v["url"] == failed_url)
    {
        entries.remove(&id);
    }
}

fn resolve_id(id: &str) -> Option<Value> {
    shared_stream(id, || fetch_stream(id))
}

// Warm-up, search results and playback may refer to the same video with different URLs.
fn shared_stream(id: &str, fetch: impl FnOnce() -> Option<Value>) -> Option<Value> {
    crate::jobs::check_cancelled().ok()?;
    if let Some(hit) = cached(id) {
        return Some(hit);
    }
    let gate = crate::provider::resolve_gate(&format!("video:{id}"));
    let _guard = loop {
        crate::jobs::check_cancelled().ok()?;
        match gate.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::Poisoned(err)) => break err.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    if let Some(hit) = cached(id) {
        return Some(hit);
    }
    let stream = fetch()?;
    if let Ok(mut entries) = cache().lock() {
        entries.insert(id.to_owned(), (Instant::now(), stream.clone()));
    }
    Some(stream)
}

fn fetch_stream(id: &str) -> Option<Value> {
    let client = client()?;
    let (tx, rx) = mpsc::channel();
    let finished = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicBool::new(false));
    for profile in PROFILES {
        let (tx, finished) = (tx.clone(), finished.clone());
        let id = id.to_owned();
        std::thread::spawn(move || {
            let result = query(client, profile, &id);
            finished.fetch_add(1, Ordering::SeqCst);
            let _ = tx.send(result);
        });
    }
    // A second route through Piped: started once YouTube's own clients have all answered with nothing, or are slow.
    {
        let (tx, finished, done) = (tx.clone(), finished.clone(), done.clone());
        let id = id.to_owned();
        std::thread::spawn(move || {
            let begun = Instant::now();
            while !done.load(Ordering::SeqCst) && finished.load(Ordering::SeqCst) < PROFILES.len() && begun.elapsed() < Duration::from_millis(2500) {
                std::thread::sleep(Duration::from_millis(100));
            }
            if !done.load(Ordering::SeqCst) {
                let _ = tx.send(piped(client, &id));
            }
        });
    }
    drop(tx);
    let deadline = Instant::now() + Duration::from_millis(10_000);
    let result = loop {
        if crate::jobs::check_cancelled().is_err() || Instant::now() >= deadline {
            break None;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(remaining.min(Duration::from_millis(80))) {
            Ok(Some(stream)) => break Some(stream),
            Ok(None) | Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
        }
    };
    done.store(true, Ordering::SeqCst);
    result
}

/// The visitor id and cookies YouTube gives to a first-time visitor, taken from the small embed page.
fn visitor(client: &reqwest::blocking::Client, agent: &str, id: &str) -> Option<(String, String)> {
    // The same visitor serves every song for a while, so only the first lookup pays for the page.
    static KEPT: Mutex<Option<(Instant, (String, String))>> = Mutex::new(None);
    if let Ok(kept) = KEPT.lock()
        && let Some((at, pair)) = kept.as_ref()
        && at.elapsed() < Duration::from_secs(15 * 60)
    {
        return Some(pair.clone());
    }
    let found = fetch_visitor(client, agent, id)?;
    if let Ok(mut kept) = KEPT.lock() {
        *kept = Some((Instant::now(), found.clone()));
    }
    Some(found)
}

fn fetch_visitor(client: &reqwest::blocking::Client, agent: &str, id: &str) -> Option<(String, String)> {
    let response = client
        .get(format!("https://www.youtube.com/embed/{id}"))
        .header("User-Agent", agent)
        .header("Accept-Language", "en-us,en;q=0.5")
        .send()
        .map_err(|e| note(format!("embed page: {e}")))
        .ok()?;
    let cookies = response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok()?.split(';').next().map(str::to_owned))
        .collect::<Vec<_>>()
        .join("; ");
    let page = response.text().ok()?;
    let at = page.find("\"visitorData\":\"")? + "\"visitorData\":\"".len();
    let end = page[at..].find('"')?;
    let value = page[at..at + end].replace("%3D", "=");
    Some((value, cookies))
}

fn query(client: &reqwest::blocking::Client, profile: Profile, id: &str) -> Option<Value> {
    let name = profile.agent.chars().take(14).collect::<String>();
    let mut request = client
        .post(profile.endpoint)
        .query(&[("prettyPrint", "false")])
        .header("User-Agent", profile.agent)
        .header("X-Goog-Api-Format-Version", "2");
    let mut body = json!({"videoId":id,"context":{"client":(profile.context)()}});
    if let Some((number, version)) = profile.web {
        request = request
            .header("Origin", "https://www.youtube.com")
            .header("X-Youtube-Client-Name", number)
            .header("X-Youtube-Client-Version", version);
        body["playbackContext"] = json!({"contentPlaybackContext":{"html5Preference":"HTML5_PREF_WANTS","signatureTimestamp":20779}});
        body["contentCheckOk"] = json!(true);
        body["racyCheckOk"] = json!(true);
    }
    if profile.web.is_some() {
        // A web-style client is let in with a visitor id and the cookies YouTube hands out with any page.
        if let Some((visitor, cookies)) = visitor(client, profile.agent, id) {
            request = request.header("X-Goog-Visitor-Id", &visitor);
            if !cookies.is_empty() {
                request = request.header("Cookie", cookies);
            }
            body["context"]["client"]["visitorData"] = json!(visitor);
        }
    }
    let response = request
        .json(&body)
        .send()
        .map_err(|e| note(format!("{name} send: {e}")))
        .ok()?
        .error_for_status()
        .map_err(|e| note(format!("{name} status: {e}")))
        .ok()?
        .json::<Value>()
        .ok()?;
    if response["playabilityStatus"]["status"] != "OK" || response["videoDetails"]["videoId"] != id
    {
        note(format!("{name} playability: {}", response["playabilityStatus"]["status"]));
        return None;
    }
    let duration = response["videoDetails"]["lengthSeconds"]
        .as_str()?
        .parse::<u32>()
        .ok()
        .filter(|s| *s > 0)?;
    let formats = response["streamingData"]["adaptiveFormats"].as_array()?;
    let stream = formats
        .iter()
        .filter_map(|format| {
            let mime = format["mimeType"].as_str()?;
            let direct = format["url"].as_str()?;
            if !mime.starts_with("audio/") || !is_media_url(direct) {
                return None;
            }
            Some((
                mime.starts_with("audio/mp4"),
                format["bitrate"].as_u64().unwrap_or(0),
                direct,
                mime,
            ))
        })
        .max_by_key(|(mp4, bitrate, _, _)| (*mp4, *bitrate))?;
    let probe = client
        .get(stream.2)
        .header("User-Agent", profile.agent)
        .header("Range", "bytes=0-1")
        .send()
        .ok()?;
    if !probe.status().is_success() {
        return None;
    }
    // Drain the tiny response so the next range can reuse the TLS connection.
    if probe.content_length() == Some(2) {
        probe.bytes().ok()?;
    }
    // Some clients' links serve only the first megabyte and then answer 403 (no proof-of-origin token). Reading
    // a byte beyond it now rejects such a link at once, so the other client's link is used instead of the song
    // cutting out about a minute in.
    let length = url::Url::parse(stream.2)
        .ok()
        .and_then(|u| u.query_pairs().find(|(k, _)| k == "clen").and_then(|(_, v)| v.parse::<u64>().ok()))
        .unwrap_or(0);
    if length > 2 * 1024 * 1024 {
        let deep = client
            .get(stream.2)
            .header("User-Agent", profile.agent)
            .header("Range", "bytes=1572864-1572865")
            .send()
            .ok()?;
        if !deep.status().is_success() {
            note(format!("{name} deep range: {}", deep.status()));
            return None;
        }
        if deep.content_length() == Some(2) {
            deep.bytes().ok()?;
        }
    }
    let url = relay(stream.2, profile.agent).unwrap_or_else(|| stream.2.to_owned());
    Some(
        json!({"url":url,"headers":{"User-Agent":profile.agent},"duration":duration,"format":if stream.0 {"m4a"} else {"webm"},"resolver":"direct_youtube"}),
    )
}

fn is_media_url(value: &str) -> bool {
    url::Url::parse(value).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url
                .host_str()
                .is_some_and(|host| host == "googlevideo.com" || host.ends_with(".googlevideo.com"))
    })
}
