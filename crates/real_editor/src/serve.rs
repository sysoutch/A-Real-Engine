//! Shows a game that was exported for browsers, which do not start one from a
//! file: a tiny web server for this computer only.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// The folders that are served, and their ports.
static SERVED: Mutex<Vec<(PathBuf, u16)>> = Mutex::new(Vec::new());

/// The address of a folder, which is served until the editor closes.
pub fn address(folder: &Path) -> std::io::Result<String> {
    let mut served = SERVED.lock().unwrap_or_else(|broken| broken.into_inner());
    let known = served.iter().find(|(known, _)| known == folder);
    let port = match known {
        Some((_, port)) => *port,
        None => {
            // Nobody else in the network can reach it.
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = listener.local_addr()?.port();
            let root = folder.to_path_buf();
            std::thread::spawn(move || {
                for visitor in listener.incoming().flatten() {
                    let root = root.clone();
                    std::thread::spawn(move || answer(visitor, &root));
                }
            });
            served.push((folder.into(), port));
            port
        }
    };
    Ok(format!("http://127.0.0.1:{port}/"))
}

/// The file that a request asks for, if it lies in the folder.
fn wanted(root: &Path, request: &str) -> Option<PathBuf> {
    let mut words = request.split(' ');
    let (method, address) = (words.next()?, words.next()?);
    let path = address.split(['?', '#']).next()?.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let path = Path::new(path);
    let inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let file = root.join(path);
    (method == "GET" && inside && file.is_file()).then_some(file)
}

fn answer(mut visitor: TcpStream, root: &Path) {
    let wait = Some(Duration::from_secs(5));
    visitor.set_read_timeout(wait).ok();
    let mut lines = BufReader::new((&visitor).take(16 * 1024)).lines();
    let Some(Ok(request)) = lines.next() else {
        return;
    };
    // The rest of the request does not matter, but wants to be read.
    while matches!(lines.next(), Some(Ok(line)) if !line.is_empty()) {}
    let file = wanted(root, &request);
    let found = file.and_then(|file| Some((std::fs::read(&file).ok()?, file)));
    let (state, kind, body) = match &found {
        Some((body, file)) => {
            let ending = file.extension().and_then(|ending| ending.to_str());
            let kind = match ending.unwrap_or_default() {
                "html" => "text/html; charset=utf-8",
                "js" => "text/javascript",
                "wasm" => "application/wasm",
                "png" => "image/png",
                "txt" => "text/plain; charset=utf-8",
                _ => "application/octet-stream",
            };
            ("200 OK", kind, &body[..])
        }
        None => ("404 Not Found", "text/plain", &b"not found"[..]),
    };
    let head = format!(
        "HTTP/1.1 {state}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    // A visitor who left early is no problem.
    let _ = visitor
        .write_all(head.as_bytes())
        .and_then(|()| visitor.write_all(body));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_of_the_folder_are_served() {
        let folder = std::env::temp_dir().join(format!("real_serve_{}", std::process::id()));
        std::fs::create_dir_all(folder.join("inner")).unwrap();
        std::fs::write(folder.join("inner/index.html"), "a page").unwrap();
        std::fs::write(folder.join("secret.txt"), "a secret").unwrap();
        let address = address(&folder.join("inner")).unwrap();
        assert_eq!(super::address(&folder.join("inner")).unwrap(), address);
        let ask = |path: &str| {
            let host = address.trim_start_matches("http://").trim_end_matches('/');
            let mut stream = TcpStream::connect(host).unwrap();
            write!(stream, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        assert!(ask("/?webgl").ends_with("\r\n\r\na page"));
        assert!(ask("/index.html").contains("text/html"));
        for path in ["/../secret.txt", "/..\\secret.txt", "//secret.txt", "/none"] {
            assert!(ask(path).starts_with("HTTP/1.1 404"), "{path}");
        }
        let secret = folder.join("secret.txt").display().to_string();
        assert!(ask(&format!("/{secret}")).starts_with("HTTP/1.1 404"));
        std::fs::remove_dir_all(&folder).ok();
    }
}
