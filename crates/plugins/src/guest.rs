//! The way from the plugin to the client.
#![allow(unsafe_code)]

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::wire;

#[doc(hidden)]
pub trait Gate {
    #[cfg(target_family = "wasm")]
    fn cross(call: &[u8]) -> usize;
}

#[cfg(target_family = "wasm")]
#[doc(hidden)]
pub fn request<G: Gate, C: Serialize, R: DeserializeOwned>(call: &C) -> R {
    #[link(wasm_import_module = "client")]
    unsafe extern "C" {
        #[link_name = "reply"]
        fn take_reply(into: *mut u8);
    }
    let mut reply = vec![0; G::cross(&wire::encode(call))];
    if !reply.is_empty() {
        // SAFETY: the client writes the reply it has just announced, whose length is the one of the buffer.
        unsafe { take_reply(reply.as_mut_ptr()) };
    }
    wire::decode(&reply).expect("the client answers what was asked")
}

/// What cannot be answered breaks the test on the line of the plugin that asked for it.
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
#[track_caller]
pub fn request<G: Gate, C: Serialize, R: DeserializeOwned>(call: &C) -> R {
    let reply = native::CLIENT.with_borrow_mut(|client| {
        let client = client.as_mut().expect("this asks the client something: make one first with `Client::with(…)`");
        client(wire::decode(&wire::encode(call)).expect("a call is read as it was written"))
    });
    let reply = match reply {
        Ok(reply) => reply,
        Err(why) => panic!("{why}"),
    };
    wire::decode(&reply).expect("the client answers what was asked")
}

/// Runs a plugin outside of the client, for its tests.
#[cfg(not(target_family = "wasm"))]
pub mod native {
    use std::cell::RefCell;

    use crate::api::Call;

    /// The answer of a call, or why there is none.
    pub type Reply = Result<Vec<u8>, String>;
    type Client = Box<dyn FnMut(Call) -> Reply>;

    thread_local! {
        pub(super) static CLIENT: RefCell<Option<Client>> = const { RefCell::new(None) };
    }

    /// Leaves somebody who answers what the plugin asks from now on, in this thread.
    pub fn answer_with(client: impl FnMut(Call) -> Reply + 'static) {
        CLIENT.set(Some(Box::new(client)));
    }

    pub fn with_client<R>(mut client: impl FnMut(Call) -> Vec<u8> + 'static, run: impl FnOnce() -> R) -> R {
        answer_with(move |call| Ok(client(call)));
        let result = run();
        CLIENT.set(None);
        result
    }
}

/// Tells the client why the plugin breaks, before it does.
#[cfg(target_family = "wasm")]
#[doc(hidden)]
pub fn explain_panics() {
    #[link(wasm_import_module = "client")]
    unsafe extern "C" {
        #[link_name = "broken"]
        fn explain(text: *const u8, length: usize);
    }
    std::panic::set_hook(Box::new(|panic| {
        let text = panic.to_string();
        // SAFETY: the client only reads the bytes of the text.
        unsafe { explain(text.as_ptr(), text.len()) };
    }));
}

/// The memory where the client leaves each message and finds the answer.
#[doc(hidden)]
#[derive(Default)]
pub struct Mailbox(Vec<u8>);

impl Mailbox {
    pub fn reserve(&mut self, length: usize) -> *mut u8 {
        self.0.clear();
        self.0.resize(length, 0);
        self.0.as_mut_ptr()
    }

    pub fn received(&self) -> &[u8] {
        &self.0
    }

    pub fn answer(&mut self, bytes: Vec<u8>) -> u64 {
        self.0 = bytes;
        ((self.0.as_ptr() as u64) << 32) | self.0.len() as u64
    }
}
