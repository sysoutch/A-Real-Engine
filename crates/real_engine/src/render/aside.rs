//! Programs that a browser translates on the side.
//!
//! Browsers can translate several programs at once and tell when they are done.
//! wgpu asks for the result of each one right away though, and that question
//! waits: 20 to 30 seconds for a large game. So every program is made twice.
//! The first time, wgpu hears that the program does not work before anyone
//! waited for it, and the browser goes on with it. Once it is done, the second
//! time takes the finished one.
//!
//! With WebGPU the browser itself has a way to make a pipeline on the side, but
//! wgpu does not use it: the first picture stood still for ten seconds. There
//! the first time orders the pipeline that way instead, and the second time gets
//! exactly that one.

#[cfg(target_arch = "wasm32")]
pub(super) use browser::{Aside, Started};
#[cfg(not(target_arch = "wasm32"))]
pub(super) use stand_in::{Aside, Started};

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::Duration;

    use js_sys::{Function, Reflect};
    use wasm_bindgen::prelude::*;
    use web_time::Instant;

    const LINK_DONE: u32 = 0x91B1;
    /// Chrome sometimes never tells that a program is done, and a game that waits
    /// for it would never begin. Even slow ones take about half of this.
    const LONGEST_WAIT: Duration = Duration::from_secs(10);
    /// Asking for a result makes the game stand still until it is there, so there
    /// are pictures between two of them.
    const BETWEEN_LATE: Duration = Duration::from_millis(250);

    /// What the browser works on.
    pub(in super::super) enum Started {
        Program(JsValue, Instant),
        /// Empty until it is there, and undefined if it does not work.
        Pipeline(Rc<RefCell<Option<JsValue>>>),
    }

    pub(in super::super) enum Aside {
        WebGl(WebGl),
        WebGpu { device: JsValue, order: Function },
    }

    const MAKE: &str = "createRenderPipeline";

    impl Aside {
        /// None if the browser cannot do it.
        pub fn webgl(canvas: &JsValue) -> Option<Self> {
            WebGl::new(canvas).map(Self::WebGl)
        }

        pub fn webgpu(device: JsValue) -> Option<Self> {
            let order = Reflect::get(&device, &"createRenderPipelineAsync".into()).ok()?;
            let order = order.dyn_into::<Function>().ok()?;
            Some(Self::WebGpu { device, order })
        }

        /// Whether what is started only works for exactly the pipeline that it
        /// was started with. Otherwise others that differ in blending and the
        /// like can share it.
        pub fn is_exact(&self) -> bool {
            matches!(self, Self::WebGpu { .. })
        }

        /// Lets the browser start with what `make` makes, which is of no use
        /// itself.
        pub fn start(&self, make: impl FnOnce()) -> Option<Started> {
            let (device, order) = match self {
                Self::WebGl(webgl) => {
                    let program = webgl.start(make)?;
                    return Some(Started::Program(program, Instant::now()));
                }
                Self::WebGpu { device, order } => (device, order),
            };
            let place = Rc::new(RefCell::new(None));
            let instead = {
                let (device, order, place) = (device.clone(), order.clone(), place.clone());
                Closure::<dyn Fn(JsValue) -> JsValue>::new(move |wish: JsValue| {
                    let ordered = order.call1(&device, &wish).ok();
                    let place = place.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        let made =
                            match ordered.and_then(|it| it.dyn_into::<js_sys::Promise>().ok()) {
                                Some(ordered) => {
                                    wasm_bindgen_futures::JsFuture::from(ordered).await.ok()
                                }
                                None => None,
                            };
                        *place.borrow_mut() = Some(made.unwrap_or(JsValue::UNDEFINED));
                    });
                    js_sys::Object::new().into()
                })
            };
            replaced(device, &[(MAKE, instead.as_ref().unchecked_ref())], make);
            Some(Started::Pipeline(place))
        }

        pub fn is_done(&self, started: &Started) -> bool {
            match (self, started) {
                (Self::WebGl(webgl), Started::Program(program, since)) => {
                    webgl.is_done(program) || webgl.is_late(*since)
                }
                (_, Started::Pipeline(place)) => place.borrow().is_some(),
                _ => true,
            }
        }

        /// What `make` makes is the finished one. It is not called for one that
        /// does not work.
        pub fn take(&self, started: Started, make: impl FnOnce()) {
            match (self, started) {
                (Self::WebGl(webgl), Started::Program(program, since)) => {
                    webgl.take(program, make);
                    if since.elapsed() > LONGEST_WAIT {
                        // Only now, as this may have taken seconds.
                        webgl.last_late.set(Some(Instant::now()));
                    }
                }
                (Self::WebGpu { device, .. }, Started::Pipeline(place)) => {
                    let Some(made) = place.take().filter(|made| made.is_object()) else {
                        return;
                    };
                    let kept = Closure::<dyn Fn() -> JsValue>::new(move || made.clone());
                    replaced(device, &[(MAKE, kept.as_ref().unchecked_ref())], make);
                }
                _ => {}
            }
        }
    }

    /// While `work` runs, the object answers in another way.
    fn replaced(object: &JsValue, answers: &[(&str, &Function)], work: impl FnOnce()) {
        // The engine may already answer for it, see `comeback.rs`.
        let own = |name: &str| {
            let object = object.dyn_ref::<js_sys::Object>()?;
            let is_own = js_sys::Object::get_own_property_descriptor(object, &name.into());
            is_own
                .is_object()
                .then(|| Reflect::get(object, &name.into()).ok())?
        };
        let before: Vec<_> = answers.iter().map(|(name, _)| own(name)).collect();
        for (name, answer) in answers {
            let _ = Reflect::set(object, &(*name).into(), answer);
        }
        work();
        // What it does itself shows again.
        for ((name, _), before) in answers.iter().zip(before) {
            if let Some(before) = before {
                let _ = Reflect::set(object, &(*name).into(), &before);
            } else if let Some(object) = object.dyn_ref::<js_sys::Object>() {
                let _ = Reflect::delete_property(object, &(*name).into());
            }
        }
    }

    pub(in super::super) struct WebGl {
        context: JsValue,
        /// The browser's own answer about a program.
        ask: Function,
        /// The program that was made or is to be taken.
        program: Rc<RefCell<JsValue>>,
        /// What the context does instead while a program is started, and while
        /// a finished one is taken.
        start: Vec<(&'static str, Function)>,
        take: Vec<(&'static str, Function)>,
        /// When the last one was taken that the browser did not call done.
        last_late: Cell<Option<Instant>>,
    }

    fn answer(make: impl Fn() -> JsValue + 'static) -> Function {
        let closure = Closure::<dyn Fn() -> JsValue>::new(make);
        closure.into_js_value().unchecked_into()
    }

    impl WebGl {
        fn new(canvas: &JsValue) -> Option<Self> {
            let function = |of: &JsValue, name: &str| {
                let found = Reflect::get(of, &name.into()).ok()?;
                found.dyn_into::<Function>().ok()
            };
            // The same one that wgpu has.
            let context = function(canvas, "getContext")?
                .call1(canvas, &"webgl2".into())
                .ok()
                .filter(|context| context.is_object())?;
            function(&context, "getExtension")?
                .call1(&context, &"KHR_parallel_shader_compile".into())
                .ok()
                .filter(|extension| extension.is_object())?;
            let ask = function(&context, "getProgramParameter")?;
            let create = function(&context, "createProgram")?;
            let program = Rc::new(RefCell::new(JsValue::NULL));
            let made = {
                let (context, program) = (context.clone(), program.clone());
                answer(move || {
                    let new = create.call0(&context).unwrap_or(JsValue::NULL);
                    *program.borrow_mut() = new.clone();
                    new
                })
            };
            let kept = {
                let program = program.clone();
                answer(move || program.borrow().clone())
            };
            let yes = answer(|| JsValue::TRUE);
            let no = answer(|| JsValue::FALSE);
            let silence = answer(|| JsValue::from_str(""));
            let nothing = answer(|| JsValue::UNDEFINED);
            Some(Self {
                context,
                ask,
                program,
                start: vec![
                    ("createProgram", made),
                    ("getShaderParameter", yes.clone()),
                    ("getShaderInfoLog", silence.clone()),
                    ("getProgramParameter", no),
                    ("getProgramInfoLog", silence.clone()),
                ],
                take: vec![
                    ("createProgram", kept),
                    ("shaderSource", nothing.clone()),
                    ("compileShader", nothing.clone()),
                    ("attachShader", nothing.clone()),
                    ("linkProgram", nothing),
                    ("getShaderParameter", yes),
                    ("getShaderInfoLog", silence),
                ],
                last_late: Cell::new(None),
            })
        }

        fn with(&self, answers: &[(&'static str, Function)], work: impl FnOnce()) {
            let answers: Vec<_> = answers.iter().map(|(name, make)| (*name, make)).collect();
            replaced(&self.context, &answers, work);
        }

        /// What `make` makes does not work, and wgpu says so.
        fn start(&self, make: impl FnOnce()) -> Option<JsValue> {
            *self.program.borrow_mut() = JsValue::NULL;
            // wgpu would write into the console that nothing works.
            let level = log::max_level();
            log::set_max_level(log::LevelFilter::Off);
            self.with(&self.start, make);
            log::set_max_level(level);
            let program = self.program.replace(JsValue::NULL);
            program.is_object().then_some(program)
        }

        fn is_done(&self, program: &JsValue) -> bool {
            let done = self.ask.call2(&self.context, program, &LINK_DONE.into());
            // Anything strange ends the waiting.
            done.map_or(true, |done| done != JsValue::FALSE)
        }

        /// Whether to take a program without the browser's word for it.
        fn is_late(&self, since: Instant) -> bool {
            let last = self.last_late.get();
            since.elapsed() > LONGEST_WAIT && last.is_none_or(|last| last.elapsed() > BETWEEN_LATE)
        }

        fn take(&self, program: JsValue, make: impl FnOnce()) {
            *self.program.borrow_mut() = program;
            self.with(&self.take, make);
            *self.program.borrow_mut() = JsValue::NULL;
        }
    }
}

/// Everywhere else nothing has to wait. For tests, this behaves like a browser
/// that needs a few pictures for every program.
#[cfg(not(target_arch = "wasm32"))]
mod stand_in {
    use std::cell::Cell;

    pub(in super::super) struct Started(Cell<u32>);

    pub(in super::super) struct Aside {
        pub exact: bool,
    }

    impl Aside {
        pub fn is_exact(&self) -> bool {
            self.exact
        }

        pub fn start(&self, make: impl FnOnce()) -> Option<Started> {
            make();
            Some(Started(Cell::new(0)))
        }

        pub fn is_done(&self, started: &Started) -> bool {
            started.0.replace(started.0.get() + 1) >= 2
        }

        pub fn take(&self, _: Started, make: impl FnOnce()) {
            make();
        }
    }
}
