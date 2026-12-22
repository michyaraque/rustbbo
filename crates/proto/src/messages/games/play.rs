use super::Trajectory;
use crate::messages::Outgoing;
use crate::wire::Writer;

int_message!(SetMoveTarget(x, y, turn, subturn) = "Game2SetUserMoveTarget");
int_message!(MakeSnowball(turn, subturn) = "Game2MakeSnowball");
int_message!(RequestFullStatusUpdate(reason) = "Game2RequestFullStatusUpdate");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrowSnowballAtHuman {
    pub human: i32,
    pub trajectory: Trajectory,
    pub turn: i32,
    pub subturn: i32,
}

impl Outgoing for ThrowSnowballAtHuman {
    const NAME: &'static str = "Game2ThrowSnowballAtHuman";
    fn write(&self, w: &mut Writer) {
        w.int(self.human).int(self.trajectory.0).int(self.turn).int(self.subturn);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrowSnowballAtPosition {
    pub x: i32,
    pub y: i32,
    pub trajectory: Trajectory,
    pub turn: i32,
    pub subturn: i32,
}

impl Outgoing for ThrowSnowballAtPosition {
    const NAME: &'static str = "Game2ThrowSnowballAtPosition";
    fn write(&self, w: &mut Writer) {
        w.int(self.x).int(self.y).int(self.trajectory.0).int(self.turn).int(self.subturn);
    }
}
