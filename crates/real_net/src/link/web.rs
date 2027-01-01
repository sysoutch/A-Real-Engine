//! Connections in browsers, which have all of it built in.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    EventTarget, MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelEvent,
    RtcDataChannelInit, RtcDataChannelState, RtcDataChannelType, RtcIceCandidateInit,
    RtcPeerConnection, RtcPeerConnectionIceEvent, RtcPeerConnectionState, RtcSdpType,
    RtcSessionDescriptionInit,
};

use super::{
    is_relayed, without_origin, ChannelKind, LinkEvent, Trouble, Ways, NO_RELAY, SILENT_RELAY,
};

const PAGE_CLOSES: &str = "pagehide";

fn page() -> EventTarget {
    js_sys::global().unchecked_into()
}

struct Inner {
    peer: RtcPeerConnection,
    channels: RefCell<Vec<(String, RtcDataChannel)>>,
    events: RefCell<VecDeque<LinkEvent>>,
    /// Addresses of the other side that came before its description.
    early: RefCell<Vec<String>>,
    is_described: RefCell<bool>,
    /// Only over a relay, and whether one gave an address.
    relay_only: bool,
    has_relay: RefCell<bool>,
    /// Says goodbye when the page is closed.
    page_closes: RefCell<Option<js_sys::Function>>,
    /// They live as long as the connection.
    listeners: RefCell<Vec<Box<dyn std::any::Any>>>,
}

/// A connection to one other player. Letting go of it ends it.
pub struct Link {
    inner: Option<Rc<Inner>>,
    problem: Option<String>,
}

fn told(problem: JsValue) -> String {
    let message = Reflect::get(&problem, &"message".into()).ok();
    message
        .and_then(|message| message.as_string())
        .unwrap_or_else(|| format!("{problem:?}"))
}

impl Inner {
    fn tell(&self, event: LinkEvent) {
        self.events.borrow_mut().push_back(event);
    }

    /// Runs a function for each event, without keeping the connection alive.
    fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
        self: &Rc<Self>,
        run: impl Fn(&Rc<Self>, E) + 'static,
    ) -> js_sys::Function {
        let inner = Rc::downgrade(self);
        let closure = Closure::<dyn FnMut(E)>::new(move |event| {
            if let Some(inner) = inner.upgrade() {
                run(&inner, event);
            }
        });
        let function = closure.as_ref().unchecked_ref::<js_sys::Function>().clone();
        self.listeners.borrow_mut().push(Box::new(closure));
        function
    }

    fn add_channel(self: &Rc<Self>, channel: RtcDataChannel) {
        channel.set_binary_type(RtcDataChannelType::Arraybuffer);
        let label = channel.label();
        let open = {
            let label = label.clone();
            self.listen(move |inner, _: JsValue| inner.tell(LinkEvent::Open(label.clone())))
        };
        let is_open = channel.ready_state() == RtcDataChannelState::Open;
        channel.set_onopen(Some(&open));
        channel.set_onclose(Some(&self.listen(|inner, _: JsValue| {
            inner.tell(LinkEvent::Closed("the other player left".into()));
        })));
        let from = label.clone();
        channel.set_onmessage(Some(&self.listen(move |inner, event: MessageEvent| {
            let data = event.data();
            let (is_text, data) = match data.as_string() {
                Some(text) => (true, text.into_bytes()),
                None => match data.dyn_ref::<ArrayBuffer>() {
                    Some(buffer) => (false, Uint8Array::new(buffer).to_vec()),
                    None => return,
                },
            };
            let channel = from.clone();
            inner.tell(LinkEvent::Message {
                channel,
                is_text,
                data,
            });
        })));
        if is_open {
            self.tell(LinkEvent::Open(label.clone()));
        }
        self.channels.borrow_mut().push((label, channel));
    }

    async fn describe_self(&self, is_offer: bool) -> Result<(), JsValue> {
        let made = match is_offer {
            true => self.peer.create_offer(),
            false => self.peer.create_answer(),
        };
        let made = JsFuture::from(made).await?;
        let sdp = Reflect::get(&made, &"sdp".into())?
            .as_string()
            .unwrap_or_default();
        JsFuture::from(self.peer.set_local_description(made.unchecked_ref())).await?;
        self.tell(LinkEvent::Description { is_offer, sdp });
        Ok(())
    }

    async fn describe_other(&self, is_offer: bool, sdp: &str) -> Result<(), JsValue> {
        let kind = match is_offer {
            true => RtcSdpType::Offer,
            false => RtcSdpType::Answer,
        };
        let description = RtcSessionDescriptionInit::new(kind);
        description.set_sdp(sdp);
        JsFuture::from(self.peer.set_remote_description(&description)).await?;
        *self.is_described.borrow_mut() = true;
        let early = self.early.take();
        early.iter().for_each(|text| self.add_candidate(text));
        match is_offer {
            true => self.describe_self(false).await,
            false => Ok(()),
        }
    }

    fn add_candidate(&self, text: &str) {
        let candidate = RtcIceCandidateInit::new(text);
        candidate.set_sdp_m_line_index(Some(0));
        let added = self
            .peer
            .add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(&candidate));
        spawn_local(async move {
            if let Err(problem) = JsFuture::from(added).await {
                log::debug!(
                    "an address of the other player is of no use: {}",
                    told(problem)
                );
            }
        });
    }

    fn run(
        self: &Rc<Self>,
        work: impl std::future::Future<Output = Result<(), JsValue>> + 'static,
    ) {
        let inner = self.clone();
        spawn_local(async move {
            if let Err(problem) = work.await {
                inner.tell(LinkEvent::Closed(told(problem)));
            }
        });
    }
}

impl Link {
    pub fn new(ways: &Ways) -> Self {
        if ways.relay_only && ways.relays.is_empty() {
            return Self {
                inner: None,
                problem: Some(NO_RELAY.into()),
            };
        }
        match Self::open(ways) {
            Ok(inner) => Self {
                inner: Some(inner),
                problem: None,
            },
            Err(problem) => Self {
                inner: None,
                problem: Some(told(problem)),
            },
        }
    }

    fn open(ways: &Ways) -> Result<Rc<Inner>, JsValue> {
        let settings = RtcConfiguration::new();
        let list = Array::new();
        for server in &ways.servers {
            let one = Object::new();
            Reflect::set(&one, &"urls".into(), &server.into())?;
            list.push(&one);
        }
        for relay in &ways.relays {
            let one = Object::new();
            let urls: Array = relay.urls.iter().map(JsValue::from).collect();
            Reflect::set(&one, &"urls".into(), &urls)?;
            Reflect::set(&one, &"username".into(), &relay.username.as_str().into())?;
            Reflect::set(
                &one,
                &"credential".into(),
                &relay.credential.as_str().into(),
            )?;
            list.push(&one);
        }
        settings.set_ice_servers(&list);
        if ways.relay_only {
            Reflect::set(&settings, &"iceTransportPolicy".into(), &"relay".into())?;
        }
        let inner = Rc::new(Inner {
            peer: RtcPeerConnection::new_with_configuration(&settings)?,
            channels: RefCell::default(),
            events: RefCell::default(),
            early: RefCell::default(),
            is_described: RefCell::default(),
            relay_only: ways.relay_only,
            has_relay: RefCell::default(),
            page_closes: RefCell::default(),
            listeners: RefCell::default(),
        });
        let found = inner.listen(|inner, event: RtcPeerConnectionIceEvent| {
            let text = event.candidate().map(|candidate| candidate.candidate());
            match text.filter(|text| !text.is_empty()) {
                Some(text) if inner.relay_only => {
                    // The browser keeps to it already. This makes sure.
                    if is_relayed(&text) {
                        *inner.has_relay.borrow_mut() = true;
                        inner.tell(LinkEvent::Candidate(without_origin(&text)));
                    }
                }
                Some(text) => inner.tell(LinkEvent::Candidate(text)),
                // There are no more.
                None if inner.relay_only && !*inner.has_relay.borrow() => {
                    inner.tell(LinkEvent::Closed(SILENT_RELAY.into()));
                }
                None => {}
            }
        });
        inner.peer.set_onicecandidate(Some(&found));
        let changed = inner.listen(|inner, _: JsValue| match inner.peer.connection_state() {
            RtcPeerConnectionState::Connected => inner.tell(LinkEvent::Connected),
            RtcPeerConnectionState::Failed => {
                let why = "no way to the other player was found, or it broke";
                inner.tell(LinkEvent::Closed(why.into()));
            }
            _ => {}
        });
        inner.peer.set_onconnectionstatechange(Some(&changed));
        let came = inner.listen(|inner, event: RtcDataChannelEvent| {
            inner.add_channel(event.channel());
        });
        inner.peer.set_ondatachannel(Some(&came));
        // Without this, the other side waits half a minute for an answer.
        let closes = inner.listen(|inner, _: JsValue| inner.peer.close());
        page().add_event_listener_with_callback(PAGE_CLOSES, &closes)?;
        *inner.page_closes.borrow_mut() = Some(closes);
        Ok(inner)
    }

    /// Starts the connection from this side, with these channels.
    pub fn offer(&self, channels: &[ChannelKind]) {
        let Some(inner) = &self.inner else { return };
        for kind in channels {
            let settings = RtcDataChannelInit::new();
            settings.set_ordered(kind.ordered);
            if let Some(retries) = kind.retries {
                settings.set_max_retransmits(retries);
            }
            let made = inner
                .peer
                .create_data_channel_with_data_channel_dict(&kind.label, &settings);
            inner.add_channel(made);
        }
        let own = inner.clone();
        inner.run(async move { own.describe_self(true).await });
    }

    /// What the other side said in [`LinkEvent::Description`].
    pub fn describe(&self, is_offer: bool, sdp: &str) {
        let Some(inner) = &self.inner else { return };
        let (own, sdp) = (inner.clone(), sdp.to_string());
        inner.run(async move { own.describe_other(is_offer, &sdp).await });
    }

    /// An address of the other side.
    pub fn candidate(&self, text: &str) {
        let Some(inner) = &self.inner else { return };
        match *inner.is_described.borrow() {
            true => inner.add_candidate(text),
            false => inner.early.borrow_mut().push(text.into()),
        }
    }

    pub fn send(&self, channel: &str, is_text: bool, data: &[u8]) {
        let Some(inner) = &self.inner else { return };
        let channels = inner.channels.borrow();
        let Some((_, channel)) = channels.iter().find(|(label, _)| label == channel) else {
            return;
        };
        if channel.ready_state() != RtcDataChannelState::Open {
            return;
        }
        let sent = match std::str::from_utf8(data) {
            Ok(text) if is_text => channel.send_with_str(text),
            _ => channel.send_with_u8_array(data),
        };
        if let Err(problem) = sent {
            log::warn!("a message could not be sent: {}", told(problem));
        }
    }

    /// Bytes that were given to [`Link::send`] and have not left yet.
    pub fn waiting(&self) -> usize {
        let Some(inner) = &self.inner else { return 0 };
        let channels = inner.channels.borrow();
        channels
            .iter()
            .map(|(_, channel)| channel.buffered_amount() as usize)
            .sum()
    }

    /// Browsers have this in their own tools for developers.
    pub fn trouble(&self, _: Trouble) {}

    /// The next thing that happened.
    pub fn poll(&mut self) -> Option<LinkEvent> {
        if let Some(problem) = self.problem.take() {
            return Some(LinkEvent::Closed(problem));
        }
        let event = self.inner.as_ref()?.events.borrow_mut().pop_front()?;
        if matches!(event, LinkEvent::Closed(_)) {
            self.close();
        }
        Some(event)
    }

    fn close(&mut self) {
        if let Some(inner) = self.inner.take() {
            if let Some(closes) = inner.page_closes.take() {
                page()
                    .remove_event_listener_with_callback(PAGE_CLOSES, &closes)
                    .ok();
            }
            inner.peer.set_onicecandidate(None);
            inner.peer.set_onconnectionstatechange(None);
            inner.peer.set_ondatachannel(None);
            for (_, channel) in inner.channels.take() {
                channel.set_onopen(None);
                channel.set_onclose(None);
                channel.set_onmessage(None);
            }
            inner.peer.close();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.close();
    }
}
