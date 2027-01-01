mod draft;
mod logos;
mod strip;
mod views;
mod window;

use assistant::{Ability, Trouble};
use crossbeam_channel::{Receiver, bounded};
use framework::{Manifest, Module, ModuleDef};

use self::draft::{Draft, Field};
use self::strip::Strip;
use self::window::{ChoiceWindow, Seen, WITH_KEY, WITH_PROGRAM};
use crate::assistant::texts::{self, Texts};
use crate::assistant::{Account, Assistant, KeyNeed, LINK, Pick, Scope, Service};
use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Focus, Frame, State, tab_next};
use crate::windows::path::{has, is_close};
use crate::windows::{WindowPainter, panel};

const NAME: &str = "client_assistant";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Click {
    Close,
    Service(Service),
    Way(Service),
    Field(Field),
    GetKey,
    Connect,
    Disconnect,
    Model(String),
    Use,
    UseGeneral,
}

impl Click {
    fn of(path: &[String]) -> Option<Self> {
        if is_close(path) {
            return Some(Self::Close);
        }
        let named = [
            (WITH_KEY, Self::Way(Service::Anthropic)),
            (WITH_PROGRAM, Self::Way(Service::ClaudeCode)),
            ("get_key", Self::GetKey),
            ("connect", Self::Connect),
            ("disconnect", Self::Disconnect),
            ("use_model", Self::Use),
            ("use_general", Self::UseGeneral),
        ];
        let named = named.into_iter().find(|(name, _)| has(path, name)).map(|(_, click)| click);
        named
            .or_else(|| window::service_of(path).map(Self::Service))
            .or_else(|| window::model_of(path).map(Self::Model))
            .or_else(|| ChoiceWindow::field_at(path).map(Self::Field))
    }
}

enum Waiting {
    Models(Account, Receiver<Result<Vec<String>, Trouble>>),
    Trial(Service, Receiver<Result<Ability, Trouble>>),
}

struct View {
    window: ChoiceWindow,
    scope: Scope,
    draft: Draft,
    waiting: Option<Waiting>,
    told: Option<String>,
    drawn: Option<u32>,
}

#[derive(Default)]
pub struct AssistantChoice {
    strip: Strip,
    view: Option<View>,
}

impl ModuleDef<Client> for AssistantChoice {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("The window where the player chooses the AI of the plugins, and what it is doing now")
        .autoload(39)
        .layer(121);
}

fn scope_of(link: &str) -> Option<(Scope, &str)> {
    let rest = link.strip_prefix(LINK)?;
    if rest.is_empty() {
        return Some((Scope::General, ""));
    }
    let (id, name) = rest.strip_prefix('/')?.split_once('/')?;
    Some((Scope::Plugin(id.to_owned()), name))
}

fn about(assistant: &Assistant, scope: &Scope, texts: &Texts) -> String {
    let uses = |text: &str, pick: &Pick| text.replace("%model%", &pick.model);
    let accounts = assistant.accounts();
    match (accounts.pick(scope), accounts.pick(&Scope::General)) {
        (Some(own), _) => uses(texts.uses, own),
        (None, Some(general)) => uses(texts.follows, general),
        (None, None) => texts.nobody.to_owned(),
    }
}

impl View {
    fn open(ctx: &mut Ctx, scope: Scope, name: &str) -> Option<Self> {
        let texts = texts::of(ctx.state);
        let title = if scope == Scope::General { texts.for_all.to_owned() } else { texts.for_plugin.replace("%name%", name) };
        let window = ChoiceWindow::open(ctx.state, texts, &title)?;
        let accounts = ctx.state.assistant.accounts();
        let pick = accounts.pick(&scope).or_else(|| accounts.pick(&Scope::General));
        let service = pick.map(|pick| pick.service).or_else(|| accounts.services().next()).unwrap_or(Service::ALL[0]);
        let draft = Draft::new(service, accounts, pick);
        Some(Self { window, scope, draft, waiting: None, told: None, drawn: None })
    }

    fn outdate(&mut self) {
        self.drawn = None;
    }

    fn tell(&mut self, text: impl Into<String>) {
        self.told = Some(text.into());
        self.outdate();
    }

    fn turn(&mut self, state: &State, service: Service) {
        let accounts = state.assistant.accounts();
        let pick = accounts.pick(&self.scope).or_else(|| accounts.pick(&Scope::General));
        self.draft = Draft::new(service, accounts, pick);
        (self.waiting, self.told) = (None, None);
        self.window.back_to_top();
        self.outdate();
    }

    fn connect(&mut self, state: &State) {
        let texts = texts::of(state);
        let account = self.draft.account();
        let model = account.model("");
        if let Err(fault) = model.base() {
            return self.tell(texts.fault(fault));
        }
        if account.service.key() == KeyNeed::Needed && account.key().is_empty() {
            return self.tell(texts.write_key);
        }
        let (told, models) = bounded(1);
        let key = account.key().clone();
        platform::task::spawn("assistant-models", async move || {
            let _ = told.send(assistant::models(&model, &key).await);
        });
        self.waiting = Some(Waiting::Models(account, models));
        self.tell(texts.connecting);
    }

    fn use_model(&mut self, state: &mut State) {
        let texts = texts::of(state);
        let (service, Some(name)) = (self.draft.service, self.draft.model.clone()) else { return };
        let Some(account) = state.assistant.accounts().account(service).filter(|account| account.is_signed()) else { return };
        let (model, key) = (account.model(&name), account.key().clone());
        state.assistant.choose(&self.scope, Some(Pick { service, model: name }));
        let (told, trial) = bounded(1);
        platform::task::spawn("assistant-try", async move || {
            let _ = told.send(assistant::try_out(&model, &key).await);
        });
        self.waiting = Some(Waiting::Trial(service, trial));
        self.tell(texts.trying);
    }

    fn receive(&mut self, state: &mut State) {
        let texts = texts::of(state);
        match self.waiting.take() {
            Some(Waiting::Models(mut account, models)) => match models.try_recv() {
                Ok(Ok(models)) if models.is_empty() => self.tell(texts.no_models),
                Ok(Ok(models)) => {
                    account.models = models;
                    self.draft.set(Field::Key, "");
                    state.assistant.connect(account);
                    self.tell(texts.pick_one);
                }
                Ok(Err(trouble)) => {
                    log::info!("the service of AI does not work: {trouble}");
                    self.tell(texts.trouble(&trouble));
                }
                Err(_) => self.waiting = Some(Waiting::Models(account, models)),
            },
            Some(Waiting::Trial(service, trial)) => match trial.try_recv() {
                Ok(Ok(Ability::UsesTools)) if state.assistant.is_sheltered(service) => self.tell(texts.ready),
                Ok(Ok(Ability::UsesTools)) => self.tell(texts.kept_now),
                Ok(Ok(Ability::OnlyTalks)) => self.tell(texts.only_talks),
                Ok(Err(trouble)) => {
                    log::info!("the model that was chosen does not work: {trouble}");
                    self.tell(texts.trouble(&trouble));
                }
                Err(_) => self.waiting = Some(Waiting::Trial(service, trial)),
            },
            None => {}
        }
    }

    fn fill(&mut self, state: &State) {
        let revision = state.assistant.revision();
        if self.drawn == Some(revision) {
            return;
        }
        self.drawn = Some(revision);
        let texts = texts::of(state);
        let accounts = state.assistant.accounts();
        let status = self.told.clone().unwrap_or_else(|| about(&state.assistant, &self.scope, texts));
        self.window.fill(&Seen {
            texts,
            draft: &self.draft,
            models: accounts.account(self.draft.service).filter(|account| account.is_signed()).map(|account| account.models.as_slice()),
            connected: accounts.signed().map(|account| account.service).collect(),
            status,
            has_own: self.scope != Scope::General && accounts.pick(&self.scope).is_some(),
            is_busy: self.waiting.is_some(),
        });
    }

    fn follow_focus(&mut self, state: &State) {
        let Some(focus) = state.focus.as_ref().filter(|focus| focus.owner == NAME) else { return };
        let Some(field) = draft::FIELDS.into_iter().find(|field| field.name() == focus.field) else { return };
        if self.draft.set(field, &focus.text) && field == Field::Search {
            self.window.back_to_top();
            self.outdate();
        }
    }
}

impl AssistantChoice {
    fn close(&mut self, state: &mut State) {
        self.view = None;
        state.focus.take_if(|focus| focus.owner == NAME);
    }

    fn click(&mut self, ctx: &mut Ctx, click: Click) {
        let Some(view) = self.view.as_mut() else { return };
        if !matches!(click, Click::Field(_)) {
            ctx.state.focus.take_if(|focus| focus.owner == NAME);
        }
        match click {
            Click::Close => self.close(ctx.state),
            Click::Service(service) => {
                let accounts = ctx.state.assistant.accounts();
                let by_program = accounts.account(service).is_none() && accounts.account(Service::ClaudeCode).is_some();
                view.turn(ctx.state, if service == Service::Anthropic && by_program { Service::ClaudeCode } else { service });
            }
            Click::Way(service) => view.turn(ctx.state, service),
            Click::Field(field) => ctx.state.focus = Some(Focus::new(NAME, field.name(), view.draft.text(field))),
            Click::GetKey => view.draft.service.key_page().into_iter().for_each(browser::open),
            Click::Connect => view.connect(ctx.state),
            Click::Disconnect => {
                ctx.state.assistant.disconnect(view.draft.service);
                view.turn(ctx.state, view.draft.service);
            }
            Click::Model(name) => {
                view.draft.model = Some(name);
                view.told = None;
                view.outdate();
            }
            Click::Use => view.use_model(ctx.state),
            Click::UseGeneral => {
                ctx.state.assistant.choose(&view.scope, None);
                view.turn(ctx.state, view.draft.service);
            }
        }
    }
}

impl Module<Client> for AssistantChoice {
    fn load(&mut self, ctx: &mut Ctx) {
        logos::adopt(&mut ctx.state.assets);
        let settings = &ctx.state.settings;
        let dir = settings.cache_dir.as_deref();
        ctx.state.assistant = if settings.demo { Assistant::rehearsing(dir) } else { Assistant::load(dir) };
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        ctx.state.assistant.follow();
        if let Some(view) = self.view.as_mut() {
            view.receive(ctx.state);
            view.follow_focus(ctx.state);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::ClientLink(link) = event
            && let Some((scope, name)) = scope_of(link).filter(|_| !platform::RUNS_IN_A_PAGE)
        {
            self.close(ctx.state);
            self.view = View::open(ctx, scope, name);
            return;
        }
        self.strip.event(ctx, event);
        let Some(view) = self.view.as_mut() else { return };
        match event {
            Event::Submit { focus } if focus.owner == NAME && focus.field != Field::Search.name() => self.click(ctx, Click::Connect),
            Event::FocusNext { owner, field, backward } if *owner == NAME => {
                let next = tab_next(&[Field::Address.name(), Field::Key.name()], field, *backward);
                let is_address = next == Some(Field::Address.name());
                let text = view.draft.text(if is_address { Field::Address } else { Field::Key });
                let can_go =
                    if is_address { view.draft.service.asks_for_an_address() } else { view.draft.service.key() != KeyNeed::Useless };
                if let Some(next) = next.filter(|_| can_go) {
                    ctx.state.focus = Some(Focus::tabbed(NAME, next, text));
                }
            }
            &Event::Click { x, y } => {
                let path = panel::clicked(&view.window.window, &ctx.state.ui, x as i32, y as i32);
                if let Some(click) = path.and_then(|path| Click::of(&path)) {
                    self.click(ctx, click);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.strip.draw(ctx, frame);
        let Some(view) = self.view.as_mut() else { return };
        view.fill(ctx.state);
        view.window.write(ctx.state, &view.draft);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut view.window.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_says_for_whom_the_model_is() {
        assert_eq!(scope_of("assistant/choose"), Some((Scope::General, "")));
        assert_eq!(scope_of("assistant/choose/helper/Room helper/2"), Some((Scope::Plugin("helper".into()), "Room helper/2")));
        assert_eq!((scope_of("assistant/choose/helper"), scope_of("settings/sound")), (None, None));
    }

    #[test]
    fn a_click_is_known_by_what_it_goes_through() {
        let path = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect::<Vec<_>>();
        assert_eq!(Click::of(&path(&["services", "service:groq", "service_name"])), Some(Click::Service(Service::Groq)));
        assert_eq!(Click::of(&path(&["models", "model:maker/large:free"])), Some(Click::Model("maker/large:free".into())));
        assert_eq!(Click::of(&path(&["key_row", "key_box"])), Some(Click::Field(Field::Key)));
        assert_eq!(Click::of(&path(&["page"])), None);
    }
}
