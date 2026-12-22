use std::collections::hash_map::RandomState;
use std::fs::OpenOptions;
use std::hash::BuildHasher;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossbeam_channel::{Receiver, Sender, unbounded};

use crate::clock::Duration;

const PATIENCE: Duration = Duration::from_millis(800);
const LONGEST: u64 = 4096;
const ACCEPTED: &str = "accepted";

pub struct Mailbox {
    links: Receiver<String>,
    address: SocketAddr,
    file: PathBuf,
    note: String,
    closed: Arc<AtomicBool>,
}

fn folder() -> PathBuf {
    let private = cfg!(not(any(windows, target_os = "macos"))).then(|| std::env::var_os("XDG_RUNTIME_DIR")).flatten();
    private.filter(|folder| !folder.is_empty()).map_or_else(std::env::temp_dir, PathBuf::from)
}

fn file(name: &str) -> PathBuf {
    folder().join(name)
}

fn write_private(file: &Path, text: &str) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)?.write_all(text.as_bytes())
}

fn secret() -> String {
    let part = || {
        let state = RandomState::new();
        state.hash_one(std::process::id())
    };
    format!("{:016x}{:016x}", part(), part())
}

fn receive(stream: TcpStream, secret: &str) -> io::Result<Option<String>> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut lines = BufReader::new(Read::take(&stream, LONGEST)).lines();
    let (Some(shown), Some(link)) = (lines.next().transpose()?, lines.next().transpose()?) else { return Ok(None) };
    if shown != secret {
        return Ok(None);
    }
    writeln!(&stream, "{ACCEPTED}")?;
    Ok(Some(link))
}

fn listen(listener: &TcpListener, secret: &str, closed: &AtomicBool, links: &Sender<String>) {
    for stream in listener.incoming() {
        if closed.load(Ordering::Relaxed) {
            return;
        }
        let Ok(Some(link)) = stream.and_then(|stream| receive(stream, secret)) else { continue };
        if links.send(link).is_err() {
            return;
        }
    }
}

impl Mailbox {
    pub fn open(name: &str) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        let secret = secret();
        let note = format!("{}\n{secret}\n", address.port());
        let file = file(name);
        write_private(&file, &note)?;
        let closed = Arc::new(AtomicBool::new(false));
        let (sender, links) = unbounded();
        let ending = closed.clone();
        std::thread::Builder::new().name("deeplink".into()).spawn(move || listen(&listener, &secret, &ending, &sender))?;
        Ok(Self { links, address, file, note, closed })
    }

    pub fn take(&self) -> Option<String> {
        self.links.try_recv().ok()
    }
}

impl Drop for Mailbox {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect_timeout(&self.address, PATIENCE);
        if std::fs::read_to_string(&self.file).is_ok_and(|note| note == self.note) {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

fn hand_over(name: &str, link: &str) -> io::Result<bool> {
    let note = std::fs::read_to_string(file(name))?;
    let mut lines = note.lines();
    let (Some(port), Some(secret)) = (lines.next().and_then(|port| port.parse().ok()), lines.next()) else { return Ok(false) };
    let stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    write!(&stream, "{secret}\n{link}\n")?;
    let mut answer = String::new();
    BufReader::new(&stream).read_line(&mut answer)?;
    Ok(answer.trim_end() == ACCEPTED)
}

pub fn deliver(name: &str, link: &str) -> bool {
    !link.contains(['\r', '\n']) && hand_over(name, link).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(test: &str) -> String {
        format!("mailbox-test-{}-{test}", std::process::id())
    }

    #[test]
    fn a_link_reaches_the_waiting_program_until_it_closes() {
        let name = name("reaches");
        assert!(!deliver(&name, "sample://a"));
        let mailbox = Mailbox::open(&name).unwrap();
        assert!(deliver(&name, "sample://a?b=c"));
        assert_eq!(mailbox.links.recv_timeout(PATIENCE).as_deref(), Ok("sample://a?b=c"));
        assert!(!deliver(&name, "sample://a\nsample://b"));
        drop(mailbox);
        assert!(!deliver(&name, "sample://a") && !file(&name).exists());
    }

    #[test]
    fn a_stranger_without_the_secret_is_ignored() {
        let name = name("stranger");
        let mailbox = Mailbox::open(&name).unwrap();
        std::fs::write(file(&name), format!("{}\nguess\n", mailbox.address.port())).unwrap();
        assert!(!deliver(&name, "sample://a"));
        assert_eq!(mailbox.take(), None);
        let _ = std::fs::remove_file(file(&name));
    }

    #[test]
    fn the_newest_program_keeps_its_mailbox_when_an_older_one_closes() {
        let name = name("newest");
        let (older, newer) = (Mailbox::open(&name).unwrap(), Mailbox::open(&name).unwrap());
        drop(older);
        assert!(deliver(&name, "sample://a"));
        assert!(newer.links.recv_timeout(PATIENCE).is_ok());
    }
}
