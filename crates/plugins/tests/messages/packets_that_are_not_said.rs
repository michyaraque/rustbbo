use plugins::prelude::*;

#[plugin]
struct Case;

#[events]
impl Events for Case {
    fn packet_in(&mut self, packet: &mut PacketIn) { //~ say which ones you want over it
        packet.cancel();
    }
}

fn main() {}
