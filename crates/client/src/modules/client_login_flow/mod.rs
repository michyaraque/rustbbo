mod background;
mod button;
mod card;
mod default_client;
mod environment;
mod environment_view;
mod localization;
mod prelude;
mod token;
mod view;

use crossbeam_channel::Receiver;
use framework::{Manifest, Module, ModuleDef, Request};
use platform::notice::{Failure, failed};

use self::environment::Environments;
use self::environment_view::EnvironmentView;
use self::localization::Localization;
use crate::engine::assets::Decoded;
use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::modules::client_login::deeplink::Interceptor;
use crate::modules::client_login::hotel::hotel_for_environment;

const NAME: &str = "client_login_flow";
const FIELD: &str = "token";
const OFF_SCREEN: (f32, f32) = (-1.0, -1.0);

#[derive(Default)]
pub struct LoginFlow {
    loading: Option<Receiver<Result<prelude::Loaded, String>>>,
    screen: Option<Screen>,
    interceptor: Option<Interceptor>,
    default_client: default_client::DefaultClientButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Token,
    Environments,
}

struct Screen {
    background: background::Background,
    localization: Localization,
    environments: Environments,
    flags: Vec<(&'static str, String)>,
    shown: Shown,
    view: view::SsoTokenView,
    environment_view: EnvironmentView,
}

impl Screen {
    fn new(loaded: prelude::Loaded, current: &str) -> Self {
        let mut localization = Localization::new(loaded.localizations);
        localization.load(current);
        Self {
            background: background::Background::new(&loaded.configuration),
            environments: Environments::new(&loaded.configuration, current),
            localization,
            flags: loaded.flags,
            shown: Shown::Token,
            view: view::SsoTokenView::new(),
            environment_view: EnvironmentView::default(),
        }
    }

    fn set_token(&mut self, token: String) {
        self.view.set_text(token, &mut self.localization);
    }
}

impl ModuleDef<Client> for LoginFlow {
    const MANIFEST: Manifest =
        Manifest::new(NAME).describe("Asks for the login ticket when none was given").autoload(11).layer(240);
}

impl LoginFlow {
    fn focused<'a>(ctx: &'a Ctx<'_>) -> Option<&'a Focus> {
        ctx.state.focus.as_ref().filter(|f| f.is(NAME, FIELD))
    }

    fn login(&mut self, ctx: &mut Ctx) {
        let Some(screen) = self.screen.as_mut() else { return };
        match token::validate(screen.view.text()).filter(|token| screen.environments.has(&token.environment)) {
            Some(token) => self.enter(ctx, token),
            None => screen.view.deactivate(),
        }
    }

    fn enter(&self, ctx: &mut Ctx, token: token::Token) {
        if let Some(screen) = self.screen.as_ref() {
            screen.environments.remember(ctx.state.settings.cache_dir.as_deref(), &token.environment);
        }
        ctx.state.focus = None;
        ctx.emit(Event::TicketEntered { environment: token.environment, ticket: token.ticket });
        ctx.request(Request::Unload(NAME));
    }

    fn adopt(&mut self, ctx: &mut Ctx, mut loaded: prelude::Loaded) {
        for (face, font) in std::mem::take(&mut loaded.fonts) {
            ctx.state.text.add_font(face, font);
        }
        for (key, image) in std::mem::take(&mut loaded.images) {
            ctx.state.assets.adopt(key, Decoded::Image(image));
        }
        let current = environment::first(ctx.state.settings.cache_dir.as_deref(), &loaded.configuration, platform::language::preferred());
        ctx.state.net.hotel_at_login = Some(hotel_for_environment(&current));
        self.screen = Some(Screen::new(loaded, &current));
        ctx.state.focus = Some(Focus::new(NAME, FIELD, ""));
    }

    fn release_token(&mut self, ctx: &mut Ctx, point: (f32, f32)) {
        let Some(screen) = self.screen.as_mut() else { return };
        match screen.view.release(point) {
            Some(view::Action::Play) => self.login(ctx),
            Some(view::Action::Cancel) => {
                ctx.state.focus = None;
                screen.shown = Shown::Environments;
            }
            None => {}
        }
    }

    fn release_environment(&mut self, ctx: &mut Ctx, point: (f32, f32)) {
        let Some(screen) = self.screen.as_mut() else { return };
        let Some(action) = screen.environment_view.release(point) else { return };
        if let environment_view::Action::Choose(index) = action {
            screen.environments.select(index);
        }
        let id = screen.environments.selected().map(|environment| environment.id.clone()).unwrap_or_default();
        screen.localization.load(&id);
        ctx.state.net.hotel_at_login = Some(hotel_for_environment(&id));
        if action == environment_view::Action::UseTicket {
            screen.environments.remember(ctx.state.settings.cache_dir.as_deref(), &id);
            screen.shown = Shown::Token;
            ctx.state.focus = Some(Focus::new(NAME, FIELD, screen.view.text()));
        }
    }
}

impl Module<Client> for LoginFlow {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(rx) = self.loading.as_ref()
            && let Ok(result) = rx.try_recv()
        {
            self.loading = None;
            match result {
                Ok(loaded) => self.adopt(ctx, loaded),
                Err(e) => failed(Failure::Loading, &format!("login screen: {e}")),
            }
        }
        if let Some(code) = self.interceptor.as_ref().and_then(Interceptor::take)
            && let Some(token) = token::validate(&code)
        {
            self.interceptor = None;
            ctx.state.raise_window = true;
            if let Some(screen) = self.screen.as_mut() {
                screen.set_token(code);
            }
            return self.enter(ctx, token);
        }
        let typed = Self::focused(ctx).map(|f| f.text.clone());
        if let (Some(screen), Some(text)) = (self.screen.as_mut(), typed) {
            screen.set_token(text);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::TicketRequired = event {
            if self.loading.is_none() && self.screen.is_none() {
                let settings = &ctx.state.settings;
                self.interceptor = Interceptor::new();
                self.loading = Some(prelude::start(ctx.state.assets.http.clone(), settings.client_assets.clone()));
            }
            return;
        }
        let Some(screen) = self.screen.as_mut() else { return };
        let state = &*ctx.state;
        let reached = |x: f32, y: f32| if state.ui.under_window(x as i32, y as i32) { OFF_SCREEN } else { (x, y) };
        match event {
            Event::Hover { x, y } => {
                let point = reached(*x, *y);
                match screen.shown {
                    Shown::Token => screen.view.hover(point),
                    Shown::Environments => screen.environment_view.hover(point),
                }
                self.default_client.hover(point);
            }
            Event::Press { x, y } => {
                let point = reached(*x, *y);
                match screen.shown {
                    Shown::Token => screen.view.press(point),
                    Shown::Environments => screen.environment_view.press(point),
                }
                self.default_client.press(point);
            }
            Event::Release { x, y } => {
                let point = reached(*x, *y);
                if let Some(interceptor) = self.interceptor.as_mut()
                    && self.default_client.release(point)
                {
                    interceptor.toggle();
                }
                match screen.shown {
                    Shown::Token => self.release_token(ctx, point),
                    Shown::Environments => self.release_environment(ctx, point),
                }
            }
            Event::Click { x, y } if screen.shown == Shown::Token && screen.view.input_contains(reached(*x, *y)) => {
                ctx.state.focus = Some(Focus::new(NAME, FIELD, screen.view.text()));
            }
            Event::Submit { focus } if focus.is(NAME, FIELD) => {
                screen.set_token(focus.text.clone());
                if screen.view.can_play() {
                    self.login(ctx);
                }
            }
            Event::Cancel { focus } if focus.is(NAME, FIELD) => screen.set_token(focus.text.clone()),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(screen) = self.screen.as_mut() else { return };
        let focused = Self::focused(ctx).is_some();
        let now = ctx.time();
        let state = &mut *ctx.state;
        let (w, h) = (state.screen.width, state.screen.height);
        let white = state.screen.white;
        screen.background.draw(&mut frame.overlay, &mut state.assets, white, (w as f32, h as f32), now);
        match screen.shown {
            Shown::Token => {
                let tools = (&mut state.text, &state.assets, white);
                screen.view.draw(&mut frame.overlay, tools, (w, h), &screen.localization, focused);
            }
            Shown::Environments => {
                for (key, url) in &screen.flags {
                    state.assets.request_half_image(key, || Some(url.clone()));
                }
                let tools = (&mut state.text, &state.assets, white);
                screen.environment_view.draw(&mut frame.overlay, tools, (w, h), &screen.localization, &screen.environments);
            }
        }
        if let Some(interceptor) = self.interceptor.as_ref() {
            let environment = screen.localization.environment();
            let card_bottom = match screen.shown {
                Shown::Token => screen.view.bottom(),
                Shown::Environments => screen.environment_view.bottom(),
            };
            let tools = (&mut state.text, white);
            self.default_client.draw(&mut frame.overlay, tools, (w as f32, h as f32), card_bottom, environment, interceptor.state());
        }
    }
}
