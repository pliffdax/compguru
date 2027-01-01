//! The commands over HTTP for the page in an ordinary browser, as
//! `./run browser` and the tests of the page need them. It listens on this
//! computer only and is not a part of the program.
use compguru_editor::{Result, Store, ask};
use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};

const MOST: usize = 64 << 20;

/// The path and the body.
fn read(stream: &TcpStream) -> std::io::Result<(String, String)> {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
    }
    if length > MOST {
        return Err(Error::from(ErrorKind::FileTooLarge));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let path = first.split_whitespace().nth(1).unwrap_or_default();
    Ok((path.into(), String::from_utf8_lossy(&body).into_owned()))
}

/// The page has closed the connection: it does not want the answer any more.
fn gone(stream: &TcpStream) -> bool {
    match stream.peek(&mut [0]) {
        Ok(read) => read == 0,
        Err(e) => e.kind() != ErrorKind::WouldBlock,
    }
}

fn answer(store: &Store, stream: &TcpStream, command: &str, body: &str) -> Result<String> {
    if stream.set_nonblocking(true).is_err() {
        return ask(store, command, body, &|| false);
    }
    let done = ask(store, command, body, &|| gone(stream));
    // The answer is written in one piece again.
    let _ = stream.set_nonblocking(false);
    done
}

/// `/plugin/LIBRARY/PLUGIN/`: the page of a plugin, as the program would send it.
fn page(store: &Store, path: &str, stream: &mut TcpStream) -> std::io::Result<()> {
    let parts: Vec<&str> = path.split('/').collect();
    let found = match parts[..] {
        [library, plugin, ""] => store.page(library, plugin, |page| {
            let mut head = String::new();
            for (name, value) in page.headers() {
                head += &format!("{name}: {value}\r\n");
            }
            (head, page.document().to_vec())
        }),
        _ => None,
    };
    let (status, (head, body)) = match found {
        Some(found) => ("200 OK", found),
        None => ("404 Not Found", Default::default()),
    };
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 {status}\r\n{head}Content-Length: {length}\r\nConnection: close\r\n\r\n"
    )?;
    stream.write_all(&body)
}

fn serve(store: &Store, mut stream: TcpStream) -> std::io::Result<()> {
    let (path, body) = read(&stream)?;
    if let Some(path) = path.strip_prefix("/plugin/") {
        return page(store, path, &mut stream);
    }
    let command = path.rsplit('/').next().unwrap_or_default();
    let (status, text) = match answer(store, &stream, command, &body) {
        Ok(text) => ("200 OK", text),
        Err(refusal) => (
            "422 Unprocessable Content",
            serde_json::to_string(&refusal).expect("a code and a field"),
        ),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
}

fn main() {
    let port = std::env::args().nth(1).unwrap_or_else(|| "34116".into());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("a free port");
    println!("ready on {port}");
    let store = Store::default();
    std::thread::scope(|scope| {
        for stream in listener.incoming().flatten() {
            let store = &store;
            scope.spawn(move || {
                let _ = serve(store, stream);
            });
        }
    });
}
