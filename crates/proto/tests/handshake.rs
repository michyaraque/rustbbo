use std::sync::Arc;

use num_bigint::BigUint;
use proto::crypto::{Random, Rc4, hex_decode, hex_encode};
use proto::protocol::Protocol;
use proto::session::{Credentials, Notice, Session, State};
use proto::wire::{Deframer, Frame, Writer};

const N: &str = "9A91DA9D66C8A8898A2FFD0D26F1661275C7C3346B344D472D27DF9502755EF9DE8D4850CD9DDCABF25A3D2BCA9266BEE177F2407A24CDB4D836F12DD153B2433C20731397D7D395D191D07E75E35E7D9DCDC366A3BCDF105511737F3FE0EE9602304E0FDE4E67FEA49126A53A3D4159E6803FF38936AF874386663C36AC750B";
const D: &str = "A7961C012CBFC27BDD67CA65C823531810BB55DA2FA1B567C67DC4DC3A9E272BA3306B87B067C82A65C9912939A921DD3378691F9F4EE7F97BB3962AA71AA7DAAE9BE80CF32EDACF047453930AEA8D378B4FD89D6ECBB45F920196FF35C864140DE304F617468D27C576E3511CD07DEF2029F8ED059CF0D171CF42DDB4A19C9";
const PRIME: &str = "115792089237316195423570985008687907853269984665640564039457584007913129639747";

struct Counter(u8);
impl Random for Counter {
    fn fill(&mut self, buf: &mut [u8]) {
        for b in buf {
            self.0 = self.0.wrapping_mul(73).wrapping_add(41);
            *b = self.0;
        }
    }
}

struct Server {
    n: BigUint,
    d: BigUint,
    private: BigUint,
}

impl Server {
    fn block(&self) -> usize {
        self.n.bits().div_ceil(8) as usize
    }

    fn sign(&self, msg: &[u8]) -> String {
        let k = self.block();
        let mut m = vec![0u8, 1];
        m.extend(std::iter::repeat_n(0xff, k - 3 - msg.len()));
        m.push(0);
        m.extend_from_slice(msg);
        let c = BigUint::from_bytes_be(&m).modpow(&self.d, &self.n).to_bytes_be();
        let mut out = vec![0u8; k - c.len()];
        out.extend(c);
        hex_encode(&out)
    }

    fn decrypt(&self, hex: &str) -> Vec<u8> {
        let m = BigUint::from_bytes_be(&hex_decode(hex).unwrap()).modpow(&self.d, &self.n).to_bytes_be();
        assert_eq!(m[0], 2);
        let zero = m.iter().position(|&b| b == 0).unwrap();
        m[zero + 1..].to_vec()
    }
}

fn frame(id: u16, body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, id);
    body(&mut w);
    w.finish();
    out
}

fn read_plain(bytes: &[u8]) -> Frame {
    let mut d = Deframer::default();
    d.push(bytes);
    d.next_frame().unwrap().unwrap()
}

#[test]
fn full_handshake_with_rc4_both_ways() {
    let protocol = Protocol::from_json(&format!(
        r#"{{"format":1,"key":"{N}","hello":{{"release":"R","type":"FLASH34","capabilities":["cap"]}},
           "composers":{{"ClientHelloMessageComposer":4000,"InitDiffieHandshakeMessageComposer":2401,
             "CompleteDiffieHandshakeMessageComposer":3663,"VersionCheckMessageComposer":327,"UniqueIDMessageComposer":1298,
             "SSOTicketMessageComposer":3426,"PongMessageComposer":522,"InfoRetrieveMessageComposer":1671,
             "EventLogMessageComposer":37,"GetFurnitureAliasesMessageComposer":1627,"MoveAvatarMessageComposer":878}},
           "events":{{"InitDiffieHandshakeEvent":1941,"CompleteDiffieHandshakeEvent":627,"AuthenticationOKMessageEvent":1591,
             "PingMessageEvent":2977,"UsersMessageEvent":3154}}}}"#
    ))
    .unwrap();
    let server = Server {
        n: BigUint::parse_bytes(N.as_bytes(), 16).unwrap(),
        d: BigUint::parse_bytes(D.as_bytes(), 16).unwrap(),
        private: BigUint::from(0x1234_5678_9abc_def0u64),
    };
    let mut rng = Counter(7);
    let credentials = Credentials {
        ticket: "T-1".into(),
        client_url: "https://images/client/".into(),
        variables_url: "https://www/gamedata/external_variables/abc".into(),
        ..Default::default()
    };
    let mut s = Session::new(Arc::new(protocol), credentials);
    s.open().unwrap();

    let hello = read_plain(&s.poll_transmit().unwrap());
    assert_eq!(hello.id, 4000);
    let mut r = hello.reader();
    assert_eq!(r.str().unwrap(), "R");
    assert_eq!(r.str().unwrap(), "FLASH34");
    assert_eq!((r.int().unwrap(), r.int().unwrap()), (8, 4));
    assert_eq!(r.remaining(), 0, "text capabilities are filtered out like the reference client");
    assert_eq!(read_plain(&s.poll_transmit().unwrap()).id, 2401);

    s.compose("MoveAvatar", |w| {
        w.int(1).int(2);
    })
    .unwrap();
    assert!(s.poll_transmit().is_none(), "held until authenticated");

    let p = BigUint::parse_bytes(PRIME.as_bytes(), 10).unwrap();
    let g = BigUint::from(5u32);
    let init = frame(1941, |w| {
        w.str(&server.sign(p.to_str_radix(10).as_bytes())).str(&server.sign(g.to_str_radix(10).as_bytes()));
    });
    s.receive(&init, &mut rng).unwrap();
    assert_eq!(s.state(), State::AwaitingServerKey);
    let complete = read_plain(&s.poll_transmit().unwrap());
    assert_eq!(complete.id, 3663);
    let client_public = BigUint::parse_bytes(&server.decrypt(&complete.reader().string().unwrap()), 10).unwrap();
    let shared = client_public.modpow(&server.private, &p).to_bytes_be();

    let server_public = g.modpow(&server.private, &p).to_str_radix(10);
    let mut reply = frame(627, |w| {
        w.str(&server.sign(server_public.as_bytes())).bool(true);
    });
    let ping = frame(2977, |_| {});
    let mut server_out = Rc4::new(&shared);
    let mut encrypted_ping = ping.clone();
    server_out.apply(&mut encrypted_ping);
    reply.extend_from_slice(&encrypted_ping[..3]);
    s.receive(&reply, &mut rng).unwrap();
    s.receive(&encrypted_ping[3..], &mut rng).unwrap();

    let mut client_out = Rc4::new(&shared);
    let mut ids = Vec::new();
    while let Some(mut bytes) = s.poll_transmit() {
        client_out.apply(&mut bytes);
        let f = read_plain(&bytes);
        if f.id == 3426 {
            assert_eq!(f.reader().str().unwrap(), "T-1");
        }
        if f.id == 327 {
            let mut r = f.reader();
            assert_eq!(r.int().unwrap(), 401);
            assert_eq!(r.str().unwrap(), "https://images/client/");
            assert_eq!(r.str().unwrap(), "https://www/gamedata/external_variables/abc");
        }
        ids.push(f.id);
    }
    assert_eq!(ids, vec![327, 1298, 3426, 522]);

    let mut ok = frame(1591, |w| {
        w.int(99).int(0).int(5);
    });
    server_out.apply(&mut ok);
    s.receive(&ok, &mut rng).unwrap();
    assert!(matches!(s.poll_notice(), Some(Notice::Authenticated { account_id: 99 })));
    assert_eq!(s.state(), State::Ready);
    let mut ids = Vec::new();
    while let Some(mut bytes) = s.poll_transmit() {
        client_out.apply(&mut bytes);
        ids.push(read_plain(&bytes).id);
    }
    assert_eq!(ids, vec![1671, 37, 1627, 878]);
    assert_eq!(s.poll_incoming().unwrap().name, "AuthenticationOK");
}
