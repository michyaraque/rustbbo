use std::io::Read;
use std::time::Duration;

use ureq::http::header::LOCATION;

use crate::imp::trust;
use crate::update::{Progress, Reach, TransferError};

const USER_AGENT: &str = "client-updater";
const CONNECT: Duration = Duration::from_secs(15);
const ANSWER: Duration = Duration::from_secs(30);
const LONGEST: Duration = Duration::from_secs(30 * 60);
const MOST_REDIRECTS: usize = 4;
const CHUNK: usize = 32 * 1024;

#[derive(Debug, Clone)]
pub struct Transfer {
    agent: ureq::Agent,
    reach: Reach,
}

fn failure(error: ureq::Error) -> TransferError {
    match error {
        ureq::Error::StatusCode(status) => TransferError::Status(status),
        other => TransferError::Transport(other.to_string()),
    }
}

impl Transfer {
    pub fn new(reach: Reach) -> Self {
        let agent = trust::agent()
            .https_only(matches!(reach, Reach::Hosts(_)))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent(USER_AGENT)
            .accept_encoding("identity")
            .timeout_connect(Some(CONNECT))
            .timeout_recv_response(Some(ANSWER))
            .timeout_per_read(Some(ANSWER))
            .timeout_recv_body(Some(LONGEST))
            .build()
            .new_agent();
        Self { agent, reach }
    }

    fn open(&self, url: &str) -> Result<ureq::http::Response<ureq::Body>, TransferError> {
        let mut url = url.to_string();
        for _ in 0..=MOST_REDIRECTS {
            if !self.reach.allows(&url) {
                return Err(TransferError::Forbidden);
            }
            let response = self.agent.get(&url).call().map_err(failure)?;
            if !response.status().is_redirection() {
                return Ok(response);
            }
            let target = response.headers().get(LOCATION).and_then(|value| value.to_str().ok());
            url = target.ok_or(TransferError::Status(response.status().as_u16()))?.to_string();
        }
        Err(TransferError::Redirects)
    }

    pub fn fetch(&self, url: &str, limit: usize, mut report: impl FnMut(usize) -> Progress) -> Result<Vec<u8>, TransferError> {
        let mut response = self.open(url)?;
        if response.body().content_length().is_some_and(|length| length > limit as u64) {
            return Err(TransferError::TooLarge { limit });
        }
        let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
        let mut bytes = Vec::new();
        let mut chunk = vec![0; CHUNK];
        loop {
            if report(bytes.len()) == Progress::Cancel {
                return Err(TransferError::Cancelled);
            }
            let read = reader.read(&mut chunk).map_err(|e| TransferError::Transport(e.to_string()))?;
            if read == 0 {
                return Ok(bytes);
            }
            if bytes.len() + read > limit {
                return Err(TransferError::TooLarge { limit });
            }
            bytes.extend_from_slice(&chunk[..read]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::TcpListener;

    use super::*;

    fn serve(answers: Vec<String>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("the port").to_string();
        let own = address.clone();
        std::thread::spawn(move || {
            for (answer, stream) in answers.into_iter().zip(listener.incoming()) {
                let mut stream = stream.expect("a visitor");
                let mut request = [0; 4096];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(answer.replace("{own}", &own).as_bytes());
            }
        });
        format!("http://{address}/file")
    }

    #[test]
    fn updates_trust_the_certificates_of_the_system_like_the_rest_of_the_client() {
        let transfer = Transfer::new(Reach::Hosts(&[]));
        assert!(matches!(transfer.agent.config().tls_config().root_certs(), ureq::tls::RootCerts::Specific(_)));
    }

    fn answer(head: &str, body: &str) -> String {
        format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n{body}")
    }

    fn fetch(answers: Vec<String>, limit: usize) -> Result<Vec<u8>, TransferError> {
        Transfer::new(Reach::Loopback).fetch(&serve(answers), limit, |_| Progress::Continue)
    }

    #[test]
    fn a_file_arrives_whole_after_an_allowed_redirection() {
        let moved = answer("302 Found\r\nLocation: http://{own}/other\r\nContent-Length: 0", "");
        assert_eq!(fetch(vec![moved, answer("200 OK\r\nContent-Length: 5", "hello")], 5), Ok(b"hello".to_vec()));
    }

    #[test]
    fn a_redirection_to_another_host_is_refused() {
        let moved = answer("302 Found\r\nLocation: http://files.example.test/x\r\nContent-Length: 0", "");
        assert_eq!(fetch(vec![moved], 5), Err(TransferError::Forbidden));
    }

    #[test]
    fn endless_redirections_stop() {
        let moved = answer("302 Found\r\nLocation: http://{own}/again\r\nContent-Length: 0", "");
        assert_eq!(fetch(vec![moved; 8], 5), Err(TransferError::Redirects));
    }

    #[test]
    fn a_large_file_is_refused_with_and_without_its_length() {
        let limit = TransferError::TooLarge { limit: 4 };
        assert_eq!(fetch(vec![answer("200 OK\r\nContent-Length: 5", "hello")], 4), Err(limit.clone()));
        assert_eq!(fetch(vec![answer("200 OK", "hello")], 4), Err(limit));
    }

    #[test]
    fn a_cut_file_and_a_missing_one_are_errors() {
        assert!(matches!(fetch(vec![answer("200 OK\r\nContent-Length: 9", "hello")], 20), Err(TransferError::Transport(_))));
        assert_eq!(fetch(vec![answer("404 Not Found\r\nContent-Length: 0", "")], 20), Err(TransferError::Status(404)));
    }

    #[test]
    fn a_cancelled_download_gives_nothing() {
        let url = serve(vec![answer("200 OK\r\nContent-Length: 5", "hello")]);
        assert_eq!(Transfer::new(Reach::Loopback).fetch(&url, 9, |_| Progress::Cancel), Err(TransferError::Cancelled));
    }
}
