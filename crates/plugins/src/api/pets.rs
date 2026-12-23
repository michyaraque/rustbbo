use crate::room::Pet;

choices! {
    /// Something a pet can be told to do. Each kind of pet learns some of them as its level grows.
    PetOrder {
        /// Do what it wants.
        Free,
        /// Sit down.
        Sit,
        /// Lie down.
        Down,
        /// Come to you.
        Here,
        /// Beg.
        Beg,
        /// Play dead.
        PlayDead,
        /// Stay where it is.
        Stay,
        /// Follow you.
        Follow,
        /// Stand up.
        Stand,
        /// Jump.
        Jump,
        /// Say something.
        Speak,
        /// Play.
        Play,
        /// Be quiet.
        Silent,
        /// Go to its nest.
        Nest,
        /// Drink.
        Drink,
        /// Follow you on your left.
        FollowLeft,
        /// Follow you on your right.
        FollowRight,
        /// Play football.
        PlayFootball,
        /// Come where you are.
        ComeHere,
        /// Bounce.
        Bounce,
        /// Lie flat.
        Flat,
        /// Dance.
        Dance,
        /// Spin round.
        Spin,
        /// Change the channel of the television.
        SwitchTv,
        /// Go forward.
        MoveForward,
        /// Turn to the left.
        TurnLeft,
        /// Turn to the right.
        TurnRight,
        /// Relax.
        Relax,
        /// Croak.
        Croak,
        /// Take a dip.
        Dip,
        /// Wave.
        Wave,
        /// Dance the mambo.
        Mambo,
        /// Jump high.
        HighJump,
        /// Dance like a chicken.
        ChickenDance,
        /// Jump three times.
        TripleJump,
        /// Spread its wings.
        SpreadWings,
        /// Breathe fire.
        BreatheFire,
        /// Hang.
        Hang,
        /// Light a torch.
        Torch,
        /// Swing.
        Swing,
        /// Roll over.
        Roll,
        /// Make a ring of fire.
        RingOfFire,
        /// Eat.
        Eat,
        /// Wag its tail.
        WagTail,
        /// Count.
        Count,
    }
}

/// The care and the orders of the pets of the room.
#[plugin_macros::calls(Pets)]
pub trait PetsHost {
    /// Asks how a pet of the room is. It arrives at the event `pet_care`. `pet.ask_care()` does the same.
    #[while_drawing]
    fn ask_care(&mut self, id: i32);

    /// Scratches a pet. You can only do it some times each day: `Me.about()` says how many are left. `pet.scratch()` does the
    /// same.
    #[needs(Interact)]
    fn scratch(&mut self, id: i32);

    /// Asks which orders a pet of the room knows. They arrive at the event `pet_orders`. `pet.ask_orders()` does the same.
    #[while_drawing]
    fn ask_orders(&mut self, id: i32);

    /// Tells a pet of the room to do something, which everybody reads in the chat. `pet.order(PetOrder::Sit)` does the same.
    #[needs(Speak)]
    fn order(&mut self, id: i32, order: PetOrder);
}

impl Pet {
    /// Asks how it is. It arrives at the event `pet_care`.
    #[track_caller]
    pub fn ask_care(&self) {
        Pets.ask_care(self.id);
    }

    /// Scratches it. You can only do it some times each day.
    #[track_caller]
    pub fn scratch(&self) {
        Pets.scratch(self.id);
    }

    /// Asks which orders it knows. They arrive at the event `pet_orders`.
    #[track_caller]
    pub fn ask_orders(&self) {
        Pets.ask_orders(self.id);
    }

    /// Tells it to do something, which everybody reads in the chat.
    #[track_caller]
    pub fn order(&self, order: PetOrder) {
        Pets.order(self.id, order);
    }
}
