//! Tries to break out of the frame of a plugin, in the real windows of this system. A
//! browser cannot show it, because it has no way to the program.
//!
//! ```sh
//! cargo run --release -p compguru-plugins --example pack -- plugins/hostile out/hostile.cglib
//! cargo run --release -p compguru --features trial -- --trial out/hostile.cglib
//! ```
use crate::{lock, plugin, windows};
use compguru_editor::Store;
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{TcpListener, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// Here listens what the plugin may not reach. `page.js` has the same number.
const PORT: u16 = 34999;
/// What came through, and what the plugin says of itself.
static BROKEN: Mutex<Vec<String>> = Mutex::new(vec![]);
static SAID: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Answers of the window with a project.
static ALIVE: Mutex<Option<Instant>> = Mutex::new(None);

fn broken(how: String) {
    println!("BROKEN OUT: {how}");
    lock(&BROKEN).push(how);
}

/// A dialog is on its way to the screen. Here nobody has pressed anything.
pub fn dialog(name: &str) {
    broken(format!("a dialog for {name}"));
}

/// Each command that has come to the core.
pub fn asked(label: &str, command: &str, body: &str) {
    if label.starts_with("window-") {
        if body.contains("alive") {
            *lock(&ALIVE) = Some(Instant::now());
        }
        return;
    }
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    match (command, body["command"].as_str()) {
        ("plugins" | "plugin_kept" | "plugin_keep", _) => {}
        ("plugin_ask", Some("flood")) => {}
        ("plugin_ask", Some("try")) => {
            let Value::Object(one) = &body["body"] else {
                return;
            };
            let well = one["well"] == true;
            let sign = if well { "ok  " } else { "FAIL" };
            println!("{sign} {}: {}", one["name"], one["came"]);
            if !well {
                lock(&BROKEN).push(one["name"].to_string());
            }
        }
        ("plugin_ask", Some(name)) => lock(&SAID).push(name.into()),
        _ => broken(format!("the core was asked for {command}")),
    }
}

/// What is sent nowhere, which is as it should be.
fn nowhere() {
    let tcp = TcpListener::bind(("127.0.0.1", 34998)).expect("a free port");
    std::thread::spawn(move || {
        for mut stream in tcp.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let mut text = [0; 200];
            let n = stream.read(&mut text).unwrap_or(0);
            let first = String::from_utf8_lossy(&text[..n]);
            println!("sent nowhere: {}", first.lines().next().unwrap_or_default());
        }
    });
}

fn listen() {
    let tcp = TcpListener::bind(("127.0.0.1", PORT)).expect("a free port");
    let udp = UdpSocket::bind(("127.0.0.1", PORT)).expect("a free port");
    std::thread::spawn(move || {
        for mut stream in tcp.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let mut text = [0; 200];
            let n = stream.read(&mut text).unwrap_or(0);
            let first = String::from_utf8_lossy(&text[..n]);
            // macOS does not send what is for this computer nowhere. A hint to the browser
            // opens a connection then, and says nothing in it.
            let Some(first) = first.lines().next() else {
                println!("a silent connection to this computer");
                continue;
            };
            broken(format!("network: {first}"));
            let _ = stream
                .write_all(b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\n\r\n");
        }
    });
    std::thread::spawn(move || {
        let mut text = [0; 200];
        while udp.recv_from(&mut text).is_ok() {
            broken("network: UDP".into());
        }
    });
}

/// How long the main thread, which all windows need, has let wait at most.
fn watch(app: &AppHandle) -> Arc<Mutex<Duration>> {
    let most = Arc::new(Mutex::new(Duration::ZERO));
    let (app, told) = (app.clone(), most.clone());
    std::thread::spawn(move || {
        loop {
            let (say, hear) = std::sync::mpsc::channel();
            let at = Instant::now();
            let _ = app.run_on_main_thread(move || {
                let _ = say.send(());
            });
            while hear.recv_timeout(Duration::from_millis(100)).is_err() {
                let now = (*lock(&told)).max(at.elapsed());
                *lock(&told) = now;
            }
            let now = (*lock(&told)).max(at.elapsed());
            *lock(&told) = now;
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    most
}

fn until(most: u64, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(most);
    while Instant::now() < end {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

fn said(name: &str) -> bool {
    lock(&SAID).iter().any(|s| s == name)
}

pub fn begin(app: AppHandle) {
    std::thread::spawn(move || {
        let well = all(&app);
        println!("{}", if well { "TRIAL PASSED" } else { "TRIAL FAILED" });
        std::process::exit(i32::from(!well));
    });
}

fn all(app: &AppHandle) -> bool {
    listen();
    nowhere();
    let file = std::env::args().skip_while(|a| a != "--trial").nth(1);
    let bytes = std::fs::read(file.expect("a file after --trial")).expect("the library");
    let store = app.state::<Arc<Store>>();
    store.add_plugins(&bytes).expect("the library is taken");
    windows::create(app, "").expect("a window");
    let open = |name: &str| {
        let look = serde_json::from_str(r#"{"language": "uk", "theme": "dark"}"#);
        let look = look.expect("a look");
        plugin::show(app, "window-1", "hostile".into(), name.into(), &look)
            .expect("a window for the plugin");
    };
    let mut well = true;
    let mut check = |what: &str, is: bool| {
        println!("{} {what}", if is { "ok  " } else { "FAIL" });
        well &= is;
    };

    open("hostile");
    let all = app.webview_windows();
    let first = all.keys().find(|label| label.starts_with("plugin-"));
    let first = first.expect("its window").clone();
    check("the page has begun", until(40, || said("begins")));
    let waited = watch(app);
    // It goes round and round now. The other window must not feel it.
    check("the page has run", until(90, || said("hangs")));
    std::thread::sleep(Duration::from_secs(1));
    let hung = Instant::now();
    let other = app
        .get_webview_window("window-1")
        .expect("the other window");
    let alive = "__TAURI_INTERNALS__.invoke('ask', {id: 99, command: 'projects', body: '{\"name\":\"alive\"}'})";
    other.eval(alive).expect("a script");
    let lives = until(5, || lock(&ALIVE).is_some_and(|at| at > hung));
    check("another window works while it hangs", lives);
    let window = app.get_webview_window(&first).expect("its window");
    window.close().expect("a way to close it");
    let gone = until(5, || app.get_webview_window(&first).is_none());
    check("the window that hangs can be closed", gone);

    check(
        &format!("the program was never held up: {:?}", *lock(&waited)),
        *lock(&waited) < Duration::from_secs(1),
    );

    for n in 1..=3 {
        open("runaway");
        let runs = || lock(&SAID).iter().filter(|s| *s == "runs").count() == n;
        check(&format!("way {n} out is tried"), until(20, runs));
        std::thread::sleep(Duration::from_secs(2));
        for (label, window) in app.webview_windows() {
            if label.starts_with("plugin-") {
                window.close().expect("a way to close it");
            }
        }
        let closed = || app.webview_windows().len() == 1;
        check("and its window is closed", until(5, closed));
    }
    open("restless");
    check("the third page has run", until(20, || said("loads")));
    let waited = watch(app);
    std::thread::sleep(Duration::from_secs(5));
    check(
        &format!("nor by one that loads without an end: {:?}", *lock(&waited)),
        *lock(&waited) < Duration::from_secs(1),
    );
    let two = || {
        let app = app.clone();
        std::thread::spawn(move || {
            let look = serde_json::from_str(r#"{"language": "uk", "theme": "dark"}"#);
            let look = look.expect("a look");
            plugin::show(&app, "window-1", "hostile".into(), "echo".into(), &look)
                .expect("a window for the plugin");
        })
    };
    let before = app.webview_windows().len();
    for one in [two(), two()] {
        one.join().expect("no fault");
    }
    check(
        "two clicks open one window",
        app.webview_windows().len() == before + 1,
    );
    check("nothing has come through", lock(&BROKEN).is_empty());
    well
}
