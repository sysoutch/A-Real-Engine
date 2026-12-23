//! The steps from words or a picture to a finished model, one after the other
//! on a thread of its own. URage Now answers when a step is done, which takes
//! minutes, so nothing is ever asked for twice.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use super::http::{in_address, Problem, Server};

/// The longest that one step may take.
const LONGEST: Duration = Duration::from_secs(25 * 60);
const SHORT: Duration = Duration::from_secs(15);
const FILE: Duration = Duration::from_secs(120);
/// How often it looks whether others are finished.
const LOOK: Duration = Duration::from_secs(2);
/// Pixels of the textures. Larger ones only make a game slow to load.
const TEXTURE: u32 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Picture,
    Model,
    Mesh,
    LowPoly,
}

impl Step {
    pub const ALL: [Self; 4] = [Self::Picture, Self::Model, Self::Mesh, Self::LowPoly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Picture => "Picture",
            Self::Model => "3D model",
            Self::Mesh => "Clean mesh",
            Self::LowPoly => "Low-poly version",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Picture => "Painted from your words",
            Self::Model => "Built from the picture, without its light",
            Self::Mesh => "Fewer, even faces with the same look",
            Self::LowPoly => "For weak computers and things far away",
        }
    }

    /// The kind that URage Now's list of jobs gives it.
    fn kind(self) -> Option<&'static str> {
        match self {
            Self::Picture => Some("image"),
            Self::Model => Some("model3d"),
            _ => None,
        }
    }
}

/// What to make.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub about: String,
    pub faces: u32,
    pub low_faces: u32,
    /// Stop after the picture, so that somebody can look at it.
    pub look_first: bool,
}

/// What is finished already. A step that is here is not done again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    /// PNG or another kind that URage Now made.
    pub picture: Option<Vec<u8>>,
    /// The model's number in URage Now.
    model: Option<String>,
    /// The number and the file of the clean one.
    mesh: Option<(String, String)>,
}

impl Kept {
    pub fn from_picture(picture: Vec<u8>) -> Self {
        Self {
            picture: Some(picture),
            ..Default::default()
        }
    }

    pub fn has(&self, step: Step) -> bool {
        match step {
            Step::Picture => self.picture.is_some(),
            Step::Model => self.model.is_some(),
            Step::Mesh => self.mesh.is_some(),
            Step::LowPoly => false,
        }
    }
}

pub enum News {
    Step(Step),
    /// Somebody else uses URage Now, so this has to wait.
    Waiting(bool),
    /// How many seconds a step took lately.
    Usual(Step, f32),
    Kept(Kept),
    End(End),
}

pub enum End {
    /// The model and its low-poly version.
    Done(Vec<u8>, Vec<u8>),
    /// The picture is ready to be looked at.
    Look,
    Stopped,
    Failed(String),
}

/// Stops the work from outside.
#[derive(Clone, Default)]
pub struct Brake {
    stop: Arc<AtomicBool>,
    /// The name of the request that URage Now works on.
    request: Arc<Mutex<Option<String>>>,
}

impl Brake {
    fn is_pulled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn working_on(&self, request: Option<String>) {
        *self.request.lock().unwrap_or_else(|e| e.into_inner()) = request;
    }

    /// Says it once and waits for the answer, for when the editor closes and
    /// its threads end with it.
    pub fn pull_now(&self, server: &Server) {
        self.stop.store(true, Ordering::Relaxed);
        let request = self.request.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(request) = request.clone() {
            let stop = json!({ "requestId": request });
            let longest = Duration::from_secs(2);
            server
                .post("/api/dashboard-request-stop", &stop, longest)
                .ok();
        }
    }

    /// Ends the work as soon as possible. Pictures and models stop at once, the
    /// short steps after them come to their end first.
    pub fn pull(&self, server: Server) {
        if self.stop.swap(true, Ordering::Relaxed) {
            return;
        }
        let request = self.request.clone();
        std::thread::spawn(move || loop {
            // The request may still be on its way there.
            let wanted = request.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let Some(wanted) = wanted else {
                return;
            };
            let stop = json!({ "requestId": wanted });
            let answer = server.post("/api/dashboard-request-stop", &stop, SHORT);
            if answer.is_ok_and(|answer| answer["interrupted"] == true) {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        });
    }
}

/// Whether URage Now answers there, and not something else.
pub fn is_there(server: &Server) -> bool {
    let health = server.get_json("/health", Duration::from_secs(4));
    health.is_ok_and(|health| health["ok"] == true && health["service"] == "dashboard")
}

/// Does what is still missing.
pub fn run(server: &Server, order: &Order, mut kept: Kept, brake: &Brake, news: &Sender<News>) {
    let end = steps(server, order, &mut kept, brake, news);
    let end = match end {
        Ok(end) => end,
        // A step that was stopped ends with a problem too.
        Err(_) if brake.is_pulled() => End::Stopped,
        Err(problem) => End::Failed(problem.to_string()),
    };
    brake.working_on(None);
    news.send(News::End(end)).ok();
}

fn steps(
    server: &Server,
    order: &Order,
    kept: &mut Kept,
    brake: &Brake,
    news: &Sender<News>,
) -> Result<End, Problem> {
    let tell = |what: News| {
        news.send(what).ok();
    };
    // Between two steps, and before the first.
    let begin = |step: Step| -> Result<bool, Problem> {
        tell(News::Step(step));
        wait_for_others(server, brake, news)?;
        Ok(!brake.is_pulled())
    };
    let wrong =
        |what: &str| Problem::Refused(200, format!("URage Now finished, but there is no {what}."));

    if kept.picture.is_none() {
        if !begin(Step::Picture)? {
            return Ok(End::Stopped);
        }
        let request = request_name();
        brake.working_on(Some(request.clone()));
        if brake.is_pulled() {
            return Ok(End::Stopped);
        }
        let body = json!({
            "prompt": painted(&order.about), "width": 1024, "height": 1024,
            "autoPrompt": false, "autoFileName": false,
            "dashboardRequestId": request,
        });
        let made = server.post("/api/image-generate", &body, LONGEST);
        brake.working_on(None);
        let made = made?;
        let (id, file) = (word(&made, "id"), word(&made, "imageFileName"));
        let (id, file) = id.zip(file).ok_or_else(|| wrong("picture"))?;
        let path = format!(
            "/api/generated-image-file?imageId={}&file={}",
            in_address(&id),
            in_address(&file)
        );
        kept.picture = Some(server.get(&path, FILE)?);
        tell(News::Kept(kept.clone()));
        if order.look_first {
            return Ok(match brake.is_pulled() {
                true => End::Stopped,
                false => End::Look,
            });
        }
    }

    if kept.model.is_none() {
        if !begin(Step::Model)? {
            return Ok(End::Stopped);
        }
        let picture = kept.picture.as_ref().expect("it was just made");
        let kind = match image::guess_format(picture) {
            Ok(format) => format.to_mime_type(),
            Err(_) => return Err(wrong("picture that can be read")),
        };
        let request = request_name();
        brake.working_on(Some(request.clone()));
        if brake.is_pulled() {
            return Ok(End::Stopped);
        }
        let body = json!({
            "imageInput": format!("data:{kind};base64,{}", base64::encode(picture)),
            "imageFileNameHint": "picture.png",
            "dashboardRequestId": request,
        });
        let made = server.post("/api/model3d-generate", &body, LONGEST);
        brake.working_on(None);
        kept.model = Some(word(&made?, "id").ok_or_else(|| wrong("model"))?);
        tell(News::Kept(kept.clone()));
    }

    if kept.mesh.is_none() {
        if !begin(Step::Mesh)? {
            return Ok(End::Stopped);
        }
        let body = json!({
            "modelId": kept.model, "method": "quadremesher", "targetFaces": order.faces,
            "bakeTextures": true, "textureSize": TEXTURE,
        });
        let made = server.post("/api/model3d-remesh", &body, LONGEST)?;
        let made = &made["generated"];
        let mesh = word(made, "id").zip(word(made, "modelFileName"));
        kept.mesh = Some(mesh.ok_or_else(|| wrong("clean mesh"))?);
        tell(News::Kept(kept.clone()));
    }
    let (id, file) = kept.mesh.clone().expect("it was just made");

    if !begin(Step::LowPoly)? {
        return Ok(End::Stopped);
    }
    let body = json!({
        "modelId": id, "executionTarget": "local", "targetFaces": order.low_faces,
        "llmTargetFaces": false, "prompt": order.about,
    });
    let made = server.post("/api/model3d-lowpoly-generate", &body, LONGEST)?;
    let made = &made["generated"];
    let low = word(made, "lowPolyModelFileName").ok_or_else(|| wrong("low-poly version"))?;
    let low_id = word(made, "id").unwrap_or_else(|| id.clone());
    if brake.is_pulled() {
        return Ok(End::Stopped);
    }
    let model = |id: &str, file: &str| {
        let path = format!(
            "/api/model3d-file?modelId={}&file={}",
            in_address(id),
            in_address(file)
        );
        let bytes = server.get(&path, FILE)?;
        // Games read nothing but this kind.
        match bytes.starts_with(b"glTF") {
            true => Ok(bytes),
            false => Err(wrong(".glb file")),
        }
    };
    Ok(End::Done(model(&id, &file)?, model(&low_id, &low)?))
}

/// What URage Now is told to paint. The picture has to show one thing only, as
/// everything in it becomes a part of the model.
fn painted(about: &str) -> String {
    let about = about.trim().trim_end_matches('.');
    format!(
        "{about}. One single object, the whole object in the middle of the picture with room \
         around it, game asset, plain white background, soft even light without shadows, no \
         ground, nothing else around it"
    )
}

/// Only one thing is made at a time, also if another program asked for it.
fn wait_for_others(server: &Server, brake: &Brake, news: &Sender<News>) -> Result<(), Problem> {
    let mut waited = false;
    loop {
        let jobs = match server.get_json("/api/generation-jobs?limit=60", SHORT) {
            Ok(jobs) => jobs,
            // An older version without a list.
            Err(Problem::Refused(404, _)) => return Ok(()),
            Err(problem) => return Err(problem),
        };
        let jobs = jobs.as_array().map(Vec::as_slice).unwrap_or_default();
        let is_busy = |job: &Value| matches!(job["status"].as_str(), Some("queued" | "running"));
        if !jobs.iter().any(is_busy) {
            for step in Step::ALL {
                if let Some(seconds) = usual(jobs, step) {
                    news.send(News::Usual(step, seconds)).ok();
                }
            }
            if waited {
                news.send(News::Waiting(false)).ok();
            }
            return Ok(());
        }
        if !waited {
            waited = true;
            news.send(News::Waiting(true)).ok();
        }
        let steps = LOOK.as_millis() / 100;
        for _ in 0..steps {
            if brake.is_pulled() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// How long the last few of this kind took.
fn usual(jobs: &[Value], step: Step) -> Option<f32> {
    let kind = step.kind()?;
    let of_kind = jobs
        .iter()
        .filter(|job| job["kind"] == kind && job["status"] == "succeeded");
    let times: Vec<f32> = of_kind
        .filter_map(|job| {
            let time = |name: &str| second_of_day(job[name].as_str()?);
            let (start, end) = (time("startedAt")?, time("finishedAt")?);
            Some((end - start).rem_euclid(24.0 * 3600.0))
        })
        .take(5)
        .collect();
    let count = times.len() as f32;
    (count > 0.0).then(|| times.iter().sum::<f32>() / count)
}

/// From a time such as `2026-01-02T16:52:51.014Z`.
fn second_of_day(time: &str) -> Option<f32> {
    let (_, time) = time.split_once('T')?;
    let mut parts = time.trim_end_matches('Z').split(':');
    let mut next = || parts.next()?.parse::<f32>().ok();
    Some(next()? * 3600.0 + next()? * 60.0 + next()?)
}

fn word(json: &Value, name: &str) -> Option<String> {
    let word = json[name].as_str()?;
    (!word.is_empty()).then(|| word.to_string())
}

/// A name that no other request has.
fn request_name() -> String {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_micros());
    format!("real-engine-{}-{now}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_time_comes_from_the_last_jobs() {
        let job = |kind: &str, status: &str, start: &str, end: &str| json!({ "kind": kind, "status": status, "startedAt": start, "finishedAt": end });
        let jobs = [
            job(
                "image",
                "succeeded",
                "2026-01-01T23:59:30.000Z",
                "2026-01-02T00:00:30.500Z",
            ),
            job(
                "image",
                "failed",
                "2026-01-01T10:00:00.000Z",
                "2026-01-01T12:00:00.000Z",
            ),
            job(
                "model3d",
                "succeeded",
                "2026-01-01T10:00:00.000Z",
                "2026-01-01T10:03:00.000Z",
            ),
        ];
        assert_eq!(usual(&jobs, Step::Picture), Some(60.5));
        assert_eq!(usual(&jobs, Step::Model), Some(180.0));
        assert_eq!(usual(&jobs, Step::Mesh), None);
        assert_eq!(usual(&[], Step::Model), None);
    }
}
