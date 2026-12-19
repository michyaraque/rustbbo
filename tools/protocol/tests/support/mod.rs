#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use protocol_sync::http::{Fetcher, HttpError};
use protocol_sync::protocol::{FORMAT, Handshake, ProtocolFile, Release, short_name};

pub const TYPE: &str = "FIXTYPE";
pub const SUBPROTOCOL: &str = "fixture-sub";
pub const DEFAULT_CAPABILITIES: &[&str] = &["fixture_cap_one", "fixture_cap_two"];

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn key() -> String {
    "ab".repeat(256)
}

pub fn hash(name: &str) -> String {
    let mut value: u64 = 0xcbf29ce484222325;
    for byte in name.bytes() {
        value ^= u64::from(byte);
        value = value.wrapping_mul(0x100000001b3);
    }
    format!("{:014x}", value & 0x00ff_ffff_ffff_ffff)
}

#[derive(Clone)]
pub struct Message {
    pub name: &'static str,
    pub id: u16,
    pub var: &'static str,
    pub code: String,
    pub literal: Option<&'static str>,
}

impl Message {
    pub fn new(name: &'static str, id: u16, var: &'static str, code: String) -> Self {
        Self { name, id, var, code, literal: None }
    }

    pub fn with_literal(mut self, literal: &'static str) -> Self {
        self.literal = Some(literal);
        self
    }
}

pub fn text_event(event_var: &str, parser_var: &str) -> String {
    let name = hash(&format!("{event_var}{parser_var}"));
    let template = r#"var __EVENT__=class extends BaseEvent{static{n(this,"_i__NAME__")}constructor(t){super(t,__PARSER__)}get text(){return this._parser.text}};
var __PARSER__=class{static{n(this,"_i__NAME__")}_value="";flush(){return!0}parse(t){return this._value=t._readText(),!0}get text(){return this._value}};"#;
    template.replace("__EVENT__", event_var).replace("__PARSER__", parser_var).replace("__NAME__", &name)
}

pub fn count_event(event_var: &str, parser_var: &str) -> String {
    let name = hash(&format!("{event_var}{parser_var}"));
    let template = r#"var __EVENT__=class extends BaseEvent{static{n(this,"_i__NAME__")}constructor(t){super(t,__PARSER__)}get count(){return this._parser.count}};
var __PARSER__=class{static{n(this,"_i__NAME__")}_count=0;flush(){return!0}parse(t){return this._count=t._readCount(),!0}get count(){return this._count}};"#;
    template.replace("__EVENT__", event_var).replace("__PARSER__", parser_var).replace("__NAME__", &name)
}

pub fn count_event_changed(event_var: &str, parser_var: &str) -> String {
    let name = hash(&format!("{event_var}{parser_var}"));
    let template = r#"var __EVENT__=class extends BaseEvent{static{n(this,"_i__NAME__")}constructor(t){super(t,__PARSER__)}get count(){return this._parser.count}};
var __PARSER__=class{static{n(this,"_i__NAME__")}_count=-1;flush(){return!0}parse(t){return this._count=t._readCount(),!0}get count(){return this._count}};"#;
    template.replace("__EVENT__", event_var).replace("__PARSER__", parser_var).replace("__NAME__", &name)
}

pub fn triple_event(event_var: &str, parser_var: &str) -> String {
    let name = hash(&format!("{event_var}{parser_var}"));
    let template = r#"var __EVENT__=class extends BaseEvent{static{n(this,"_i__NAME__")}constructor(t){super(t,__PARSER__)}get a(){return this._parser.a}get b(){return this._parser.b}};
var __PARSER__=class{static{n(this,"_i__NAME__")}_a=0;_b="";flush(){return!0}parse(t){return this._a=t._readCount(),this._b=t._readText(),!0}get a(){return this._a}get b(){return this._b}};"#;
    template.replace("__EVENT__", event_var).replace("__PARSER__", parser_var).replace("__NAME__", &name)
}

pub fn empty_event(event_var: &str, parser_var: &str) -> String {
    let name = hash(&format!("{event_var}{parser_var}"));
    let template = r#"var __EVENT__=class extends BaseEvent{static{n(this,"_i__NAME__")}constructor(t){super(t,__PARSER__)}};
var __PARSER__=class{static{n(this,"_i__NAME__")}parse(t){return!0}flush(){return!0}};"#;
    template.replace("__EVENT__", event_var).replace("__PARSER__", parser_var).replace("__NAME__", &name)
}

pub fn value_composer(var_name: &str) -> String {
    let name = hash(var_name);
    let template = r#"var __VAR__=class extends BaseComposer{static{n(this,"_i__NAME__")}constructor(t){this._value=t}getMessageArray(){return[this._value]}dispose(){}};"#;
    template.replace("__VAR__", var_name).replace("__NAME__", &name)
}

pub fn empty_composer(var_name: &str) -> String {
    let name = hash(var_name);
    let template = r#"var __VAR__=class extends BaseComposer{static{n(this,"_i__NAME__")}getMessageArray(){return[]}dispose(){}};"#;
    template.replace("__VAR__", var_name).replace("__NAME__", &name)
}

pub fn pair_composer(var_name: &str) -> String {
    let name = hash(var_name);
    let template = r#"var __VAR__=class extends BaseComposer{static{n(this,"_i__NAME__")}constructor(t,r){this._first=t,this._second=r}getMessageArray(){return[this._first,this._second]}dispose(){}};"#;
    template.replace("__VAR__", var_name).replace("__NAME__", &name)
}

pub fn hello_composer(var_name: &str, release: &str, method: &str) -> String {
    let name = hash(var_name);
    let template = r#"var __VAR__=class extends BaseComposer{static{n(this,"_i__NAME__")}_kind="__TYPE__";dispose(){}__METHOD__(){let e="__RELEASE__";return[e,this._kind,0,0,caps.length,...caps]}};"#;
    template
        .replace("__VAR__", var_name)
        .replace("__NAME__", &name)
        .replace("__TYPE__", TYPE)
        .replace("__METHOD__", method)
        .replace("__RELEASE__", release)
}

fn assignment(kind: &str, entry: &Message) -> String {
    let literal = entry.literal.map(str::to_string).unwrap_or_else(|| entry.id.to_string());
    format!("this.{kind}[{literal}]={};", entry.var)
}

pub fn build_launcher_with(release: &str, events: &[Message], composers: &[Message], capabilities: &[&str]) -> String {
    let definitions: String = events.iter().chain(composers).map(|entry| entry.code.as_str()).collect::<Vec<_>>().join("\n");
    let event_assignments: String = events.iter().map(|entry| assignment("events", entry)).collect();
    let composer_assignments: String = composers.iter().map(|entry| assignment("composers", entry)).collect();
    let capabilities = serde_json::to_string(capabilities).expect("capabilities JSON");
    let key = serde_json::to_string(&key()).expect("key JSON");
    let subprotocol = serde_json::to_string(SUBPROTOCOL).expect("subprotocol JSON");
    let table_hash = hash(release);
    let template = r#"var caps=__CAPS__;
__DEFINITIONS__
var FixtureTable=class{static{n(this,"_i__TABLE__")}events={};composers={};constructor(){__EVENTS____COMPOSERS__Object.freeze(this.events),Object.freeze(this.composers),Object.freeze(this)}};
helper(__KEY__,"10001");
var sub=__SUB__;
var FixtureSocket=class{connect(){return new WebSocket(this.url,sub)}};"#;
    template
        .replace("__CAPS__", &capabilities)
        .replace("__DEFINITIONS__", &definitions)
        .replace("__TABLE__", &table_hash)
        .replace("__EVENTS__", &event_assignments)
        .replace("__COMPOSERS__", &composer_assignments)
        .replace("__KEY__", &key)
        .replace("__SUB__", &subprotocol)
}

pub fn build_launcher(release: &str, events: &[Message], composers: &[Message]) -> String {
    build_launcher_with(release, events, composers, DEFAULT_CAPABILITIES)
}

pub fn protocol_fixture(release: &str, events: &[Message], composers: &[Message]) -> ProtocolFile {
    ProtocolFile {
        format: FORMAT,
        release: Release::parse(release).expect("release"),
        handshake: Handshake {
            subprotocol: SUBPROTOCOL.to_string(),
            client_type: TYPE.to_string(),
            capabilities: DEFAULT_CAPABILITIES.iter().map(|value| (*value).to_string()).collect(),
            rsa_modulus: key(),
        },
        incoming: events.iter().map(|entry| (short_name(entry.name), entry.id)).collect::<BTreeMap<_, _>>(),
        outgoing: composers.iter().map(|entry| (short_name(entry.name), entry.id)).collect::<BTreeMap<_, _>>(),
    }
}

pub fn temp_dir(prefix: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("{prefix}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

pub struct FakeHttp {
    responses: HashMap<String, Result<Vec<u8>, HttpError>>,
    calls: RefCell<Vec<String>>,
}

impl FakeHttp {
    pub fn new() -> Self {
        Self { responses: HashMap::new(), calls: RefCell::new(Vec::new()) }
    }

    pub fn json(mut self, url: &str, value: serde_json::Value) -> Self {
        self.responses.insert(url.to_string(), Ok(serde_json::to_vec(&value).expect("JSON")));
        self
    }

    pub fn error(mut self, url: &str) -> Self {
        self.responses.insert(url.to_string(), Err(HttpError::Request { url: url.to_string(), reason: "offline".into() }));
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl Fetcher for FakeHttp {
    fn get(&self, url: &str) -> Result<Vec<u8>, HttpError> {
        self.calls.borrow_mut().push(url.to_string());
        match self.responses.get(url).cloned() {
            Some(response) => response,
            None => Err(HttpError::Request { url: url.to_string(), reason: "unexpected request".into() }),
        }
    }
}
