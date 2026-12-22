use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use tungstenite::handshake::server::{Request as Handshake, Response as Accepted};
use tungstenite::{Message, WebSocket};

use super::task;
use crate::exchange::{Method, Received, Request, Response};

const ANY_PORT: &str = "127.0.0.1:0";
const BLANK_LINE: usize = 2;

pub struct Listener {
    listener: TcpListener,
    subprotocol: String,
    url: String,
}

impl Listener {
    pub fn bind(subprotocol: &str) -> io::Result<Self> {
        let listener = TcpListener::bind(ANY_PORT)?;
        let url = format!("ws://{}/websocket", listener.local_addr()?);
        Ok(Self { listener, subprotocol: subprotocol.to_string(), url })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub async fn accept(&mut self) -> Option<Visitor> {
        let stream = self.listener.incoming().flatten().next()?;
        Some(Visitor { stream, subprotocol: self.subprotocol.clone() })
    }
}

pub struct Visitor {
    stream: TcpStream,
    subprotocol: String,
}

impl Visitor {
    pub fn greet(self, patience: Duration) -> Result<Peer, String> {
        let subprotocol = self.subprotocol.parse().map_err(|_| "subprotocol is not a header value")?;
        let accept = move |_: &Handshake, mut response: Accepted| {
            response.headers_mut().insert("Sec-WebSocket-Protocol", subprotocol);
            Ok(response)
        };
        let mut socket = tungstenite::accept_hdr(self.stream, accept).map_err(|e| e.to_string())?;
        socket.get_mut().set_read_timeout(Some(patience)).map_err(|e| e.to_string())?;
        Ok(Peer { socket })
    }
}

pub struct Peer {
    socket: WebSocket<TcpStream>,
}

fn timed_out(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted)
        || matches!(error.raw_os_error(), Some(995 | 997))
}

impl Peer {
    pub async fn receive(&mut self) -> Result<Received, String> {
        match self.socket.read() {
            Ok(Message::Binary(data)) => Ok(Received::Data(data.to_vec())),
            Ok(Message::Close(_)) => Ok(Received::Closed),
            Ok(_) => Ok(Received::Nothing),
            Err(tungstenite::Error::Io(e)) if timed_out(&e) => Ok(Received::Nothing),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.socket.send(Message::Binary(bytes.into())).map_err(|e| e.to_string())
    }
}

fn read_request(stream: &TcpStream) -> io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let (mut first, mut length) = (String::new(), 0);
    reader.read_line(&mut first)?;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? <= BLANK_LINE {
            break;
        }
        if let Some((_, value)) = header.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let mut words = first.split_whitespace();
    let method = if words.next() == Some("POST") { Method::Post } else { Method::Get };
    let path = words.next().unwrap_or_default().to_string();
    Ok(Request { method, path, body: String::from_utf8_lossy(&body).into_owned() })
}

fn write_response(mut stream: &TcpStream, response: &Response) -> io::Result<()> {
    let Response { status, kind, body } = response;
    write!(stream, "HTTP/1.1 {status} \r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
    stream.write_all(body)
}

pub fn serve(name: &'static str, answer: impl AsyncFn(Request) -> Response + Send + Sync + 'static) -> io::Result<String> {
    let listener = TcpListener::bind(ANY_PORT)?;
    let root = format!("http://{}", listener.local_addr()?);
    let answer = Arc::new(answer);
    task::spawn(name, async move || {
        for stream in listener.incoming().flatten() {
            let answer = answer.clone();
            task::spawn(name, async move || {
                let served = match read_request(&stream) {
                    Ok(request) => write_response(&stream, &answer(request).await),
                    Err(e) => Err(e),
                };
                if let Err(e) = served {
                    log::debug!("{name}: {e}");
                }
            });
        }
    });
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::RequestError;
    use crate::native::http::Client;

    #[test]
    fn a_local_service_answers_reads_posts_and_refusals() {
        let root = serve("test-service", async |request: Request| match (request.method, request.path.as_str()) {
            (Method::Get, "/hello") => Response::ok("text/plain", b"hi".to_vec()),
            (Method::Post, "/echo") => Response::ok("application/json", request.body.into_bytes()),
            _ => Response::refused(404),
        })
        .unwrap();
        let client = Client::new();
        task::block_on(async {
            assert_eq!(client.get(&format!("{root}/hello")).await, Ok(b"hi".to_vec()));
            assert_eq!(client.post_json(&format!("{root}/echo"), "[1,2]").await, Ok(b"[1,2]".to_vec()));
            assert_eq!(client.get(&format!("{root}/lost")).await, Err(RequestError::Status(404)));
        });
    }
}
