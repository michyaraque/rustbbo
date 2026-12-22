use std::time::Duration;

use crate::exchange::RequestError;

const MAX_BODY: u64 = 64 << 20;
const TIMEOUT: Duration = Duration::from_secs(60);
const KEPT_CONNECTIONS: usize = 32;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0 Safari/537.36";

#[derive(Debug, Clone)]
pub struct Client {
    agent: ureq::Agent,
}

fn failure(error: ureq::Error) -> RequestError {
    match error {
        ureq::Error::StatusCode(status) => RequestError::Status(status),
        other => RequestError::Transport(other.to_string()),
    }
}

fn body(mut response: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, RequestError> {
    response.body_mut().with_config().limit(MAX_BODY).read_to_vec().map_err(failure)
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .user_agent(USER_AGENT)
            .max_idle_connections(KEPT_CONNECTIONS)
            .max_idle_connections_per_host(KEPT_CONNECTIONS)
            .build()
            .new_agent();
        Self { agent }
    }

    pub async fn get(&self, url: &str) -> Result<Vec<u8>, RequestError> {
        body(self.agent.get(url).call().map_err(failure)?)
    }

    pub async fn post_json(&self, url: &str, json: &str) -> Result<Vec<u8>, RequestError> {
        body(self.agent.post(url).header("Content-Type", "application/json").send(json).map_err(failure)?)
    }
}
