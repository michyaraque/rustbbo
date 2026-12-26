use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, Headers, ReferrerPolicy, RequestCredentials, RequestInit, RequestRedirect, Response};

use super::local;
use crate::exchange::{Method, Request, RequestError};

const TIMEOUT_MS: u32 = 60_000;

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

#[derive(Debug, Clone, Default)]
pub struct Stranger;

impl Stranger {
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
