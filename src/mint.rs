//! Everything between a plugin and Mint, without a word about gardens. Copy this file for your own plugin.
//!
//! - [`serve`] listens on loopback and lets nobody in but the Mint that knows the token.
//! - [`Plugin`] is what you write: answers to Mint's questions.
//! - [`News`] is how you tell Mint something without being asked: a page changed, or a message for a member.
//! - [`Troubles`] is what went wrong lately, for Mint's Health page.
//! - [`Helper`] starts a second program, watches it and starts it again.
//!
//! Mint describes all of it in `docs/writing-plugins.md`.

use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    hash::{BuildHasher, Hasher},
    io,
    process::Stdio,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    process::{Child, Command},
    sync::{mpsc, oneshot, Notify},
    time::{sleep, timeout},
};

const PROTOCOL: &[u8] = b"2";
/// A hundred events are the most that Mint sends at once.
const MOST: usize = 4 << 20;

pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn unix_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_millis() as i64)
}

/// What a question gets.
#[derive(Debug)]
pub enum Answer {
    Json(Value),
    /// A picture or a song, with its type.
    File(&'static str, Vec<u8>),
    /// There is no such thing.
    Gone,
    /// The person did something that doesn't work. They read this text, under the field if there is one.
    Refused { error: String, field: Option<&'static str> },
    /// Something is out of order, and may work later.
    Failed,
}

impl From<&str> for Answer {
    fn from(error: &str) -> Self {
        Self::Refused { error: error.into(), field: None }
    }
}

/// Your plugin.
pub trait Plugin: Send + Sync + 'static {
    /// `/v2/about`. `troubles` is there already.
    fn about(&self) -> Value;

    /// A question below `/v2/feature/`, such as `screen` or `act`. `news` never arrives here.
    fn ask(&self, question: &str, body: &Value) -> Answer;

    /// Everything else below `/v2/`, such as `art/…`, or `catalog/…` if it brings music. Still percent-encoded.
    fn get(&self, path: &str) -> impl Future<Output = Answer> + Send;

    /// Mint has just fetched this news.
    fn heard(&self, _news: &[Value]) {}
}

struct Door<P> {
    plugin: Arc<P>,
    token: String,
    news: News,
    troubles: Troubles,
}

pub async fn serve<P: Plugin>(listener: TcpListener, token: String, plugin: Arc<P>, news: News, troubles: Troubles) -> io::Result<()> {
    if !listener.local_addr()?.ip().is_loopback() || token.is_empty() {
        return Err(io::Error::other("this program listens on loopback only, and needs a token"));
    }
    let door = Arc::new(Door { plugin, token, news, troubles });
    axum::serve(listener, Router::new().fallback(respond::<P>).with_state(door)).await
}

/// In a time that doesn't tell how much of it was right.
fn equal(one: &[u8], other: &[u8]) -> bool {
    one.len() == other.len() && one.iter().zip(other).fold(0, |wrong, (a, b)| wrong | (a ^ b)) == 0
}

fn refused(token: &str, headers: &HeaderMap) -> Option<StatusCode> {
    let shown = headers.get(header::AUTHORIZATION).and_then(|value| value.as_bytes().strip_prefix(b"Bearer "));
    if !shown.is_some_and(|shown| equal(shown, token.as_bytes())) {
        return Some(StatusCode::UNAUTHORIZED);
    }
    (headers.get("x-mint-plugin-protocol").map(|value| value.as_bytes()) != Some(PROTOCOL)).then_some(StatusCode::BAD_REQUEST)
}

/// Dropped with everything it waits for as soon as Mint hangs up.
async fn respond<P: Plugin>(State(door): State<Arc<Door<P>>>, request: Request) -> Response {
    if let Some(status) = refused(&door.token, request.headers()) {
        return status.into_response();
    }
    let (parts, body) = request.into_parts();
    let Some(path) = parts.uri.path().strip_prefix("/v2/") else { return StatusCode::NOT_FOUND.into_response() };
    if let Some(question) = path.strip_prefix("feature/") {
        if parts.method != Method::POST {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        let Ok(body) = to_bytes(body, MOST).await else { return StatusCode::PAYLOAD_TOO_LARGE.into_response() };
        let Ok(body) = serde_json::from_slice::<Value>(&body) else { return StatusCode::BAD_REQUEST.into_response() };
        if question == "news" {
            let news = door.news.wait(&body).await;
            door.plugin.heard(news["news"].as_array().map_or(&[], Vec::as_slice));
            return told(Answer::Json(news));
        }
        return told(door.plugin.ask(question, &body));
    }
    if parts.method != Method::GET {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if path == "about" {
        let mut about = door.plugin.about();
        about["troubles"] = door.troubles.json();
        return told(Answer::Json(about));
    }
    told(door.plugin.get(path).await)
}

fn told(answer: Answer) -> Response {
    let json = |status: StatusCode, value: Value| (status, [(header::CONTENT_TYPE, "application/json")], value.to_string()).into_response();
    match answer {
        Answer::Json(value) => json(StatusCode::OK, value),
        Answer::File(kind, bytes) => ([(header::CONTENT_TYPE, kind)], bytes).into_response(),
        Answer::Gone => StatusCode::NOT_FOUND.into_response(),
        Answer::Refused { error, field: None } => json(StatusCode::UNPROCESSABLE_ENTITY, json!({"error": error})),
        Answer::Refused { error, field } => json(StatusCode::UNPROCESSABLE_ENTITY, json!({"error": error, "field": field})),
        Answer::Failed => StatusCode::BAD_GATEWAY.into_response(),
    }
}

/// What Mint hears without asking for it. It always has one question open and waits; the newest stay here, with a number
/// each, so that nothing is lost while Mint starts again. Mint takes 500 at a time, the oldest first.
#[derive(Clone)]
pub struct News(Arc<Told>);

struct Told {
    /// New with every start of the plugin.
    epoch: String,
    list: Mutex<(u64, VecDeque<(u64, Value)>)>,
    new: Notify,
}

impl Default for News {
    fn default() -> Self {
        let epoch = format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish());
        Self(Arc::new(Told { epoch, list: Mutex::default(), new: Notify::new() }))
    }
}

const KEPT: usize = 5000;
const AT_A_TIME: usize = 500;

pub const EVERYONE: &str = "everyone";
pub const ADMINS: &str = "admins";

impl News {
    /// Apps that show one of these load it again: `page`, `page/item`, `home` or `panel`.
    pub fn changed<S: AsRef<str>>(&self, to: &str, what: &[S]) {
        let what: Vec<&str> = what.iter().map(AsRef::as_ref).collect();
        self.tell(json!({"to": to, "changed": what}));
    }

    /// A message for one member. The same `key` counts once, forever. It needs `"may": ["notices"]` in plugin.json.
    pub fn notice(&self, to: &str, notice: Value) {
        self.tell(json!({"to": to, "notice": notice}));
    }

    fn tell(&self, mut entry: Value) {
        {
            let mut list = locked(&self.0.list);
            list.0 += 1;
            let number = list.0;
            entry["n"] = json!(number);
            list.1.push_back((number, entry));
            if list.1.len() > KEPT {
                list.1.pop_front();
            }
        }
        self.0.new.notify_waiters();
    }

    /// Takes back what is for somebody who has left, or says their name.
    pub fn forget(&self, to: &str, name: Option<&str>) {
        let named = |entry: &Value| name.is_some_and(|name| entry["notice"].to_string().contains(name));
        locked(&self.0.list).1.retain(|(_, entry)| entry["to"] != to && !named(entry));
    }

    /// Answers at once if there is something new or Mint doesn't know this start of the plugin, else after a while.
    async fn wait(&self, asked: &Value) -> Value {
        let known = asked["epoch"] == self.0.epoch.as_str();
        let after = if known { asked["after"].as_u64().unwrap_or(0) } else { 0 };
        let until = tokio::time::Instant::now() + Duration::from_secs(asked["wait"].as_u64().unwrap_or(25).min(60));
        loop {
            let more = self.0.new.notified();
            tokio::pin!(more);
            // From here on nothing is missed, also between looking and waiting.
            more.as_mut().enable();
            let news: Vec<Value> = locked(&self.0.list).1.iter().filter(|(number, _)| *number > after).take(AT_A_TIME).map(|(_, entry)| entry.clone()).collect();
            if !known || !news.is_empty() || tokio::time::timeout_at(until, more).await.is_err() {
                return json!({"epoch": self.0.epoch, "news": news});
            }
        }
    }
}

/// What went wrong lately, for the administrator. The same thing isn't told again for an hour.
#[derive(Clone, Default)]
pub struct Troubles(Arc<Mutex<VecDeque<(i64, String)>>>);

impl Troubles {
    pub fn record(&self, message: String) {
        let now = unix_ms();
        let mut known = locked(&self.0);
        if known.iter().any(|(at, old)| *old == message && now - at < 3_600_000) {
            return;
        }
        eprintln!("{message}");
        let at = known.back().map_or(now, |(last, _)| now.max(last + 1));
        known.push_back((at, message));
        if known.len() > 20 {
            known.pop_front();
        }
    }

    fn json(&self) -> Value {
        locked(&self.0).iter().map(|(at, message)| json!({"at": at, "message": message})).collect()
    }
}

/// A second program that this one starts itself, so it lives in the same box, stops at the same time and writes into
/// the same log. They talk over its input and output: a line of JSON with an `id` for a job, and one line back,
/// `{"id", "ok", "error"?}`. That needs no port.
pub struct Helper {
    id: &'static str,
    jobs: mpsc::UnboundedSender<(Value, oneshot::Sender<Result<(), String>>)>,
    state: Mutex<(&'static str, i64, String)>,
    stop: Notify,
    starts: AtomicU32,
}

impl Helper {
    /// `program` starts it. `told` is called when its state changes.
    pub fn start(id: &'static str, name: &'static str, program: impl Fn() -> Command + Send + Sync + 'static, troubles: Troubles, told: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        let (jobs, mut asked) = mpsc::unbounded_channel();
        let helper = Arc::new(Self { id, jobs, state: Mutex::new(("starting", unix_ms(), String::new())), stop: Notify::new(), starts: AtomicU32::new(0) });
        let watched = helper.clone();
        tokio::spawn(async move {
            let mut pause = 1;
            loop {
                let begin = Instant::now();
                let mut command = program();
                command.stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true);
                let why = match command.spawn() {
                    Err(error) => format!("it can’t be started: {error}"),
                    Ok(mut child) => {
                        watched.starts.fetch_add(1, Ordering::Relaxed);
                        watched.is("running", String::new());
                        told();
                        work(&mut child, &mut asked, &watched.stop).await
                    }
                };
                // Longer each time, unless it worked for a while.
                pause = if begin.elapsed() > Duration::from_secs(60) { 1 } else { pause };
                let note = format!("{name} stopped: {why}. It starts again by itself.");
                troubles.record(note.clone());
                watched.is("stopped", note);
                told();
                sleep(Duration::from_secs(pause)).await;
                pause = (pause * 2).min(60);
            }
        });
        helper
    }

    fn is(&self, state: &'static str, note: String) {
        *locked(&self.state) = (state, unix_ms(), note);
    }

    pub fn stopped(&self) -> bool {
        locked(&self.state).0 == "stopped"
    }

    /// Whether it had to be started more than once.
    pub fn came_back(&self) -> bool {
        self.starts.load(Ordering::Relaxed) > 1 && !self.stopped()
    }

    /// For `services` in `/v2/about`.
    pub fn json(&self) -> Value {
        let state = locked(&self.state);
        json!({"id": self.id, "state": state.0, "since": state.1, "note": state.2})
    }

    /// Waits until the job is done, also while the program starts again.
    pub async fn ask(&self, job: Value) -> Result<(), String> {
        let (done, answer) = oneshot::channel();
        self.jobs.send((job, done)).map_err(|_| "nobody is there")?;
        answer.await.unwrap_or_else(|_| Err("it stopped in the middle".into()))
    }

    /// Ends it. It comes back by itself.
    pub fn stop(&self) {
        self.stop.notify_one();
    }
}

type Jobs = mpsc::UnboundedReceiver<(Value, oneshot::Sender<Result<(), String>>)>;

/// Passes jobs on until the program ends, and says why it did.
async fn work(child: &mut Child, jobs: &mut Jobs, stop: &Notify) -> String {
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return "it has no input".into() };
    let mut lines = BufReader::new(from).lines();
    let mut open: HashMap<u64, oneshot::Sender<Result<(), String>>> = HashMap::new();
    let mut number = 0;
    loop {
        tokio::select! {
            job = jobs.recv() => {
                let Some((mut job, done)) = job else { return "nobody needs it".into() };
                number += 1;
                job["id"] = json!(number);
                open.insert(number, done);
                if to.write_all(format!("{job}\n").as_bytes()).await.is_err() {
                    break;
                }
            }
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { break };
                let Ok(line) = serde_json::from_str::<Value>(&line) else { continue };
                if let Some(done) = line["id"].as_u64().and_then(|id| open.remove(&id)) {
                    let error = line["error"].as_str().unwrap_or("it didn’t work").to_owned();
                    drop(done.send(if line["ok"] == true { Ok(()) } else { Err(error) }));
                }
            }
            () = stop.notified() => {
                drop(child.start_kill());
                break;
            }
        }
    }
    // What was open is dropped, so nobody waits for it any more.
    match timeout(Duration::from_secs(2), child.wait()).await {
        Ok(Ok(status)) => status.to_string(),
        _ => {
            drop(child.kill().await);
            "it closed its output".into()
        }
    }
}

/// What Mint's launcher says to the program.
pub struct Start {
    pub port: u16,
    pub token: String,
}

impl Start {
    pub fn from_env() -> io::Result<Self> {
        let given = |name: &str| {
            let value = std::env::var(name).ok().filter(|value| !value.is_empty());
            value.ok_or_else(|| io::Error::other(format!("{name} is missing. Mint starts this program, see README.md")))
        };
        let port = given("MINT_PLUGIN_PORT")?.parse().map_err(|_| io::Error::other("MINT_PLUGIN_PORT is no port"))?;
        Ok(Self { port, token: given("MINT_PLUGIN_TOKEN")? })
    }
}

#[cfg(unix)]
pub fn told_to_stop() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{signal, SignalKind};
    let (mut stop, mut interrupt) = (signal(SignalKind::terminate())?, signal(SignalKind::interrupt())?);
    Ok(async move {
        tokio::select! {
            _ = stop.recv() => {}
            _ = interrupt.recv() => {}
        }
    })
}

#[cfg(not(unix))]
pub fn told_to_stop() -> io::Result<impl Future<Output = ()>> {
    Ok(async { drop(tokio::signal::ctrl_c().await) })
}

/// Undoes `%20`. `None` if what comes out isn't text.
pub fn decoded(part: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = part.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || (bytes.next()? as char).to_digit(16);
            out.push((digit()? * 16 + digit()?) as u8);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}
