//! What runs a plugin. `#[plugin]` writes all of it.

use crate::actions::{Action, Argument, Arguments, Halt, Missing, Offer};
use crate::drawing::Drawing;
use crate::events::{EventKind, Packed, SettingsChanged};
use crate::later::{self, Waiting};
use crate::message::{Description, Input, Output};
use crate::overlay::Overlay;
use crate::packets::PacketName;
use crate::settings::Saved;
use crate::tools::{self, Told, ToolGiven, ToolSpec};
use crate::ui::{Memory, Touch, Ui};
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
use crate::wire;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::thread::LocalKey;

/// A struct with settings, events and actions: the whole plugin, or what `#[part]` marks inside of it.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` is neither a plugin nor a part of one",
    label = "write `#[plugin]` over its struct, or `#[part]` when it is a part",
    note = "without it the client never knows about its events and actions"
)]
pub trait Part: Default + 'static {
    /// The names its settings are saved under, now and in the versions before.
    const SAVED: &'static [&'static str];

    fn waiting() -> &'static LocalKey<RefCell<Waiting<Self>>>;
    fn wake(&mut self, number: u32) -> bool;
    fn save(&self, saved: &mut Saved);
    fn restore(&mut self, saved: &Saved);
    fn heard(&self) -> Vec<EventKind>;
    fn packets(&self) -> Vec<PacketName>;
    fn hear(&mut self, event: &mut Packed);
    fn count(&self) -> usize;
    fn actions(&self) -> Vec<Action>;
    fn run(&mut self, action: usize, given: &mut Arguments) -> Result<(), Halt>;
    fn view(&mut self, action: usize, given: &mut Arguments, ui: &mut Ui) -> Result<(), Missing>;
    fn overlay(&mut self, action: usize, over: &mut Overlay);
    fn offer(&mut self, action: usize, place: usize, given: &mut Arguments) -> Result<Offer, Missing>;
    fn tools(&self) -> Vec<ToolSpec>;
    fn use_tool(&mut self, name: &str, given: &ToolGiven) -> Option<Told>;
    fn shared_tools(&self) -> Vec<ToolSpec> {
        Vec::new()
    }
    fn use_shared_tool(&mut self, name: &str, given: &ToolGiven) -> Option<Told> {
        let _ = (name, given);
        None
    }
}

/// The struct with `#[plugin]`.
#[doc(hidden)]
pub trait Program: Part {}

/// Says which plugin or part a timer runs on. When there is only one in the program the compiler finds it alone, so the author does
/// not have to write its type.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{P}` is neither a plugin nor a part of one",
    label = "a timer runs on the struct with `#[plugin]` or with `#[part]`"
)]
pub trait Owns<P> {}

/// What a plugin and its parts want, without repeating it.
#[doc(hidden)]
pub fn together<T: Copy + PartialEq, const PARTS: usize>(own: &[T], parts: [Vec<T>; PARTS]) -> Vec<T> {
    let mut all = own.to_vec();
    for wanted in parts.into_iter().flatten() {
        if !all.contains(&wanted) {
            all.push(wanted);
        }
    }
    all
}

#[doc(hidden)]
#[derive(Default)]
pub struct Runtime<P> {
    plugin: P,
    views: BTreeMap<u32, Memory>,
    /// The settings the last time `settings_changed` ran. Nothing until the client says it the first time, which it only
    /// does to a plugin that listens to it.
    applied: Option<Saved>,
}

impl<P: Program> Runtime<P> {
    #[cfg(any(not(target_family = "wasm"), feature = "host"))]
    pub(crate) fn of(plugin: P) -> Self {
        tools::know(plugin.tools());
        Self { plugin, views: BTreeMap::new(), applied: None }
    }

    #[cfg(any(not(target_family = "wasm"), feature = "host"))]
    pub(crate) fn plugin(&self) -> &P {
        &self.plugin
    }

    /// The same, with the events opened: for tests.
    #[cfg(any(not(target_family = "wasm"), feature = "host"))]
    pub fn answer(&mut self, input: Input) -> Output {
        let packed = wire::decode(&wire::encode(&input)).expect("a message is read as it was written");
        wire::decode(&wire::encode(&self.reply(packed))).expect("a message is read as it was written")
    }

    fn settings(&self) -> Saved {
        let mut saved = Saved::default();
        self.plugin.save(&mut saved);
        saved
    }

    /// Runs `settings_changed` when a setting is not as it was.
    fn settle(&mut self) {
        if self.applied.as_ref().is_some_and(|applied| *applied != self.settings()) {
            self.plugin.hear(&mut Packed::new(EventKind::SettingsChanged, &SettingsChanged {}));
            self.applied = Some(self.settings());
        }
    }

    pub fn reply(&mut self, input: Input<Packed>) -> Output<Packed> {
        if let Input::View { action, given, touch: touch @ Some(_) } = input {
            self.draw(action, &given, touch);
            self.settle();
            return self.draw(action, &given, None);
        }
        let is_first = matches!(&input, Input::Hear(event) if event.kind() == EventKind::SettingsChanged);
        let output = self.handle(input);
        if is_first {
            self.applied = Some(self.settings());
        } else {
            self.settle();
        }
        output
    }

    fn draw(&mut self, action: u32, given: &Argument, touch: Option<Touch>) -> Output<Packed> {
        let Self { plugin, views, .. } = self;
        let mut missing = None;
        let is_touched = touch.is_some();
        let draw = || {
            Ui::draw(views.entry(action).or_default(), touch, |ui| {
                missing = plugin.view(action as usize, &mut Arguments::new(given.clone()), ui).err();
            })
        };
        let widgets = if is_touched { draw() } else { Drawing::Window.run(draw) };
        missing.map_or(Output::View(widgets), Output::Missing)
    }

    fn handle(&mut self, input: Input<Packed>) -> Output<Packed> {
        let plugin = &mut self.plugin;
        match input {
            Input::Describe => {
                let (heard, packets, actions) = (plugin.heard(), plugin.packets(), plugin.actions());
                let shared_tools = plugin.shared_tools();
                let description = Description { heard, packets, actions };
                if shared_tools.is_empty() { Output::Description(description) } else { Output::Tools(description, shared_tools) }
            }
            Input::Start { settings } => {
                tools::know(plugin.tools());
                if let Some(settings) = settings {
                    plugin.restore(&Saved::read(&settings));
                }
                Output::Done
            }
            Input::Hear(mut event) => {
                plugin.hear(&mut event);
                if event.kind().can_be_changed() { Output::Heard(event) } else { Output::Done }
            }
            Input::Wake { number } => {
                if !plugin.wake(number) {
                    later::tick(number);
                }
                Output::Done
            }
            Input::Act { action, given, replies } => match plugin.run(action as usize, &mut Arguments::with(given, replies)) {
                Ok(()) => Output::Done,
                Err(Halt::Missing(missing)) => Output::Missing(missing),
                Err(Halt::Unanswered) => Output::Unanswered,
                Err(Halt::Unconfirmed) => Output::Unconfirmed,
            },
            Input::View { action, given, touch } => self.draw(action, &given, touch),
            Input::Overlay { action } => {
                let mut over = Overlay::default();
                Drawing::Overlay.run(|| plugin.overlay(action as usize, &mut over));
                Output::Overlay(over.into_marks())
            }
            Input::Offer { action, place, given } => {
                let offer = Drawing::Condition.run(|| plugin.offer(action as usize, place as usize, &mut Arguments::new(given)));
                offer.map_or_else(Output::Missing, Output::Offer)
            }
            Input::Save => Output::Saved(self.settings().write()),
            Input::Tool { name, given } => Output::Told(use_tool(plugin, &name, &given)),
            Input::StopTool => {
                tools::stop_ready();
                Output::Done
            }
        }
    }
}

fn use_tool<P: Program>(plugin: &mut P, name: &str, given: &str) -> Told {
    let given = match ToolGiven::read(given) {
        Ok(given) => given,
        Err(why) => return Told::Wrong(why),
    };
    let told = plugin.use_tool(name, &given).or_else(|| tools::run_ready(name, &given));
    told.unwrap_or_else(|| Told::Wrong(format!("there is no tool called {name}")))
}

/// Finds out whether a plugin has events and actions: the first trait that fits answers.
#[doc(hidden)]
pub mod probe {
    use std::marker::PhantomData;

    use crate::actions::{Action, Arguments, Halt, Missing, Offer, OnlyOneActionsForEachStruct as Acts};
    use crate::events::{EventKind, OnlyOneEventsForEachStruct as Listens, Packed};
    use crate::overlay::Overlay;
    use crate::packets::PacketName;
    use crate::tools::{Told, Tool, ToolGiven, ToolSpec};
    use crate::ui::Ui;

    pub struct Probe<P>(PhantomData<P>);

    impl<P> Probe<P> {
        pub const NEW: Self = Self(PhantomData);
    }

    pub struct Handle<'a, P>(pub &'a mut P);

    pub trait SomeEvents {
        fn heard(&self) -> &'static [EventKind];
        fn packets(&self) -> &'static [PacketName];
    }

    impl<P: Listens> SomeEvents for Probe<P> {
        fn heard(&self) -> &'static [EventKind] {
            P::HEARD
        }

        fn packets(&self) -> &'static [PacketName] {
            P::PACKETS
        }
    }

    pub trait NoEvents {
        fn heard(&self) -> &'static [EventKind] {
            &[]
        }

        fn packets(&self) -> &'static [PacketName] {
            &[]
        }
    }

    impl<P> NoEvents for &Probe<P> {}

    pub trait SomeActions {
        fn actions(&self) -> &'static [Action];
        fn tools(&self) -> Vec<ToolSpec>;
        fn shared_tools(&self) -> Vec<ToolSpec>;
    }

    impl<P: Acts> SomeActions for Probe<P> {
        fn actions(&self) -> &'static [Action] {
            P::ACTIONS
        }

        fn tools(&self) -> Vec<ToolSpec> {
            P::TOOLS.iter().map(Tool::spec).collect()
        }

        fn shared_tools(&self) -> Vec<ToolSpec> {
            P::SHARED_TOOLS.iter().map(Tool::spec).collect()
        }
    }

    pub trait NoActions {
        fn actions(&self) -> &'static [Action] {
            &[]
        }

        fn tools(&self) -> Vec<ToolSpec> {
            Vec::new()
        }

        fn shared_tools(&self) -> Vec<ToolSpec> {
            Vec::new()
        }
    }

    impl<P> NoActions for &Probe<P> {}

    pub trait Hears {
        fn hear(&mut self, event: &mut Packed);
    }

    impl<P: Listens> Hears for Handle<'_, P> {
        fn hear(&mut self, event: &mut Packed) {
            Listens::hear(self.0, event);
        }
    }

    pub trait IsDeaf {
        fn hear(&mut self, _: &mut Packed) {}
    }

    impl<P> IsDeaf for &mut Handle<'_, P> {}

    pub trait Runs {
        fn run(&mut self, action: usize, given: &mut Arguments) -> Result<(), Halt>;
        fn view(&mut self, action: usize, given: &mut Arguments, ui: &mut Ui) -> Result<(), Missing>;
        fn overlay(&mut self, action: usize, over: &mut Overlay);
        fn offer(&mut self, action: usize, place: usize, given: &mut Arguments) -> Result<Offer, Missing>;
        fn use_tool(&mut self, name: &str, given: &ToolGiven) -> Option<Told>;
        fn use_shared_tool(&mut self, name: &str, given: &ToolGiven) -> Option<Told>;
    }

    impl<P: Acts> Runs for Handle<'_, P> {
        fn run(&mut self, action: usize, given: &mut Arguments) -> Result<(), Halt> {
            Acts::run(self.0, action, given)
        }

        fn view(&mut self, action: usize, given: &mut Arguments, ui: &mut Ui) -> Result<(), Missing> {
            Acts::view(self.0, action, given, ui)
        }

        fn overlay(&mut self, action: usize, over: &mut Overlay) {
            Acts::overlay(self.0, action, over);
        }

        fn offer(&mut self, action: usize, place: usize, given: &mut Arguments) -> Result<Offer, Missing> {
            Acts::offer(self.0, action, place, given)
        }

        fn use_tool(&mut self, name: &str, given: &ToolGiven) -> Option<Told> {
            Tool::run_one(P::TOOLS, self.0, name, given)
        }

        fn use_shared_tool(&mut self, name: &str, given: &ToolGiven) -> Option<Told> {
            Tool::run_one(P::SHARED_TOOLS, self.0, name, given)
        }
    }

    pub trait IsStill {
        fn run(&mut self, _: usize, _: &mut Arguments) -> Result<(), Halt> {
            Ok(())
        }

        fn view(&mut self, _: usize, _: &mut Arguments, _: &mut Ui) -> Result<(), Missing> {
            Ok(())
        }

        fn overlay(&mut self, _: usize, _: &mut Overlay) {}

        fn offer(&mut self, _: usize, _: usize, _: &mut Arguments) -> Result<Offer, Missing> {
            Ok(Offer::default())
        }

        fn use_tool(&mut self, _: &str, _: &ToolGiven) -> Option<Told> {
            None
        }

        fn use_shared_tool(&mut self, _: &str, _: &ToolGiven) -> Option<Told> {
            None
        }
    }

    impl<P> IsStill for &mut Handle<'_, P> {}
}

#[doc(hidden)]
#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        #[cfg(not(target_family = "wasm"))]
        const _: fn() -> $plugin = <$plugin as ::core::default::Default>::default;

        #[cfg(target_family = "wasm")]
        const _: () = {
            use ::std::cell::RefCell;

            ::std::thread_local! {
                static RUNTIME: RefCell<$crate::program::Runtime<$plugin>> = RefCell::default();
                static MAILBOX: RefCell<$crate::guest::Mailbox> = RefCell::default();
            }

            #[used]
            #[unsafe(link_section = "plugin-api")]
            static API: [u8; 8] = $crate::API_STAMP;

            #[unsafe(no_mangle)]
            extern "C" fn reserve(length: usize) -> *mut u8 {
                MAILBOX.with_borrow_mut(|mailbox| mailbox.reserve(length))
            }

            #[unsafe(no_mangle)]
            extern "C" fn dispatch() -> u64 {
                static EXPLAINED: ::std::sync::Once = ::std::sync::Once::new();
                EXPLAINED.call_once($crate::guest::explain_panics);
                let input = MAILBOX.with_borrow(|mailbox| $crate::wire::decode(mailbox.received()));
                let input = input.expect("the client writes what the plugin reads");
                let output = RUNTIME.with_borrow_mut(|runtime| runtime.reply(input));
                MAILBOX.with_borrow_mut(|mailbox| mailbox.answer($crate::wire::encode(&output)))
            }
        };
    };
}
