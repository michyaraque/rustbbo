use std::io::ErrorKind;
use std::net::TcpStream;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, TryRecvError, unbounded};
use tungstenite::client::ClientRequestBuilder;
use tungstenite::http::Uri;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

#[derive(Debug, Clone)]
pub struct Endpoint {
    pub url: String,
    pub subprotocol: String,
    pub origin: Option<String>,
}

#[derive(Debug)]
pub enum NetEvent {
    Opened,
    Data(Vec<u8>),
    Closed(String),
}

pub struct Transport {
    outgoing: Sender<Vec<u8>>,
    pub events: Receiver<NetEvent>,
}

impl Transport {
    pub fn connect(endpoint: Endpoint) -> Self {
        let (outgoing, out_rx) = unbounded::<Vec<u8>>();
        let (event_tx, events) = unbounded();
        std::thread::Builder::new()
            .name("net".into())
            .spawn(move || {
                let reason = match run(&endpoint, &out_rx, &event_tx) {
                    Ok(()) => "closed".to_string(),
                    Err(e) => e,
                };
                let _ = event_tx.send(NetEvent::Closed(reason));
            })
            .expect("spawn net thread");
        Self { outgoing, events }
    }

    pub fn send(&self, bytes: Vec<u8>) {
        let _ = self.outgoing.send(bytes);
    }
}

fn set_timeout(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>, timeout: Duration) {
    let stream = match socket.get_mut() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::Rustls(s) => s.get_mut(),
        _ => return,
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_nodelay(true);
}

fn run(endpoint: &Endpoint, out: &Receiver<Vec<u8>>, events: &Sender<NetEvent>) -> Result<(), String> {
    let uri: Uri = endpoint.url.parse().map_err(|e| format!("bad url: {e}"))?;
    let mut request = ClientRequestBuilder::new(uri).with_sub_protocol(endpoint.subprotocol.clone());
    if let Some(origin) = &endpoint.origin {
        request = request.with_header("Origin", origin.clone());
    }
    let (mut socket, response) = tungstenite::connect(request).map_err(|e| format!("connect: {e}"))?;
    let agreed = response.headers().get("sec-websocket-protocol").and_then(|v| v.to_str().ok());
    if agreed != Some(endpoint.subprotocol.as_str()) {
        let _ = socket.close(None);
        return Err("WebSocket subprotocol was not negotiated".into());
    }
    set_timeout(&mut socket, Duration::from_millis(8));
    events.send(NetEvent::Opened).map_err(|_| "client gone")?;
    loop {
        loop {
            match out.try_recv() {
                Ok(bytes) => socket.send(Message::Binary(bytes.into())).map_err(|e| format!("send: {e}"))?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    return Ok(());
                }
            }
        }
        match socket.read() {
            Ok(Message::Binary(data)) => events.send(NetEvent::Data(data.to_vec())).map_err(|_| "client gone")?,
            Ok(Message::Text(text)) => events.send(NetEvent::Data(text.as_bytes().to_vec())).map_err(|_| "client gone")?,
            Ok(Message::Close(frame)) => {
                return Err(frame.map_or("server closed".into(), |f| format!("server closed: {}", f.reason)));
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(format!("read: {e}")),
        }
    }
}
