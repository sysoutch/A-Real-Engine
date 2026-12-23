//! Stands in for URage Now in tests and pictures: it answers like the real
//! program, but makes nothing and needs no graphics card.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{json, Value};

const MODEL: &[u8] = include_bytes!("../../templates/models/crate.glb");
const LOW: &[u8] = include_bytes!("../../templates/models/crate_low.glb");

pub struct State {
    /// The addresses that something was sent to, in order.
    pub asked: Vec<String>,
    /// What was sent to them.
    pub told: Vec<Value>,
    /// How many steps ran at once, now and at most.
    pub now: u32,
    pub most: u32,
    /// How long each step takes.
    pub time: Duration,
    /// The address that answers with a problem.
    pub broken: Option<&'static str>,
    /// Somebody else has a job there.
    pub busy: bool,
    stopped: Vec<String>,
    picture: Vec<u8>,
}

#[derive(Clone)]
pub struct Fake {
    pub address: String,
    state: Arc<Mutex<State>>,
}

impl Fake {
    pub fn start(picture: Vec<u8>, time: Duration) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let port = listener.local_addr().expect("it was just opened").port();
        let state = State {
            asked: Vec::new(),
            told: Vec::new(),
            now: 0,
            most: 0,
            time,
            broken: None,
            busy: false,
            stopped: Vec::new(),
            picture,
        };
        let fake = Self {
            address: format!("http://127.0.0.1:{port}"),
            state: Arc::new(Mutex::new(state)),
        };
        let own = fake.clone();
        std::thread::spawn(move || {
            for visitor in listener.incoming().flatten() {
                let fake = own.clone();
                std::thread::spawn(move || fake.answer(visitor));
            }
        });
        fake
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn answer(&self, mut visitor: TcpStream) -> Option<()> {
        let mut input = BufReader::new(visitor.try_clone().ok()?);
        let mut first = String::new();
        input.read_line(&mut first).ok()?;
        let mut length = 0;
        loop {
            let mut line = String::new();
            input.read_line(&mut line).ok()?;
            let line = line.trim().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("content-length:") {
                length = value.trim().parse().ok()?;
            }
        }
        let mut body = vec![0; length];
        input.read_exact(&mut body).ok()?;
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        let address = first.split(' ').nth(1)?;
        let (status, content) = self.content(address, body);
        // In parts, as the real one does it.
        let head = format!(
            "HTTP/1.1 {status} Answer\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n",
            content.len()
        );
        visitor.write_all(head.as_bytes()).ok()?;
        visitor.write_all(&content).ok()?;
        visitor.write_all(b"\r\n0\r\n\r\n").ok()
    }

    fn content(&self, address: &str, body: Value) -> (u16, Vec<u8>) {
        let (path, rest) = address.split_once('?').unwrap_or((address, ""));
        let text = |value: Value| (200, value.to_string().into_bytes());
        match path {
            "/health" => text(json!({ "ok": true, "service": "dashboard" })),
            "/api/generation-jobs" => {
                let status = if self.state().busy {
                    "running"
                } else {
                    "failed"
                };
                let done = |kind: &str, end: &str| {
                    json!({ "kind": kind, "status": "succeeded",
                        "startedAt": "2026-01-01T10:00:00.000Z",
                        "finishedAt": format!("2026-01-01T10:{end}.000Z") })
                };
                text(json!([
                    { "kind": "image", "status": status },
                    done("image", "01:10"),
                    done("model3d", "03:05"),
                ]))
            }
            "/api/generated-image-file" => (200, self.state().picture.clone()),
            "/api/model3d-file" if rest.contains("low") => (200, LOW.to_vec()),
            "/api/model3d-file" => (200, MODEL.to_vec()),
            "/api/dashboard-request-stop" => {
                let request = body["requestId"].as_str().unwrap_or_default();
                self.state().stopped.push(request.into());
                text(json!({ "ok": true, "interrupted": true }))
            }
            _ => self.work(path, body),
        }
    }

    fn work(&self, path: &str, body: Value) -> (u16, Vec<u8>) {
        let request = body["dashboardRequestId"].as_str().unwrap_or_default();
        let request = request.to_string();
        let time = {
            let mut state = self.state();
            state.asked.push(path.into());
            state.told.push(body);
            state.now += 1;
            state.most = state.most.max(state.now);
            state.time
        };
        let mut was_stopped = false;
        let start = std::time::Instant::now();
        while start.elapsed() < time && !was_stopped {
            std::thread::sleep(Duration::from_millis(5));
            was_stopped = !request.is_empty() && self.state().stopped.contains(&request);
        }
        let mut state = self.state();
        state.now -= 1;
        let problem = |status: u16, words: &str| {
            let words = json!({ "error": words }).to_string();
            (status, words.into_bytes())
        };
        if was_stopped {
            return problem(499, "Generation stopped.");
        }
        if state.broken == Some(path) {
            return problem(500, "ComfyUI is not running.\nMore for its log.");
        }
        let made = match path {
            "/api/image-generate" => json!({ "id": "p 1", "imageFileName": "one.png" }),
            "/api/model3d-generate" => json!({ "id": "m1", "modelFileName": "raw.fbx" }),
            "/api/model3d-remesh" => {
                json!({ "generated": { "id": "m2", "modelFileName": "mesh.glb" } })
            }
            "/api/model3d-lowpoly-generate" => {
                json!({ "generated": { "id": "m2", "modelFileName": "mesh.glb",
                    "lowPolyModelFileName": "mesh_lowpoly.glb" }, "targetFaceCount": 600 })
            }
            _ => return problem(404, "Not found"),
        };
        (200, made.to_string().into_bytes())
    }
}
