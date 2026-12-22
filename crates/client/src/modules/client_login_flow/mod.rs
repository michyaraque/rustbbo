mod background;
mod button;
mod card;
mod intercept;
mod localization;
mod prelude;
mod slices;
mod token;
mod view;

use crossbeam_channel::Receiver;
use framework::{Manifest, Module, ModuleDef, Request};
use platform::notice::{Failure, failed};

use crate::engine::assets::Decoded;
use crate::host::{Client, Ctx, Event, Exit, Focus, Frame};
use crate::modules::client_login::deeplink::Interceptor;

const NAME: &str = "client_login_flow";
const FIELD: &str = "token";

#[derive(Default)]
pub struct LoginFlow {
    loading: Option<Receiver<Result<prelude::Loaded, String>>>,
    screen: Option<Screen>,
    interceptor: Option<Interceptor>,
    intercept: intercept::InterceptBox,
}

struct Screen {
    background: background::Background,
    view: view::SsoTokenView,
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
        match token::validate(screen.view.text()) {
            Some(token) => Self::enter(ctx, token),
            None => screen.view.deactivate(),
        }
    }

    fn enter(ctx: &mut Ctx, token: token::Token) {
        ctx.state.focus = None;
        ctx.emit(Event::TicketEntered { environment: token.environment, ticket: token.ticket });
        ctx.request(Request::Unload(NAME));
    }

    fn adopt(&mut self, ctx: &mut Ctx, loaded: prelude::Loaded) {
        for (face, font) in loaded.fonts {
            ctx.state.text.add_font(face, font);
        }
        for (key, image) in loaded.images {
            ctx.state.assets.adopt(key, Decoded::Image(image));
        }
        let localization = localization::Localization::new(loaded.localizations);
        self.screen = Some(Screen {
            background: background::Background::new(&loaded.configuration),
            view: view::SsoTokenView::new(localization),
        });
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
                screen.view.set_text(code);
            }
            return Self::enter(ctx, token);
        }
        let typed = Self::focused(ctx).map(|f| f.text.clone());
        if let (Some(screen), Some(text)) = (self.screen.as_mut(), typed) {
            screen.view.set_text(text);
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
        match event {
            Event::Hover { x, y } => {
                screen.view.hover((*x, *y));
                self.intercept.hover((*x, *y));
            }
            Event::Press { x, y } => {
                screen.view.press((*x, *y));
                self.intercept.press((*x, *y));
            }
            Event::Release { x, y } => {
                if let Some(interceptor) = self.interceptor.as_mut()
                    && self.intercept.release((*x, *y))
                {
                    interceptor.toggle();
                }
                match screen.view.release((*x, *y)) {
                    Some(view::Action::Play) => self.login(ctx),
                    Some(view::Action::Close) => ctx.state.exit = Some(Exit::Quit),
                    None => {}
                }
            }
            Event::Click { x, y } if screen.view.input_contains((*x, *y)) => {
                ctx.state.focus = Some(Focus::new(NAME, FIELD, screen.view.text()));
            }
            Event::Submit { focus } if focus.is(NAME, FIELD) => {
                screen.view.set_text(focus.text.clone());
                if screen.view.can_play() {
                    self.login(ctx);
                }
            }
            Event::Cancel { focus } if focus.is(NAME, FIELD) => screen.view.set_text(focus.text.clone()),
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
        screen.view.draw(&mut frame.overlay, &mut state.text, &state.assets, white, (w, h), focused);
        if let Some(interceptor) = self.interceptor.as_ref() {
            self.intercept.draw(&mut frame.overlay, &mut state.text, white, w as f32, interceptor.state());
        }
    }
}
