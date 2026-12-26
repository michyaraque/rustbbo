use std::cell::RefCell;
use std::path::PathBuf;

use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Cache, Headers, Response, ResponseInit};

use crate::clock::{Duration, unix_millis};

const NAME: &str = "responses";
const STORED: &str = "x-stored";

thread_local! {
    static HANDLE: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone)]
pub struct ResponseCache;

async fn open() -> Result<Cache, JsValue> {
    if let Some(cache) = HANDLE.with(|cell| cell.borrow().clone()) {
        return Ok(cache);
    }
    let caches = web_sys::window().ok_or(JsValue::NULL)?.caches()?;
    let cache: Cache = JsFuture::from(caches.open(NAME)).await?.dyn_into()?;
    HANDLE.with(|cell| {
        *cell.borrow_mut() = Some(cache.clone());
    });
    Ok(cache)
}

fn fresh(response: &Response, keep: Duration) -> bool {
    let stored = response.headers().get(STORED).ok().flatten().and_then(|at| at.parse::<i64>().ok());
    let age = stored.map(|at| Duration::from_millis(unix_millis().saturating_sub(at).unsigned_abs()));
    keep == Duration::MAX || age.is_some_and(|age| age <= keep)
}

async fn find(url: &str, keep: Duration) -> Result<Option<Vec<u8>>, JsValue> {
    let found = JsFuture::from(open().await?.match_with_str(url)).await?;
    let Some(response) = found.dyn_ref::<Response>().filter(|response| fresh(response, keep)) else { return Ok(None) };
    let body: ArrayBuffer = JsFuture::from(response.array_buffer()?).await?.dyn_into()?;
    Ok(Some(Uint8Array::new(&body).to_vec()))
}

async fn store(url: &str, bytes: &[u8]) -> Result<(), JsValue> {
    let headers = Headers::new()?;
    headers.set(STORED, &unix_millis().to_string())?;
    let init = ResponseInit::new();
    init.set_headers(&headers);
    let body = Uint8Array::from(bytes);
    let response = Response::new_with_opt_js_u8_array_and_init(Some(&body), &init)?;
    JsFuture::from(open().await?.put_with_str(url, &response)).await?;
    Ok(())
}

impl ResponseCache {
    pub fn new(_root: impl Into<PathBuf>) -> Self {
        Self
    }

    pub async fn get(&self, url: &str, keep: Duration) -> Option<Vec<u8>> {
        find(url, keep).await.map_err(|e| log::debug!("cache read {url}: {}", super::reason(&e))).ok().flatten()
    }

    pub async fn put(&self, url: &str, bytes: &[u8]) {
        if let Err(e) = store(url, bytes).await {
            log::debug!("cache write {url}: {}", super::reason(&e));
        }
    }
}
