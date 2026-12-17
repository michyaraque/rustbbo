use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use num_bigint::BigUint;

use crate::crypto::{CryptoError, DiffieHellman, Random, Rc4, RsaKey, hex_decode, hex_encode, parse_decimal};
use crate::protocol::{Capability, Protocol};
use crate::wire::{Deframer, Frame, WireError, Writer};

#[derive(Debug, Clone, Default)]
pub struct Credentials {
    pub ticket: String,
    pub machine_id: String,
    pub fingerprint: String,
    pub client_url: String,
    pub variables_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Closed,
    AwaitingPrime,
    AwaitingServerKey,
    Authenticating,
    Ready,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Wire(#[from] WireError),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    #[error("the release does not know message {0}")]
    UnknownComposer(&'static str),
    #[error("handshake message {0} was malformed")]
    Handshake(&'static str),
}

#[derive(Debug, Clone)]
pub struct Incoming {
    pub name: &'static str,
    pub frame: Frame,
}

#[derive(Debug, Clone)]
pub enum Notice {
    MachineId(String),
    Disconnected { reason: i32 },
    Authenticated { account_id: i32 },
}

pub struct Session {
    protocol: Arc<Protocol>,
    credentials: Credentials,
    state: State,
    rsa: Option<RsaKey>,
    dh: Option<DiffieHellman>,
    outgoing: Option<Rc4>,
    incoming: Option<Rc4>,
    deframer: Deframer,
    scratch: Vec<u8>,
    held: Vec<(&'static str, Vec<u8>)>,
    transmit: VecDeque<Vec<u8>>,
    inbox: VecDeque<Incoming>,
    notices: VecDeque<Notice>,
    started: Instant,
}

const PLATFORM_HTML: i32 = 8;
const VERSION: i32 = 401;
const DEVICE_DESKTOP: i32 = 4;
const PRE_ENCRYPTION: [&str; 3] = ["ClientHello", "InitDiffieHandshake", "CompleteDiffieHandshake"];

pub fn disconnect_reason(code: i32) -> &'static str {
    match code {
        0 => "logout",
        1 => "just_banned",
        2 => "concurrent_login",
        3 => "connection_lost_to_peer",
        4 => "avatar_identity_change",
        5 => "remove_furniture_tool",
        10 => "still_banned",
        11 => "dual_login_by_userid",
        12 => "hotel_closed",
        13 => "dual_login_by_ip",
        16 => "peer_connection_missing",
        17 => "no_login_permission",
        18 => "duplicate_connection",
        19 => "hotel_closing",
        20 => "incorrect_password",
        22 => "invalid_login_ticket",
        23 => "version_check_url",
        24 => "version_check_property",
        25 => "version_check_machine_id",
        26 => "no_messenger_session",
        27 => "user_not_found",
        28 => "crypto_not_initialized",
        29 => "dev_crypto_not_allowed",
        100 => "duplicate_uuid_detected",
        101 => "old_session_in_proxy",
        102 => "public_key_not_numeric",
        103 => "public_key_too_short",
        104 => "socket_read_generic",
        105 => "socket_read_first_byte",
        106 => "socket_read_length",
        107 => "socket_read_body",
        108 => "socket_read_policy",
        109 => "socket_io_exception",
        110 => "socket_wrong_crypto",
        111 => "proxy_runtime_exception",
        112 => "idle_connection",
        113 => "pong_timeout",
        114 => "idle_connection_not_auth",
        115 => "idle_connection_no_user_id",
        116 => "write_closed_channel",
        120 => "too_many_bytes_pending_write",
        121 => "idle_connection_policy_request",
        122 => "incompatible_client_version",
        123 => "credentials_removed",
        124 => "insufficient_security_level",
        125 => "too_many_undefined_client_messages",
        126 => "invalid_parameter_range",
        _ => "unknown",
    }
}

impl Session {
    pub fn new(protocol: Arc<Protocol>, credentials: Credentials) -> Self {
        Self {
            protocol,
            credentials,
            state: State::Closed,
            rsa: None,
            dh: None,
            outgoing: None,
            incoming: None,
            deframer: Deframer::default(),
            scratch: Vec::with_capacity(512),
            held: Vec::new(),
            transmit: VecDeque::new(),
            inbox: VecDeque::new(),
            notices: VecDeque::new(),
            started: Instant::now(),
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn protocol(&self) -> &Arc<Protocol> {
        &self.protocol
    }

    pub fn open(&mut self) -> Result<(), SessionError> {
        let hello = self.protocol.hello.clone();
        self.compose("ClientHello", |w| {
            w.str(&hello.release).str(&hello.kind).int(PLATFORM_HTML).int(DEVICE_DESKTOP);
            let numeric: Vec<i32> =
                hello.capabilities.iter().filter_map(|c| if let Capability::Int(i) = c { Some(*i) } else { None }).collect();
            if !numeric.is_empty() {
                w.int(numeric.len() as i32);
                for i in numeric {
                    w.int(i);
                }
            }
        })?;
        if self.protocol.exchange_enabled() {
            self.rsa = Some(RsaKey::from_hex_modulus(self.protocol.key.as_deref().unwrap_or_default())?);
            self.state = State::AwaitingPrime;
            self.compose("InitDiffieHandshake", |_| {})
        } else {
            self.authenticate()
        }
    }

    pub fn compose(&mut self, name: &'static str, body: impl FnOnce(&mut Writer)) -> Result<(), SessionError> {
        let mut buf = std::mem::take(&mut self.scratch);
        buf.clear();
        let mut w = Writer::begin(&mut buf, 0);
        body(&mut w);
        w.finish();
        let result = self.send_frame(name, &mut buf);
        self.scratch = buf;
        result
    }

    pub fn send_frame(&mut self, name: &'static str, frame: &mut [u8]) -> Result<(), SessionError> {
        let id = self.protocol.composer_id(name).ok_or(SessionError::UnknownComposer(name))?;
        frame[4..6].copy_from_slice(&id.to_be_bytes());
        let allowed = self.state == State::Ready || PRE_ENCRYPTION.contains(&name) || (self.state == State::Authenticating);
        if !allowed {
            self.held.push((name, frame.to_vec()));
            return Ok(());
        }
        let mut bytes = frame.to_vec();
        if let Some(rc4) = self.outgoing.as_mut() {
            rc4.apply(&mut bytes);
        }
        self.transmit.push_back(bytes);
        Ok(())
    }

    pub fn receive(&mut self, data: &[u8], rng: &mut impl Random) -> Result<(), SessionError> {
        let start = self.deframer.pending_mut().len();
        self.deframer.push(data);
        if let Some(rc4) = self.incoming.as_mut() {
            rc4.apply(&mut self.deframer.pending_mut()[start..]);
        }
        while let Some(frame) = self.deframer.next_frame()? {
            let Some(name) = self.protocol.event_name(frame.id) else {
                continue;
            };
            if !self.handle_core(name, &frame, rng)? {
                self.inbox.push_back(Incoming { name, frame });
            }
        }
        Ok(())
    }

    fn handle_core(&mut self, name: &'static str, frame: &Frame, rng: &mut impl Random) -> Result<bool, SessionError> {
        let mut r = frame.reader();
        match name {
            "Ping" => {
                self.compose("Pong", |_| {})?;
                Ok(true)
            }
            "InitDiffieHandshake" if self.state == State::AwaitingPrime => {
                let prime = r.string().map_err(|_| SessionError::Handshake(name))?;
                let generator = r.string().map_err(|_| SessionError::Handshake(name))?;
                let rsa = self.rsa.as_ref().ok_or(SessionError::Handshake(name))?;
                let prime = parse_decimal(&rsa.verify(&hex_decode(&prime)?)?)?;
                let generator = parse_decimal(&rsa.verify(&hex_decode(&generator)?)?)?;
                let dh = DiffieHellman::new(prime, generator, rng)?;
                let encrypted = hex_encode(&rsa.encrypt(dh.public_decimal.as_bytes(), rng)?);
                self.dh = Some(dh);
                self.state = State::AwaitingServerKey;
                self.compose("CompleteDiffieHandshake", |w| {
                    w.str(&encrypted);
                })?;
                Ok(true)
            }
            "CompleteDiffieHandshake" if self.state == State::AwaitingServerKey => {
                let key = r.string().map_err(|_| SessionError::Handshake(name))?;
                let server_to_client = r.remaining() > 0 && r.bool().unwrap_or(false);
                let rsa = self.rsa.as_ref().ok_or(SessionError::Handshake(name))?;
                let server_public: BigUint = parse_decimal(&rsa.verify(&hex_decode(&key)?)?)?;
                let shared = self.dh.as_ref().ok_or(SessionError::Handshake(name))?.shared_key(&server_public)?;
                self.outgoing = Some(Rc4::new(&shared));
                if server_to_client {
                    let mut rc4 = Rc4::new(&shared);
                    rc4.apply(&mut self.deframer.pending_mut()[..]);
                    self.incoming = Some(rc4);
                }
                self.dh = None;
                self.authenticate()?;
                Ok(true)
            }
            "DisconnectReason" => {
                let reason = if r.remaining() > 0 { r.int().unwrap_or(-1) } else { -1 };
                self.notices.push_back(Notice::Disconnected { reason });
                Ok(true)
            }
            "UniqueMachineID" => {
                if let Ok(id) = r.string() {
                    self.credentials.machine_id = id.clone();
                    self.notices.push_back(Notice::MachineId(id));
                }
                Ok(true)
            }
            "AuthenticationOK" => {
                let account_id = r.int().unwrap_or_default();
                self.state = State::Ready;
                self.notices.push_back(Notice::Authenticated { account_id });
                self.compose("InfoRetrieve", |_| {})?;
                self.compose("EventLog", |w| {
                    w.str("Login").str("socket").str("client.auth_ok").str("").int(0);
                })?;
                self.compose("GetFurnitureAliases", |_| {})?;
                for (name, mut frame) in std::mem::take(&mut self.held) {
                    self.send_frame(name, &mut frame)?;
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    fn authenticate(&mut self) -> Result<(), SessionError> {
        self.state = State::Authenticating;
        let Credentials { ticket, machine_id, fingerprint, client_url, variables_url } = self.credentials.clone();
        let elapsed = self.started.elapsed().as_millis().min(i32::MAX as u128) as i32;
        self.compose("VersionCheck", |w| {
            w.int(VERSION).str(&client_url).str(&variables_url);
        })?;
        self.compose("UniqueID", |w| {
            w.str(&machine_id).str(&fingerprint).str("WEB/0,0,0,0");
        })?;
        self.compose("SSOTicket", |w| {
            w.str(&ticket).int(elapsed);
        })
    }

    pub fn poll_transmit(&mut self) -> Option<Vec<u8>> {
        self.transmit.pop_front()
    }

    pub fn poll_incoming(&mut self) -> Option<Incoming> {
        self.inbox.pop_front()
    }

    pub fn poll_notice(&mut self) -> Option<Notice> {
        self.notices.pop_front()
    }
}
