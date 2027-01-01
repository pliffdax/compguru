//! Windows with the page of a plugin. Our own page is in the window, and in a frame of
//! it the one of the plugin. The frame has no origin, so nothing of the program and of
//! the system answers it; if it hangs, only this window hangs, and can still be closed.
//! The window itself has no network and no storage, which no rule for a frame can
//! promise. `trial.rs` tries all of it out.
use crate::{Result, fault, lock, windows};
use compguru_editor::Store;
use compguru_net::{Diagnostic, fail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, EventTarget, Manager, State, UriSchemeContext, UriSchemeResponder, Url,
    WebviewWindow, Wry,
    async_runtime::spawn_blocking,
    http::{Request, Response},
    webview::{NewWindowResponse, PermissionResponse},
};

pub const SCHEME: &str = "plugin";
/// Nobody listens there, and everything that leaves the window has to go that way.
#[cfg(not(feature = "trial"))]
const NOWHERE: &str = "http://127.0.0.1:9";
/// Only the trial does, to see what would have left.
#[cfg(feature = "trial")]
const NOWHERE: &str = "http://127.0.0.1:34998";
/// How long a window may take to put a circuit into its project.
const PATIENCE: Duration = Duration::from_secs(20);

struct Shown {
    library: String,
    plugin: String,
    /// The label of the window that it was opened from. What the plugin makes goes
    /// there, as long as it is open.
    from: Option<String>,
    /// When the page was sent, for the last times.
    sent: VecDeque<Instant>,
}
/// By the label of the window.
#[derive(Default)]
pub struct Open(Mutex<HashMap<String, Shown>>);
/// Held while a window is made, so that two clicks do not make two.
#[derive(Default)]
pub struct Opening(Mutex<()>);

/// A page that loads itself anew without an end would keep the whole program busy. So
/// often it may in so much time.
const LOADS: (usize, Duration) = (20, Duration::from_secs(10));
/// Bytes of one command from the window of a plugin.
const LONG: usize = 32 << 20;

/// Circuits on their way, by their number.
#[derive(Default)]
pub struct Given(Mutex<(u32, HashMap<u32, mpsc::Sender<Value>>)>);

/// Runs in the frame, and in frames inside of it, before anything else. No policy knows of
/// calls in every engine. And the way to the program is there in each frame: it needs a
/// key, but the program reads all of a message before it looks for that.
const ALONE: &str = "if (window !== window.top) {
  const gone = (of, name) => { try { delete of[name]; } catch {} };
  for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection']) gone(window, name);
  if (window.webkit) gone(Object.getPrototypeOf(window.webkit), 'messageHandlers');
  if (window.UserMessageHandler) gone(UserMessageHandler.prototype, 'postMessage');
  if (window.chrome) gone(window.chrome, 'webview');
}";

/// Whether a window may give the core this command. That of a plugin speaks for its own
/// one only.
pub fn may(app: &AppHandle, label: &str, command: &str, body: &str) -> Result<()> {
    if !label.starts_with("plugin-") {
        return Ok(());
    }
    if body.len() > LONG {
        return fail("plugin_question", "");
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Whose {
        library: String,
        name: String,
    }
    let own = match command {
        "plugins" | "plugin_circuit" => true,
        "plugin_ask" | "plugin_kept" | "plugin_keep" => {
            let whose: Whose = serde_json::from_str(body).unwrap_or_default();
            let open = app.state::<Open>();
            let all = lock(&open.0);
            all.get(label)
                .is_some_and(|s| s.library == whose.library && s.plugin == whose.name)
        }
        _ => false,
    };
    if own { Ok(()) } else { fail("fault", command) }
}

pub fn closed(app: &AppHandle, label: &str) {
    let open = app.state::<Open>();
    let mut all = lock(&open.0);
    all.remove(label);
    // Another window may get the same label.
    for shown in all
        .values_mut()
        .filter(|s| s.from.as_deref() == Some(label))
    {
        shown.from = None;
    }
}

/// The page, for the window that it was opened in and for no other one.
pub fn answer(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let none = || {
        let none = Response::builder().status(404).body(vec![]);
        none.expect("an answer")
    };
    let open = app.state::<Open>();
    let shown = lock(&open.0)
        .get_mut(context.webview_label())
        .and_then(|s| {
            let (most, time) = LOADS;
            s.sent.retain(|at| at.elapsed() < time);
            // It is one document, and has nothing beside it.
            let may = request.uri().path().trim_matches('/').is_empty() && s.sent.len() < most;
            may.then(|| {
                s.sent.push_back(Instant::now());
                (s.library.clone(), s.plugin.clone())
            })
        });
    let Some((library, plugin)) = shown else {
        return responder.respond(none());
    };
    // Another thread may hold the libraries while it reads them.
    std::thread::spawn(move || {
        let store = app.state::<Arc<Store>>();
        let page = store.page(&library, &plugin, |page| {
            let mut response = Response::builder();
            for (name, value) in page.headers() {
                response = response.header(name, value);
            }
            let whole = response.body(page.document().to_vec());
            whole.expect("headers of ours")
        });
        responder.respond(page.unwrap_or_else(none));
    });
}

/// Our page, and the frame in it.
fn inside(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    match url.scheme() {
        "tauri" | SCHEME => host == "localhost",
        "http" => cfg!(windows) && ["tauri.localhost", "plugin.localhost"].contains(&host),
        // An empty frame inside of the frame.
        "about" => true,
        _ => false,
    }
}

/// Before macOS 14 a window cannot be cut off, and to ask for it ends the program.
fn can_be_cut_off() -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    let told = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output();
    let text = told.map(|t| String::from_utf8_lossy(&t.stdout).into_owned());
    let first = text.ok().and_then(|t| t.split('.').next()?.parse().ok());
    first.is_some_and(|version: u32| version >= 14)
}

/// How the person wants the program to look.
#[derive(Clone, Deserialize, Serialize)]
pub struct Look {
    language: String,
    theme: String,
}

#[tauri::command]
pub async fn open_plugin(
    app: AppHandle,
    window: WebviewWindow,
    library: String,
    plugin: String,
    look: Look,
) -> Result<()> {
    show(&app, window.label(), library, plugin, &look)
}

pub fn show(
    app: &AppHandle,
    from: &str,
    library: String,
    plugin: String,
    look: &Look,
) -> Result<()> {
    let store = app.state::<Arc<Store>>();
    if store.page(&library, &plugin, |_| ()).is_none() {
        return fail("plugins_missing", plugin);
    }
    let word = |text: &str| text.chars().all(|c| c.is_ascii_alphabetic());
    if !word(&look.language) || !word(&look.theme) {
        return Err(Diagnostic::new("invalid_request", "look"));
    }
    let Look { language, theme } = look;
    let address = format!("?plugin={library}/{plugin}&language={language}&theme={theme}");
    let opening = app.state::<Opening>();
    let _alone = lock(&opening.0);
    let open = app.state::<Open>();
    let there = lock(&open.0)
        .iter()
        .find(|(_, s)| {
            s.library == library && s.plugin == plugin && s.from.as_deref() == Some(from)
        })
        .map(|s| s.0.clone());
    if let Some(window) = there.and_then(|label| app.get_webview_window(&label)) {
        let _ = window.unminimize();
        return window.set_focus().map_err(fault);
    }
    let shown = Shown {
        library,
        plugin,
        from: Some(from.into()),
        sent: VecDeque::new(),
    };
    // The frame asks for its files before the window is ready.
    let label = windows::label("plugin");
    lock(&open.0).insert(label.clone(), shown);
    let mut builder = windows::builder(app, &label, &address, [1100.0, 760.0])
        .incognito(true)
        .initialization_script_for_all_frames(ALONE)
        .on_navigation(inside)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .on_permission_request(|_, _| PermissionResponse::Deny);
    if can_be_cut_off() {
        builder = builder.proxy_url(NOWHERE.parse().expect("an address"));
    }
    let folder = app.path().app_local_data_dir().map_err(fault)?;
    if cfg!(windows) {
        // WebView2 has one network for each folder. The last of these arguments takes away
        // the way around for this computer.
        builder = builder
            .data_directory(folder.join("plugins"))
            .additional_browser_args(&format!(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
                 --proxy-server={NOWHERE} --proxy-bypass-list=<-loopback>"
            ));
    } else if cfg!(target_os = "linux") {
        // Tauri tells only the first window of a folder where our pages are, though one that
        // keeps nothing does not share it. Nothing is written there.
        static LAST: AtomicU32 = AtomicU32::new(0);
        let n = LAST.fetch_add(1, Ordering::Relaxed);
        builder = builder.data_directory(folder.join(format!("plugin-{n}")));
    }
    let window = builder.build();
    if window.is_err() {
        closed(app, &label);
    }
    window.map(|_| ()).map_err(fault)
}

/// A circuit goes from the window of a plugin to the one that it was opened from, and the
/// answer of that one comes back. Nothing if it is closed.
#[tauri::command]
pub async fn give(app: AppHandle, window: WebviewWindow, made: Value) -> Result<Option<Value>> {
    let open = app.state::<Open>();
    let from = lock(&open.0)
        .get(window.label())
        .and_then(|s| s.from.clone());
    let Some(from) = from.filter(|label| app.get_webview_window(label).is_some()) else {
        return Ok(None);
    };
    let given = app.state::<Given>();
    let (say, hear) = mpsc::channel();
    let n = {
        let mut given = lock(&given.0);
        given.0 += 1;
        let n = given.0;
        given.1.insert(n, say);
        n
    };
    let letter = serde_json::json!({"n": n, "made": made});
    app.emit_to(EventTarget::webview_window(&from), "made", letter)
        .map_err(fault)?;
    let done = spawn_blocking(move || hear.recv_timeout(PATIENCE)).await;
    lock(&given.0).1.remove(&n);
    match done {
        Ok(Ok(done)) => Ok(Some(done)),
        // It is there and does not answer.
        _ => fail("transport", ""),
    }
}

/// The other window has taken the circuit in, or says why it has not.
#[tauri::command]
pub fn taken(given: State<'_, Given>, n: u32, done: Value) {
    if let Some(say) = lock(&given.0).1.remove(&n) {
        let _ = say.send(done);
    }
}

/// The windows of plugins go with the others.
#[tauri::command]
pub fn look(app: AppHandle, look: Look) -> Result<()> {
    let plugins = |target: &EventTarget| match target {
        EventTarget::WebviewWindow { label } => label.starts_with("plugin-"),
        _ => false,
    };
    app.emit_filter("look", look, plugins).map_err(fault)
}
