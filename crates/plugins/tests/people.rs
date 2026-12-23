use std::cell::RefCell;
use std::rc::Rc;

use plugins::api::Call;
use plugins::events::{Event, EventKind};
use plugins::guest::native::with_client;
use plugins::message::{Input, Output};
use plugins::permission::Permission;
use plugins::prelude::*;
use plugins::program::Runtime;
use plugins::wire;

#[plugin]
struct Host {
    looks: Vec<Look>,
}

#[events]
impl Events for Host {
    fn user_entered(&mut self, user: &User) {
        user.whisper("welcome");
        user.ask_profile();
        self.looks.push(user.look.clone());
    }

    fn profile(&mut self, profile: &Profile) {
        if !profile.is_friend {
            Users.ask_as_friend(profile.id, &profile.name);
        }
    }

    fn speak(&mut self, speech: &mut Speech) {
        if !speech.is_command() {
            speech.bubble = Bubble::Hearts;
        }
    }

    fn private_message(&mut self, message: &mut PrivateMessage) {
        message.answer("later");
        message.cancel();
    }
}

fn pip() -> User {
    User { index: 3, id: 7, name: "Pip".into(), look: Look::new("hd-180-1", Gender::Male), ..User::default() }
}

fn heard(events: Vec<Event>) -> (Vec<Output>, Vec<Call>) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let client = {
        let asked = Rc::clone(&asked);
        move |call: Call| {
            asked.borrow_mut().push(call);
            wire::encode(&())
        }
    };
    let outputs = with_client(client, || {
        let mut plugin = Runtime::<Host>::default();
        events.into_iter().map(|event| plugin.answer(Input::Hear(event))).collect()
    });
    (outputs, asked.take())
}

#[test]
fn a_question_is_answered_by_an_event() {
    let profile = Profile { id: 7, name: "Pip".into(), ..Profile::default() };
    let (_, asked) = heard(vec![Event::UserEntered(pip()), profile.into()]);
    let names: Vec<_> = asked.iter().map(|call| (call.area().name(), call.permission())).collect();
    let expected = [("Chat", Some(Permission::Speak)), ("Users", Some(Permission::Users)), ("Users", Some(Permission::Interact))];
    assert_eq!(names, expected);
}

#[test]
fn what_you_say_can_change_before_it_goes_out() {
    let speech = |text: &str| Event::from(Speech::new(text.into(), Voice::Say, String::new(), Bubble::Normal));
    let (outputs, _) = heard(vec![speech("hi"), speech(":sit")]);
    let bubble = |output: &Output| match output {
        Output::Heard(Event::Speak(speech)) => speech.bubble,
        other => panic!("{other:?}"),
    };
    let bubbles: Vec<_> = outputs.iter().map(bubble).collect();
    assert_eq!(bubbles, [Bubble::Hearts, Bubble::Normal]);
}

#[test]
fn private_messages_need_their_own_permission() {
    assert_eq!(EventKind::PrivateMessage.permission(), Some(Permission::Messages));
    assert_eq!((EventKind::UserEntered.permission(), EventKind::Notification.permission()), (Some(Permission::Users), None));
    let (outputs, asked) = heard(vec![Event::PrivateMessage(PrivateMessage::new(7, 7, "Pip".into(), "hi".into()))]);
    assert!(matches!(&outputs[..], [Output::Heard(event)] if event.is_cancelled()));
    assert_eq!(asked.len(), 1);
}
