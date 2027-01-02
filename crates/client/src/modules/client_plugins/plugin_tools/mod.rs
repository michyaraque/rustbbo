mod view;

use plugins::actions::{Action, Argument, Asks, Menu, Panel, Place};
use plugins::api::{PluginAction, PluginAnswer, PluginParameter, PluginPlace};
use plugins::room::{Furni as PluginFurni, FurniId};
use plugins::ui::{Touch, Widget};

use self::view::Control;
use super::Plugins;
use super::desk::Wish;
use super::desk::things::{bot_of, everybody, furni_of, pet_of};
use super::manager;
use super::people;
use super::running::Running;
use crate::engine::pick::Target;
use crate::host::{Ctx, State};

const PATIENCE: f64 = 20.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Run { plugin: String, action: String, words: String },
    Read { plugin: String, action: String, given: String },
    Touch { plugin: String, action: String, given: String, control: u32, change: String },
}

impl Call {
    fn plugin(&self) -> &str {
        match self {
            Self::Run { plugin, .. } | Self::Read { plugin, .. } | Self::Touch { plugin, .. } => plugin,
        }
    }
}

enum Phase {
    Queued,
    Waiting(Waiting),
    Ready(PluginAnswer),
}

enum Waiting {
    Run { plugin: String, baseline: usize },
    Read { plugin: String, action: usize, given: Argument, baseline: usize, last: String },
    Touch { plugin: String, action: usize, given: Argument, baseline: usize, last: String },
}

struct Request {
    caller: String,
    call: Call,
    chain: Vec<String>,
    made: f64,
    target: Option<String>,
    outputs: Vec<String>,
    phase: Phase,
    progress: String,
}

#[derive(Default)]
pub struct ToolBox {
    chain: Vec<String>,
    pub actions: Vec<PluginAction>,
    pub wants_shop: bool,
    requests: Vec<Request>,
    collecting: Option<(String, Vec<String>)>,
    blocked: Vec<String>,
}

impl ToolBox {
    pub fn call(&mut self, caller: &str, call: Call, now: f64) -> PluginAnswer {
        let needle = call.plugin().trim();
        if let Some(target) = self
            .actions
            .iter()
            .find(|action| action.plugin.eq_ignore_ascii_case(needle) || action.plugin_name.eq_ignore_ascii_case(needle))
            .map(|action| action.plugin.clone())
            .filter(|target| self.chain.iter().any(|known| known.eq_ignore_ascii_case(target)))
        {
            return PluginAnswer::Wrong(format!("the chain cannot use {target} again"));
        }
        if let Some(position) = self.requests.iter().position(|request| request.caller == caller && request.call == call) {
            if matches!(self.requests[position].phase, Phase::Ready(_)) {
                let request = self.requests.remove(position);
                if let Phase::Ready(answer) = request.phase {
                    return answer;
                }
            }
            return PluginAnswer::Waiting(self.requests[position].progress.clone());
        }
        self.requests.retain(|request| !(request.caller == caller && !matches!(request.phase, Phase::Ready(_))));
        let mut chain = self.chain.clone();
        if chain.last().map(String::as_str) != Some(caller) {
            chain.push(caller.to_owned());
        }
        self.requests.push(Request {
            caller: caller.to_owned(),
            call,
            chain,
            made: now,
            target: None,
            outputs: Vec::new(),
            phase: Phase::Queued,
            progress: "waiting for the plugin".to_owned(),
        });
        PluginAnswer::Waiting("waiting for the plugin".to_owned())
    }

    pub fn record_output(&mut self, plugin: &str, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        if let Some((collecting, outputs)) = &mut self.collecting {
            if collecting == plugin {
                outputs.push(text.to_owned());
                return;
            }
        }
        for request in &mut self.requests {
            if request.target.as_deref() == Some(plugin) && matches!(request.phase, Phase::Waiting(_)) {
                request.outputs.push(text.to_owned());
            }
        }
    }

    pub fn record_blocked(&mut self, plugin: &str, why: &str) {
        if self.collecting.as_ref().is_some_and(|(collecting, _)| collecting == plugin) && !why.trim().is_empty() {
            self.blocked.push(why.trim().to_owned());
        }
    }

    fn start_collecting(&mut self, plugin: &str) {
        self.collecting = Some((plugin.to_owned(), Vec::new()));
        self.blocked.clear();
    }

    fn take_collected(&mut self) -> (Vec<String>, Vec<String>) {
        let outputs = self.collecting.take().map(|(_, outputs)| outputs).unwrap_or_default();
        (outputs, std::mem::take(&mut self.blocked))
    }

    #[cfg(test)]
    pub(super) fn queued_for(&self, caller: &str) -> usize {
        self.requests.iter().filter(|request| request.caller == caller).count()
    }
}

impl Plugins {
    pub(super) fn follow_plugin_tools(&mut self, ctx: &mut Ctx) {
        if ctx.state.plugin_tools.wants_shop {
            if matches!(self.shop.list(), super::manager::shop::List::Unknown | super::manager::shop::List::Failed(_)) {
                self.shop.look(&mut self.shelf.records);
            }
            ctx.state.plugin_tools.wants_shop = false;
        }
        let now = ctx.time();
        let requests = std::mem::take(&mut ctx.state.plugin_tools.requests);
        let mut keep = Vec::new();
        for mut request in requests {
            match &request.phase {
                Phase::Ready(_) => keep.push(request),
                _ => {
                    self.advance_tool_request(ctx, &mut request, now);
                    keep.push(request);
                }
            }
        }
        let mut queued = std::mem::take(&mut ctx.state.plugin_tools.requests);
        keep.append(&mut queued);
        ctx.state.plugin_tools.requests = keep;
    }

    fn advance_tool_request(&mut self, ctx: &mut Ctx, request: &mut Request, now: f64) {
        match std::mem::replace(&mut request.phase, Phase::Queued) {
            Phase::Queued => self.begin_tool_request(ctx, request, now),
            Phase::Waiting(waiting) => self.continue_tool_request(ctx, request, waiting, now),
            Phase::Ready(answer) => request.phase = Phase::Ready(answer),
        }
    }

    fn begin_tool_request(&mut self, ctx: &mut Ctx, request: &mut Request, now: f64) {
        let plugin = request.call.plugin().to_owned();
        let Some(index) = self.tool_plugin_index(ctx.state, &plugin) else {
            request.phase = Phase::Ready(PluginAnswer::Wrong(format!("there is no installed plugin called \"{plugin}\"")));
            return;
        };
        let target = self.running[index].about().id.clone();
        if request.chain.iter().any(|known| known.eq_ignore_ascii_case(&target)) {
            request.phase = Phase::Ready(PluginAnswer::Wrong(format!("the chain cannot use {target} again")));
            return;
        }
        request.target = Some(target.clone());
        let call = request.call.clone();
        match call {
            Call::Run { action, words, .. } => match self.find_tool_action(index, &action, ActionUse::Run) {
                Err(why) => request.phase = Phase::Ready(PluginAnswer::Wrong(why)),
                Ok(action_index) => {
                    let Some(action_data) = self.running[index].action(action_index).cloned() else {
                        request.phase = Phase::Ready(PluginAnswer::Wrong("the plugin has no such action".to_owned()));
                        return;
                    };
                    let given = match argument_for(ctx.state, &action_data, &words) {
                        Ok(given) => given,
                        Err(why) => {
                            request.phase = Phase::Ready(PluginAnswer::Wrong(why));
                            return;
                        }
                    };
                    if self.running[index].is_view(action_index) {
                        let label = self.action_label(index, &action_data);
                        let mut chain = request.chain.clone();
                        chain.push(target.clone());
                        let previous = std::mem::replace(&mut ctx.state.plugin_tools.chain, chain);
                        ctx.state.plugin_tools.start_collecting(&target);
                        self.toggle(ctx, index, action_index, given);
                        let (outputs, blocked) = ctx.state.plugin_tools.take_collected();
                        ctx.state.plugin_tools.chain = previous;
                        if !blocked.is_empty() {
                            request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: {}", blocked.join("; "))));
                            return;
                        }
                        request.outputs.extend(outputs);
                        let text = if request.outputs.is_empty() { format!("opened {label}") } else { join("", &request.outputs) };
                        request.phase = Phase::Ready(PluginAnswer::Done(text));
                        return;
                    }
                    let baseline = self.pending_work(ctx, &target);
                    let mut chain = request.chain.clone();
                    chain.push(target.clone());
                    let previous = std::mem::replace(&mut ctx.state.plugin_tools.chain, chain);
                    let mark = ctx.bus.mark();
                    ctx.state.plugin_tools.start_collecting(&target);
                    let (output, wishes) = self.running[index].act_for_tool(ctx, action_index, given.clone());
                    let (outputs, blocked) = ctx.state.plugin_tools.take_collected();
                    ctx.state.plugin_tools.chain = previous;
                    request.outputs.extend(outputs);
                    let question = wishes.iter().find_map(wish_question);
                    let needs_player =
                        ctx.bus.events_since(mark).iter().any(|event| matches!(event, crate::host::Event::ConfirmPurchase { .. }));
                    self.grant(ctx, index, wishes);
                    if !blocked.is_empty() {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: {}", blocked.join("; "))));
                        return;
                    }
                    if needs_player {
                        request.phase = Phase::Ready(PluginAnswer::Wrong("not done: the player has to accept it".to_owned()));
                        return;
                    }
                    if let Some(question) = question {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: it asks the player \"{question}\" first")));
                        return;
                    }
                    let answer = match output {
                        Some(plugins::message::Output::Missing(missing)) => {
                            Some(PluginAnswer::Wrong(format!("not done: {}", action_data.explain(&missing, &given))))
                        }
                        Some(plugins::message::Output::Unanswered) => Some(PluginAnswer::Wrong(format!(
                            "not done: it asks the player {}",
                            if action_data.ask.is_empty() {
                                "for something first".to_owned()
                            } else {
                                format!("\"{}\" first", action_data.ask)
                            }
                        ))),
                        Some(plugins::message::Output::Unconfirmed) => {
                            Some(PluginAnswer::Wrong(format!("not done: it asks the player to confirm \"{}\" first", action_data.confirm)))
                        }
                        Some(plugins::message::Output::Done) | None => None,
                        Some(_) => None,
                    };
                    if let Some(answer) = answer {
                        request.phase = Phase::Ready(answer);
                        return;
                    }
                    let busy = self.pending_work(ctx, &target) > baseline;
                    if busy && now < request.made + PATIENCE {
                        request.progress = format!("waiting for {}", self.running[index].cover().name());
                        request.phase = Phase::Waiting(Waiting::Run { plugin: target, baseline });
                    } else if busy {
                        let text = join("", &request.outputs);
                        request.phase = Phase::Ready(if text.is_empty() {
                            PluginAnswer::Wrong("not done: the plugin did not answer in time".to_owned())
                        } else {
                            PluginAnswer::Done(text)
                        });
                    } else {
                        request.phase = Phase::Ready(PluginAnswer::Done(join("Done", &request.outputs)));
                    }
                }
            },
            Call::Read { action, given, .. } => match self.find_tool_action(index, &action, ActionUse::View) {
                Err(why) => request.phase = Phase::Ready(PluginAnswer::Wrong(why)),
                Ok(action_index) => {
                    let Some(action_data) = self.running[index].action(action_index).cloned() else {
                        request.phase = Phase::Ready(PluginAnswer::Wrong("the plugin has no such action".to_owned()));
                        return;
                    };
                    let given = match argument_for(ctx.state, &action_data, &given) {
                        Ok(given) => given,
                        Err(why) => {
                            request.phase = Phase::Ready(PluginAnswer::Wrong(why));
                            return;
                        }
                    };
                    let baseline = self.pending_work(ctx, &target);
                    let mut chain = request.chain.clone();
                    chain.push(target.clone());
                    let (widgets, outputs, question, blocked) = self.tool_view(ctx, index, action_index, &given, None, &chain, &target);
                    request.outputs.extend(outputs);
                    if !blocked.is_empty() {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: {}", blocked.join("; "))));
                        return;
                    }
                    if let Some(question) = question {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: it asks the player \"{question}\" first")));
                        return;
                    }
                    let (text, _) = render_view(self, index, widgets.as_deref());
                    let busy = self.pending_work(ctx, &target) > baseline;
                    if busy && now < request.made + PATIENCE {
                        request.progress = format!("waiting for {}", self.running[index].cover().name());
                        request.phase = Phase::Waiting(Waiting::Read { plugin: target, action: action_index, given, baseline, last: text });
                    } else if busy {
                        let text = join(&text, &request.outputs);
                        request.phase = Phase::Ready(if text.is_empty() {
                            PluginAnswer::Wrong("not done: the plugin did not answer in time".to_owned())
                        } else {
                            PluginAnswer::Done(text)
                        });
                    } else {
                        request.phase = Phase::Ready(PluginAnswer::Done(join(&text, &request.outputs)));
                    }
                }
            },
            Call::Touch { action, given, control, change, .. } => match self.find_tool_action(index, &action, ActionUse::View) {
                Err(why) => request.phase = Phase::Ready(PluginAnswer::Wrong(why)),
                Ok(action_index) => {
                    let Some(action_data) = self.running[index].action(action_index).cloned() else {
                        request.phase = Phase::Ready(PluginAnswer::Wrong("the plugin has no such action".to_owned()));
                        return;
                    };
                    let given = match argument_for(ctx.state, &action_data, &given) {
                        Ok(given) => given,
                        Err(why) => {
                            request.phase = Phase::Ready(PluginAnswer::Wrong(why));
                            return;
                        }
                    };
                    let baseline = self.pending_work(ctx, &target);
                    let mut chain = request.chain.clone();
                    chain.push(target.clone());
                    let (widgets, outputs, question, blocked) = self.tool_view(ctx, index, action_index, &given, None, &chain, &target);
                    request.outputs.extend(outputs);
                    if !blocked.is_empty() {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: {}", blocked.join("; "))));
                        return;
                    }
                    if let Some(question) = question {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: it asks the player \"{question}\" first")));
                        return;
                    }
                    let (text, controls) = render_view(self, index, widgets.as_deref());
                    let Some(found) = controls.iter().find(|found| found.number == control) else {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("there is no control {control}.\n{text}")));
                        return;
                    };
                    if !found.is_enabled {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("control {control} is disabled")));
                        return;
                    }
                    if let Some(question) = widget_question(widgets.as_deref().unwrap_or(&[]), found.id) {
                        request.phase =
                            Phase::Ready(PluginAnswer::Wrong(format!("not done: it asks the player to confirm \"{question}\" first")));
                        return;
                    }
                    let change = match found.change(&change) {
                        Ok(change) => change,
                        Err(why) => {
                            request.phase = Phase::Ready(PluginAnswer::Wrong(why));
                            return;
                        }
                    };
                    let touch = Touch { id: found.id, change };
                    let baseline_after = self.pending_work(ctx, &target);
                    let (widgets, outputs, question, blocked) =
                        self.tool_view(ctx, index, action_index, &given, Some(touch), &chain, &target);
                    request.outputs.extend(outputs);
                    if !blocked.is_empty() {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: {}", blocked.join("; "))));
                        return;
                    }
                    if let Some(question) = question {
                        request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: it asks the player \"{question}\" first")));
                        return;
                    }
                    let (text, _) = render_view(self, index, widgets.as_deref());
                    let busy = self.pending_work(ctx, &target) > baseline_after.max(baseline);
                    if busy && now < request.made + PATIENCE {
                        request.progress = format!("waiting for {}", self.running[index].cover().name());
                        request.phase =
                            Phase::Waiting(Waiting::Touch { plugin: target, action: action_index, given, baseline, last: text });
                    } else if busy {
                        let text = join(&text, &request.outputs);
                        request.phase = Phase::Ready(if text.is_empty() {
                            PluginAnswer::Wrong("not done: the plugin did not answer in time".to_owned())
                        } else {
                            PluginAnswer::Done(text)
                        });
                    } else {
                        request.phase = Phase::Ready(PluginAnswer::Done(join(&text, &request.outputs)));
                    }
                }
            },
        }
    }

    fn continue_tool_request(&mut self, ctx: &mut Ctx, request: &mut Request, waiting: Waiting, now: f64) {
        let (plugin, baseline, action, given, last, is_touch) = match waiting {
            Waiting::Run { plugin, baseline } => (plugin, baseline, None, Argument::Nothing, String::new(), false),
            Waiting::Read { plugin, action, given, baseline, last } => (plugin, baseline, Some(action), given, last, false),
            Waiting::Touch { plugin, action, given, baseline, last } => (plugin, baseline, Some(action), given, last, true),
        };
        let Some(index) = self.running.iter().position(|running| running.about().id == plugin) else {
            request.phase = Phase::Ready(PluginAnswer::Wrong(format!("the plugin {plugin} stopped")));
            return;
        };
        let busy = self.pending_work(ctx, &plugin) > baseline;
        let timed_out = now >= request.made + PATIENCE;
        if busy && !timed_out {
            request.progress = format!("waiting for {}", self.running[index].cover().name());
            request.phase = Phase::Waiting(match action {
                Some(action) if is_touch => Waiting::Touch { plugin, action, given, baseline, last },
                Some(action) => Waiting::Read { plugin, action, given, baseline, last },
                None => Waiting::Run { plugin, baseline },
            });
            return;
        }
        match action {
            None => {
                if timed_out && request.outputs.is_empty() {
                    request.phase = Phase::Ready(PluginAnswer::Wrong("not done: the plugin did not answer in time".to_owned()));
                } else {
                    request.phase = Phase::Ready(PluginAnswer::Done(join("Done", &request.outputs)));
                }
            }
            Some(action_index) => {
                if timed_out {
                    request.phase = Phase::Ready(PluginAnswer::Wrong("not done: the plugin did not answer in time".to_owned()));
                    return;
                }
                let mut chain = request.chain.clone();
                chain.push(plugin.clone());
                let (widgets, outputs, question, blocked) = self.tool_view(ctx, index, action_index, &given, None, &chain, &plugin);
                request.outputs.extend(outputs);
                if !blocked.is_empty() {
                    request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: {}", blocked.join("; "))));
                    return;
                }
                if let Some(question) = question {
                    request.phase = Phase::Ready(PluginAnswer::Wrong(format!("not done: it asks the player \"{question}\" first")));
                    return;
                }
                let busy = self.pending_work(ctx, &plugin) > baseline;
                if busy && now < request.made + PATIENCE {
                    request.progress = format!("waiting for {}", self.running[index].cover().name());
                    request.phase = Phase::Waiting(if is_touch {
                        Waiting::Touch { plugin, action: action_index, given, baseline, last }
                    } else {
                        Waiting::Read { plugin, action: action_index, given, baseline, last }
                    });
                    return;
                }
                let (text, _) = render_view(self, index, widgets.as_deref());
                request.phase = Phase::Ready(PluginAnswer::Done(join(&text, &request.outputs)));
            }
        }
    }

    fn tool_view(
        &mut self,
        ctx: &mut Ctx,
        index: usize,
        action: usize,
        given: &Argument,
        touch: Option<Touch>,
        chain: &[String],
        plugin: &str,
    ) -> (Option<Vec<Widget>>, Vec<String>, Option<String>, Vec<String>) {
        let previous = std::mem::replace(&mut ctx.state.plugin_tools.chain, chain.to_vec());
        ctx.state.plugin_tools.start_collecting(plugin);
        let (widgets, wishes) = self.running[index].view_for_tool(ctx, action, given.clone(), touch);
        let (outputs, blocked) = ctx.state.plugin_tools.take_collected();
        ctx.state.plugin_tools.chain = previous;
        let question = wishes.iter().find_map(wish_question);
        self.grant(ctx, index, wishes);
        (widgets, outputs, question, blocked)
    }

    fn pending_work(&self, _ctx: &Ctx, plugin: &str) -> usize {
        let answers = self.answers.count(plugin);
        let errands = self.running.iter().find(|running| running.about().id == plugin).map_or(0, Running::pending_work);
        answers + errands
    }

    fn tool_plugin_index(&self, state: &State, needle: &str) -> Option<usize> {
        let needle = needle.trim();
        let language = manager::language(state).tag();
        self.running.iter().position(|running| {
            let about = running.about();
            about.id.eq_ignore_ascii_case(needle)
                || about.name_in(language).eq_ignore_ascii_case(needle)
                || running.cover().name().eq_ignore_ascii_case(needle)
        })
    }

    fn find_tool_action(&self, index: usize, needle: &str, use_for: ActionUse) -> Result<usize, String> {
        let running = &self.running[index];
        let mut wanted = needle.trim().to_owned();
        if wanted.starts_with(':') {
            wanted.remove(0);
        }
        let wanted_lower = wanted.to_lowercase();
        for (at, action) in running.actions().iter().enumerate() {
            if !use_for.fits(action) {
                continue;
            }
            let matches_name = action.name.eq_ignore_ascii_case(&wanted)
                || action.path().eq_ignore_ascii_case(&wanted)
                || action.name.to_lowercase() == wanted_lower;
            if matches_name {
                return Ok(at);
            }
            for place in action.places.iter() {
                let fits = match place {
                    Place::Command(name) => use_for == ActionUse::Run && name.eq_ignore_ascii_case(&wanted),
                    Place::Menu { label, .. } => {
                        use_for == ActionUse::Run
                            && (label.eq_ignore_ascii_case(&wanted) || running.cover().phrases().say(label).eq_ignore_ascii_case(&wanted))
                    }
                    Place::Window { title, .. } => {
                        use_for == ActionUse::View
                            && (title.eq_ignore_ascii_case(&wanted) || running.cover().phrases().say(title).eq_ignore_ascii_case(&wanted))
                    }
                    Place::Panel { label, .. } | Place::Tab { label, .. } => {
                        use_for == ActionUse::View
                            && (label.eq_ignore_ascii_case(&wanted) || running.cover().phrases().say(label).eq_ignore_ascii_case(&wanted))
                    }
                    _ => false,
                };
                if fits {
                    return Ok(at);
                }
            }
        }
        let mut known: Vec<String> =
            running.actions().iter().filter(|action| use_for.fits(action)).map(|action| action.name.to_string()).collect();
        known.sort();
        known.dedup();
        let known = if known.is_empty() { "none".to_owned() } else { known.join(", ") };
        Err(format!(
            "the plugin {} has no {} called \"{needle}\". Its actions are: {known}",
            running.cover().name(),
            match use_for {
                ActionUse::Run => "command or menu entry",
                ActionUse::View => "window or panel",
            }
        ))
    }

    fn action_label(&self, index: usize, action: &Action) -> String {
        let running = &self.running[index];
        action
            .places
            .iter()
            .find_map(|place| match place {
                Place::Window { title, .. } => Some(running.cover().phrases().say(title)),
                Place::Panel { label, .. } | Place::Tab { label, .. } => Some(running.cover().phrases().say(label)),
                _ => None,
            })
            .unwrap_or_else(|| action.name.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionUse {
    Run,
    View,
}

impl ActionUse {
    fn fits(self, action: &Action) -> bool {
        match self {
            Self::Run => action.places.iter().any(|place| matches!(place, Place::Command(_) | Place::Menu { .. })),
            Self::View => action.places.iter().any(Place::is_view),
        }
    }
}

fn render_view(plugins: &Plugins, index: usize, widgets: Option<&[Widget]>) -> (String, Vec<Control>) {
    let Some(widgets) = widgets else { return (String::new(), Vec::new()) };
    let phrases = plugins.running[index].cover().phrases();
    let read = view::read(widgets, phrases);
    (read.text, read.controls)
}

fn join(text: &str, outputs: &[String]) -> String {
    let mut parts = Vec::new();
    if !text.trim().is_empty() {
        parts.push(text.trim().to_owned());
    }
    for output in outputs {
        if !output.trim().is_empty() {
            parts.push(output.trim().to_owned());
        }
    }
    parts.join("\n")
}

fn wish_question(wish: &Wish) -> Option<String> {
    match wish {
        Wish::Confirm { question } | Wish::Ask { question, .. } => Some(question.clone()),
        _ => None,
    }
}

fn widget_question(widgets: &[Widget], id: u32) -> Option<String> {
    for widget in widgets {
        if widget.id == id {
            match &widget.kind {
                plugins::ui::Kind::Button { question, .. } | plugins::ui::Kind::DressedButton { question, .. } if !question.is_empty() => {
                    return Some(question.clone());
                }
                _ => {}
            }
        }
        if let Some(question) = widget_question(widget.kind.inside(), id) {
            return Some(question);
        }
    }
    None
}

fn argument_for(state: &State, action: &Action, text: &str) -> Result<Argument, String> {
    let text = text.trim();
    let Some(parameter) = action.parameters.first() else {
        return Ok(if text.is_empty() { Argument::Nothing } else { Argument::Words(text.to_owned()) });
    };
    if text.is_empty() {
        if let Some(selected) = selected_argument(state, parameter.asks) {
            return Ok(selected);
        }
        if parameter.is_optional {
            return Ok(Argument::Nothing);
        }
        return Err(format!("it needs `{}`: {}", parameter.name, parameter.asks.expected()));
    }
    match parameter.asks {
        Asks::User => find_user(state, text).map(Argument::User).ok_or_else(|| format!("there is no user called \"{text}\" in the room")),
        Asks::Bot => find_bot(state, text).map(Argument::Bot).ok_or_else(|| format!("there is no bot called \"{text}\" in the room")),
        Asks::Pet => find_pet(state, text).map(Argument::Pet).ok_or_else(|| format!("there is no pet called \"{text}\" in the room")),
        Asks::Furni => {
            find_furni(state, text).map(Argument::Furni).ok_or_else(|| format!("there is no furni called \"{text}\" in the room"))
        }
        Asks::Friend => find_friend(state, text).map(Argument::Friend).ok_or_else(|| format!("there is no friend called \"{text}\"")),
        _ => Ok(Argument::Words(text.to_owned())),
    }
}

fn selected_argument(state: &State, asks: Asks) -> Option<Argument> {
    match (state.selected, asks) {
        (Some(Target::Furni(number)), Asks::Furni) => furni_of(state, FurniId { number, on_wall: false }).map(Argument::Furni),
        (Some(Target::WallItem(number)), Asks::Furni) => furni_of(state, FurniId { number, on_wall: true }).map(Argument::Furni),
        (Some(Target::Unit(index)), Asks::User) => people::user_of(state, index).map(Argument::User),
        (Some(Target::Unit(index)), Asks::Bot) => bot_of(state, index).map(Argument::Bot),
        (Some(Target::Unit(index)), Asks::Pet) => pet_of(state, index).map(Argument::Pet),
        _ => None,
    }
}

fn find_user(state: &State, text: &str) -> Option<plugins::objects::User> {
    let wanted = text.to_lowercase();
    let users = everybody(state, people::user_of);
    users
        .iter()
        .find(|user| user.name.to_lowercase() == wanted)
        .or_else(|| users.iter().find(|user| user.name.to_lowercase().contains(&wanted)))
        .cloned()
}

fn find_bot(state: &State, text: &str) -> Option<plugins::room::Bot> {
    let wanted = text.to_lowercase();
    let bots = everybody(state, bot_of);
    bots.iter()
        .find(|bot| bot.name.to_lowercase() == wanted)
        .or_else(|| bots.iter().find(|bot| bot.name.to_lowercase().contains(&wanted)))
        .cloned()
}

fn find_pet(state: &State, text: &str) -> Option<plugins::room::Pet> {
    let wanted = text.to_lowercase();
    let pets = everybody(state, pet_of);
    pets.iter()
        .find(|pet| pet.name.to_lowercase() == wanted)
        .or_else(|| pets.iter().find(|pet| pet.name.to_lowercase().contains(&wanted)))
        .cloned()
}

fn find_friend(state: &State, text: &str) -> Option<plugins::api::Friend> {
    let wanted = text.to_lowercase();
    let friends: Vec<plugins::api::Friend> = state.friends.values().map(people::friend).collect();
    friends
        .iter()
        .find(|friend| friend.name.to_lowercase() == wanted)
        .or_else(|| friends.iter().find(|friend| friend.name.to_lowercase().contains(&wanted)))
        .cloned()
}

fn find_furni(state: &State, text: &str) -> Option<PluginFurni> {
    let wanted = text.trim().to_lowercase();
    if let Ok(number) = wanted.parse::<i32>() {
        if let Some(found) = furni_of(state, FurniId { number, on_wall: false }) {
            return Some(found);
        }
        if let Some(found) = furni_of(state, FurniId { number, on_wall: true }) {
            return Some(found);
        }
    }
    let mut found: Vec<PluginFurni> = state
        .furni
        .floor
        .keys()
        .map(|&number| FurniId { number, on_wall: false })
        .chain(state.furni.wall.keys().map(|&number| FurniId { number, on_wall: true }))
        .filter_map(|id| furni_of(state, id))
        .collect();
    found.sort_by_key(|furni| furni.id.number);
    found
        .iter()
        .find(|furni| furni.class.code.to_lowercase() == wanted || furni.class.name.to_lowercase() == wanted)
        .or_else(|| {
            found
                .iter()
                .find(|furni| furni.class.name.to_lowercase().contains(&wanted) || furni.class.code.to_lowercase().contains(&wanted))
        })
        .cloned()
}

pub fn describe_action(running: &Running, action: &Action) -> Option<PluginAction> {
    let phrases = running.cover().phrases();
    let mut places = Vec::new();
    for place in action.places.iter() {
        match place {
            Place::Command(name) => places.push(PluginPlace { kind: "command".to_owned(), name: name.to_string(), target: None }),
            Place::Menu { at, label } => {
                places.push(PluginPlace { kind: "menu".to_owned(), name: phrases.say(label), target: Some(menu_target(*at)) })
            }
            Place::Window { title, .. } => places.push(PluginPlace { kind: "window".to_owned(), name: phrases.say(title), target: None }),
            Place::Panel { at, label } => {
                places.push(PluginPlace { kind: "panel".to_owned(), name: phrases.say(label), target: Some(panel_target(*at)) })
            }
            _ => {}
        }
    }
    if places.is_empty() {
        return None;
    }
    let parameters = action
        .parameters
        .iter()
        .map(|parameter| PluginParameter {
            name: parameter.name.to_string(),
            kind: parameter.asks.expected(),
            is_optional: parameter.is_optional,
        })
        .collect();
    Some(PluginAction {
        plugin: running.about().id.clone(),
        plugin_name: running.cover().name().to_owned(),
        action: action.name.to_string(),
        help: phrases.say(&action.help),
        places,
        parameters,
    })
}

fn menu_target(menu: Menu) -> String {
    match menu {
        Menu::User => "user",
        Menu::Me => "me",
        Menu::Bot => "bot",
        Menu::Pet => "pet",
        Menu::Furni => "furni",
        Menu::Friend => "friend",
        _ => "other",
    }
    .to_owned()
}

fn panel_target(panel: Panel) -> String {
    match panel {
        Panel::User => "user".to_owned(),
        Panel::Furni => "furni".to_owned(),
        Panel::Side => "side".to_owned(),
        Panel::Pet => "pet".to_owned(),
        Panel::Bot => "bot".to_owned(),
        Panel::Bottom => "bottom".to_owned(),
        _ => "other".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;

    use plugins::actions::{Action, Panel, Parameter, Place};
    use plugins::api::{Again, Call as ApiCall, Clock, Notifications, PluginAnswer, Plugins};
    use plugins::events::Event as Heard;
    use plugins::guest::native::with_client;
    use plugins::message::{Description, Output};
    use plugins::permission::Permission;
    use plugins::ui::{Kind, Widget};
    use plugins::wire;

    use super::super::hostile::Bench;
    use super::Call as ToolCall;

    const DESC_AT: usize = 1_024;
    const CALL_AT: usize = 40_000;
    const OUT_AT: usize = 60_000;

    fn written(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("\\{byte:02x}")).collect()
    }

    fn place(at: usize, length: usize) -> i64 {
        ((at as i64) << 32) | length as i64
    }

    fn call_of(client_reply: Vec<u8>, plugin: impl FnOnce()) -> ApiCall {
        let taken = Rc::new(RefCell::new(None));
        let kept = Rc::clone(&taken);
        let client = move |call| {
            *kept.borrow_mut() = Some(call);
            client_reply.clone()
        };
        with_client(client, plugin);
        taken.borrow_mut().take().expect("a call")
    }

    struct Scripted {
        actions: Vec<Action>,
        outputs: Vec<Output<Heard>>,
        host_calls: Vec<(u32, ApiCall)>,
    }

    impl Scripted {
        fn program(&self) -> Vec<u8> {
            let description = Description { heard: Vec::new(), packets: Vec::new(), actions: self.actions.clone() };
            let description = wire::encode(&Output::<Heard>::Description(description));
            let mut gates: BTreeSet<&str> = BTreeSet::new();
            let mut call_text = String::new();
            let mut call_bytes = Vec::new();
            for (_, call) in &self.host_calls {
                gates.insert(call.permission().map_or("free", Permission::name));
            }
            for (time, call) in &self.host_calls {
                let bytes = wire::encode(call);
                let at = CALL_AT + call_bytes.len();
                let gate = call.permission().map_or("free", Permission::name);
                call_text.push_str(&format!(
                    "(if (i32.eq (global.get $times) (i32.const {time})) (then (drop (call ${gate} (i32.const {at}) (i32.const {})))))",
                    bytes.len()
                ));
                call_bytes.extend(bytes);
            }
            let mut out_text = String::new();
            let mut out_bytes = Vec::new();
            let mut out_last = 0;
            for (at, output) in self.outputs.iter().enumerate() {
                let bytes = wire::encode(output);
                let offset = OUT_AT + out_bytes.len();
                out_text.push_str(&format!(
                    "(if (i32.eq (global.get $times) (i32.const {})) (then (return (i64.const {}))))",
                    at + 3,
                    place(offset, bytes.len())
                ));
                out_last = place(offset, bytes.len());
                out_bytes.extend(bytes);
            }
            let imports = gates
                .iter()
                .map(|gate| format!("(import \"client\" \"{gate}\" (func ${gate} (param i32 i32) (result i32)))"))
                .collect::<String>();
            let mut data = format!("(data (i32.const {DESC_AT}) \"{}\")", written(&description));
            if !call_bytes.is_empty() {
                data.push_str(&format!(" (data (i32.const {CALL_AT}) \"{}\")", written(&call_bytes)));
            }
            data.push_str(&format!(" (data (i32.const {OUT_AT}) \"{}\")", written(&out_bytes)));
            let text = format!(
                r#"(module {imports} (memory (export "memory") 4)
                    (global $times (mut i32) (i32.const 0))
                    {data}
                    (func (export "reserve") (param i32) (result i32) (i32.const 8192))
                    (func (export "dispatch") (result i64)
                        (global.set $times (i32.add (global.get $times) (i32.const 1)))
                        (if (i32.eq (global.get $times) (i32.const 1)) (then (return (i64.const {}))))
                        {call_text}
                        {out_text}
                        (i64.const {out_last})))"#,
                place(DESC_AT, description.len())
            );
            let mut program = wat::parse_str(text).expect("the program is well written");
            let name = plugins::API_SECTION.as_bytes();
            program.extend([0, (1 + name.len() + 8) as u8, name.len() as u8]);
            program.extend(name);
            program.extend(plugins::API.to_le_bytes());
            program.extend(plugins::ADDITIONS.to_le_bytes());
            program
        }
    }

    fn view_action(owner: &'static str, name: &'static str, title: &'static str, panel: bool, parameters: Vec<Parameter>) -> Action {
        let place = if panel {
            Place::Panel { at: Panel::Furni, label: title.into() }
        } else {
            Place::Window { title: title.into(), width: 300, height: 200, is_resizable: false }
        };
        Action {
            owner: owner.into(),
            name: name.into(),
            help: format!("{title} help").into(),
            places: vec![place].into(),
            parameters: parameters.into(),
            ..Action::default()
        }
    }

    fn command_action(owner: &'static str, name: &'static str, command: &'static str) -> Action {
        Action {
            owner: owner.into(),
            name: name.into(),
            help: format!("{name} help").into(),
            places: vec![Place::Command(command.into())].into(),
            ..Action::default()
        }
    }

    fn resolve(bench: &mut Bench, caller: &str, call: ToolCall, now: f64) -> PluginAnswer {
        bench.with(|plugins, ctx| {
            let first = ctx.state.plugin_tools.call(caller, call.clone(), now);
            plugins.follow_plugin_tools(ctx);
            let second = ctx.state.plugin_tools.call(caller, call.clone(), now);
            if matches!(first, PluginAnswer::Done(_)) { first } else { second }
        })
    }

    #[test]
    fn two_plugins_are_read_as_text_with_numbered_controls() {
        let first = Scripted {
            actions: vec![view_action("price", "prices", "Prices", false, Vec::new())],
            outputs: vec![Output::View(vec![
                Widget::new(1, Kind::Text { text: "Average price".into(), look: Default::default() }),
                Widget::new(2, Kind::Text { text: "100 credits".into(), look: Default::default() }),
                Widget::new(3, Kind::Button { label: "Refresh".into(), question: String::new() }),
            ])],
            host_calls: Vec::new(),
        };
        let second = Scripted {
            actions: vec![view_action("sort", "panel", "Sort", false, Vec::new())],
            outputs: vec![Output::View(vec![Widget::new(1, Kind::Text { text: "Sorted".into(), look: Default::default() })])],
            host_calls: Vec::new(),
        };
        let mut bench = Bench::machines(&[("price", first.program()), ("sort", second.program())]);
        let answer =
            resolve(&mut bench, "reader", ToolCall::Read { plugin: "price".into(), action: "Prices".into(), given: String::new() }, 0.0);
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("Average price") && text.contains("100 credits"), "{text}");
        assert!(text.contains("[1] button \"Refresh\""), "{text}");
        let answer =
            resolve(&mut bench, "reader", ToolCall::Read { plugin: "sort".into(), action: "Sort".into(), given: String::new() }, 0.0);
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("Sorted"), "{text}");
    }

    #[test]
    fn another_plugin_can_be_read_and_its_controls_written_and_chosen() {
        let input = |value: &str| {
            Widget::new(
                1,
                Kind::Input {
                    label: "Name".into(),
                    value: value.into(),
                    placeholder: String::new(),
                    longest: 20,
                    lines: 1,
                    is_secret: false,
                },
            )
        };
        let choice = |chosen: u32| {
            Widget::new(2, Kind::Choice { label: "Mode".into(), options: vec!["One".into(), "Two".into()], chosen: Some(chosen) })
        };
        let state = |value: &str, chosen: u32| Output::View(vec![input(value), choice(chosen)]);
        let script = Scripted {
            actions: vec![view_action("form", "show", "Form", false, Vec::new())],
            outputs: vec![state("Pip", 0), state("Bob", 0), state("Bob", 0), state("Bob", 1)],
            host_calls: Vec::new(),
        };
        let mut bench = Bench::machines(&[("form", script.program())]);
        let write =
            ToolCall::Touch { plugin: "form".into(), action: "show".into(), given: String::new(), control: 1, change: "write Bob".into() };
        let answer = resolve(&mut bench, "reader", write, 0.0);
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("Bob"), "{text}");
        let pick =
            ToolCall::Touch { plugin: "form".into(), action: "show".into(), given: String::new(), control: 2, change: "pick 1".into() };
        let answer = resolve(&mut bench, "reader", pick, 0.0);
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("chosen 1"), "{text}");
    }

    #[test]
    fn running_a_command_gives_what_the_plugin_notifies() {
        let notice = call_of(wire::encode(&()), || Notifications.show("It costs 100 credits"));
        let script = Scripted {
            actions: vec![command_action("price", "quote", "quote")],
            outputs: vec![Output::Done],
            host_calls: vec![(3, notice)],
        };
        let mut bench = Bench::machines(&[("price", script.program())]);
        let answer =
            resolve(&mut bench, "reader", ToolCall::Run { plugin: "price".into(), action: "quote".into(), words: String::new() }, 0.0);
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("It costs 100 credits"), "{text}");
    }

    #[test]
    fn what_arrives_later_is_waited_for_and_then_returned() {
        let wake = call_of(wire::encode(&()), || Clock.wake(1, std::time::Duration::from_millis(100), Again::Once));
        let script = Scripted {
            actions: vec![view_action("price", "prices", "Prices", false, Vec::new())],
            outputs: vec![
                Output::View(vec![Widget::new(1, Kind::Text { text: "Price: ...".into(), look: Default::default() })]),
                Output::View(vec![Widget::new(1, Kind::Text { text: "Price: 100 credits".into(), look: Default::default() })]),
            ],
            host_calls: vec![(3, wake)],
        };
        let mut bench = Bench::machines(&[("price", script.program())]);
        let call = ToolCall::Read { plugin: "price".into(), action: "Prices".into(), given: String::new() };
        let waiting = bench.with(|plugins, ctx| {
            let _ = ctx.state.plugin_tools.call("reader", call.clone(), 0.0);
            plugins.follow_plugin_tools(ctx);
            let polled = ctx.state.plugin_tools.call("reader", call.clone(), 0.0);
            (ctx.state.plugin_tools.queued_for("reader"), polled)
        });
        assert!(matches!(waiting.1, PluginAnswer::Waiting(_)), "{waiting:?}");
        bench.bus.time = 1.0;
        bench.with(|plugins, ctx| {
            drop(plugins.running[0].errands(ctx, 1.0));
            plugins.follow_plugin_tools(ctx);
        });
        let answer = bench.with(|_, ctx| ctx.state.plugin_tools.call("reader", call, 1.0));
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("Price: 100 credits"), "{text}");
    }

    #[test]
    fn a_plugin_uses_a_third_but_the_chain_cannot_go_back() {
        let third_reply = wire::encode(&PluginAnswer::Waiting(String::new()));
        let third_call = call_of(third_reply.clone(), || {
            let _ = Plugins.read("third", "show", "");
        });
        let back_call = call_of(third_reply, || {
            let _ = Plugins.read("first", "home", "");
        });
        let first = Scripted {
            actions: vec![view_action("first", "home", "Home", false, Vec::new())],
            outputs: vec![Output::View(vec![Widget::new(1, Kind::Text { text: "First".into(), look: Default::default() })])],
            host_calls: Vec::new(),
        };
        let third = Scripted {
            actions: vec![view_action("third", "show", "Show", false, Vec::new())],
            outputs: vec![Output::View(vec![Widget::new(1, Kind::Text { text: "C says hi".into(), look: Default::default() })])],
            host_calls: Vec::new(),
        };
        let forward = Scripted {
            actions: vec![view_action("second", "show", "Show", false, Vec::new())],
            outputs: vec![Output::View(vec![Widget::new(1, Kind::Text { text: "Second".into(), look: Default::default() })])],
            host_calls: vec![(3, third_call)],
        };
        let backward = Scripted {
            actions: vec![view_action("second", "show", "Show", false, Vec::new())],
            outputs: vec![Output::View(vec![Widget::new(1, Kind::Text { text: "Second".into(), look: Default::default() })])],
            host_calls: vec![(3, back_call)],
        };
        let mut bench = Bench::machines(&[("first", first.program()), ("second", forward.program()), ("third", third.program())]);
        let read_second = ToolCall::Read { plugin: "second".into(), action: "Show".into(), given: String::new() };
        bench.with(|plugins, ctx| {
            let _ = ctx.state.plugin_tools.call("first", read_second.clone(), 0.0);
            plugins.follow_plugin_tools(ctx);
        });
        let queued = bench.with(|_, ctx| ctx.state.plugin_tools.queued_for("second"));
        assert_eq!(queued, 1, "the second plugin asked the third");
        bench.with(|plugins, ctx| plugins.follow_plugin_tools(ctx));
        let answer = bench.with(|_, ctx| {
            ctx.state.plugin_tools.call(
                "second",
                ToolCall::Read { plugin: "third".into(), action: "show".into(), given: String::new() },
                0.0,
            )
        });
        let PluginAnswer::Done(text) = answer else { panic!("{answer:?}") };
        assert!(text.contains("C says hi"), "{text}");

        let mut looped = Bench::machines(&[("first", first.program()), ("second", backward.program())]);
        looped.with(|plugins, ctx| {
            let _ = ctx.state.plugin_tools.call("first", read_second.clone(), 0.0);
            plugins.follow_plugin_tools(ctx);
        });
        let queued = looped.with(|_, ctx| ctx.state.plugin_tools.queued_for("second"));
        assert_eq!(queued, 0, "the chain cannot go back to the first");
    }
}
