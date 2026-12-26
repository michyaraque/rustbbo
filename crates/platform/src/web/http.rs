use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, Headers, ReferrerPolicy, RequestCache, RequestCredentials, RequestInit, RequestRedirect, Response};

use super::local;
use crate::exchange::{Call, Method, Reply, Request, RequestError};
use crate::update::TransferError;

const TIMEOUT_MS: u32 = 60_000;
const LENGTH: &str = "content-length";

#[derive(Debug, Clone, Default)]
pub struct Client;

fn failure(error: JsValue) -> RequestError {
    RequestError::Transport(super::reason(&error))
}

async fn fetch(url: &str, init: &RequestInit) -> Result<Vec<u8>, RequestError> {
    let window = web_sys::window().ok_or_else(|| RequestError::Transport("no window".into()))?;
    init.set_signal(Some(&AbortSignal::timeout_with_u32(TIMEOUT_MS)));
    let response: Response = JsFuture::from(window.fetch_with_str_and_init(url, init)).await.map_err(failure)?.unchecked_into();
    if !response.ok() {
        return Err(RequestError::Status(response.status()));
    }
    let body = JsFuture::from(response.array_buffer().map_err(failure)?).await.map_err(failure)?;
    Ok(Uint8Array::new(body.unchecked_ref::<ArrayBuffer>()).to_vec())
}

fn lost(error: JsValue) -> TransferError {
    TransferError::Transport(super::reason(&error))
}

pub async fn transfer(url: &str, limit: usize, is_allowed: impl Fn(&str) -> bool) -> Result<Vec<u8>, TransferError> {
    let window = web_sys::window().ok_or_else(|| TransferError::Transport("no window".into()))?;
    let init = RequestInit::new();
    init.set_credentials(RequestCredentials::Omit);
    init.set_referrer_policy(ReferrerPolicy::NoReferrer);
    init.set_cache(RequestCache::NoStore);
    init.set_signal(Some(&AbortSignal::timeout_with_u32(TIMEOUT_MS)));
    let response: Response = JsFuture::from(window.fetch_with_str_and_init(url, &init)).await.map_err(lost)?.unchecked_into();
    if !is_allowed(&response.url()) {
        return Err(TransferError::Forbidden);
    }
    if !response.ok() {
        return Err(TransferError::Status(response.status()));
    }
    let length = response.headers().get(LENGTH).ok().flatten().and_then(|length| length.parse::<usize>().ok());
    if length.is_some_and(|length| length > limit) {
        return Err(TransferError::TooLarge { limit });
    }
    let body = JsFuture::from(response.array_buffer().map_err(lost)?).await.map_err(lost)?;
    let bytes = Uint8Array::new(body.unchecked_ref::<ArrayBuffer>());
    if bytes.length() as usize > limit { Err(TransferError::TooLarge { limit }) } else { Ok(bytes.to_vec()) }
}

#[derive(Debug, Clone, Default)]
pub struct Stranger {}

impl Stranger {
    pub async fn request(&self, _call: &Call, _largest: u64) -> Result<Reply, RequestError> {
        Err(RequestError::Transport("plugins cannot make requests in the page".into()))
    }

    pub async fn ask(&self, url: &str, json: Option<&str>, largest: u64) -> Result<Vec<u8>, RequestError> {
        let init = RequestInit::new();
        init.set_credentials(RequestCredentials::Omit);
        init.set_redirect(RequestRedirect::Error);
        init.set_referrer_policy(ReferrerPolicy::NoReferrer);
        if let Some(json) = json {
            let headers = Headers::new().map_err(failure)?;
            headers.set("Content-Type", "application/json").map_err(failure)?;
            init.set_method("POST");
            init.set_headers(&headers);
            init.set_body(&JsValue::from_str(json));
        }
        let body = fetch(url, &init).await?;
        if body.len() as u64 > largest { Err(RequestError::Transport("it is too large".into())) } else { Ok(body) }
    }
}

async fn ask(url: &str, method: Method, json: &str) -> Option<Result<Vec<u8>, RequestError>> {
    let (service, path) = local::service(url)?;
    let response = service.answer(Request { method, path, body: json.to_string() }).await;
    Some(if response.status == 200 { Ok(response.body) } else { Err(RequestError::Status(response.status)) })
}

impl Client {
    pub fn new() -> Self {
        Self
    }

    pub async fn get(&self, url: &str) -> Result<Vec<u8>, RequestError> {
        if let Some(answered) = ask(url, Method::Get, "").await {
            return answered;
        }
        let init = RequestInit::new();
        init.set_credentials(RequestCredentials::Omit);
        init.set_referrer_policy(ReferrerPolicy::NoReferrer);
        fetch(url, &init).await
    }

    pub async fn post_json(&self, url: &str, json: &str) -> Result<Vec<u8>, RequestError> {
        if let Some(answered) = ask(url, Method::Post, json).await {
            return answered;
        }
        let headers = Headers::new().map_err(failure)?;
        headers.set("Content-Type", "application/json").map_err(failure)?;
        let init = RequestInit::new();
        init.set_credentials(RequestCredentials::Omit);
        init.set_referrer_policy(ReferrerPolicy::NoReferrer);
        init.set_method("POST");
        init.set_headers(&headers);
        init.set_body(&JsValue::from_str(json));
        fetch(url, &init).await
    }
}
