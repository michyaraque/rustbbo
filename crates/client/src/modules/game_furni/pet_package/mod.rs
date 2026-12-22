mod form;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{OpenPetPackage, OpenPetPackageRequested, OpenPetPackageResult};
use proto::wire::{Reader, WireResult};
use render::Quad;

use self::form::{Caret, Click, PET_IMAGE, PET_IMAGE_SIZE};
use super::dialog::Dialog;
use super::picture::{Picture, PicturePainter};
use crate::content::pet_names::name_error;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_pet_package";
const NAME_FIELD: &str = "pet_name";
const PET_SCALE: i32 = 64;
const ALERT_TITLE: &str = "${widgets.petpackage.alert.petname.title}";
const NAME_MISSING: &str = "${catalog.alert.petname.short}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Naming,
    Sent,
}

struct Package {
    object_id: i32,
    picture: Option<Picture>,
    name: String,
    request: Request,
    dialog: Dialog,
}

#[derive(Default)]
pub struct PetPackages {
    package: Option<Package>,
    painter: PicturePainter,
    image: Vec<Quad>,
    drawn_epoch: Option<u64>,
}

impl ModuleDef<Client> for PetPackages {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Naming the pet found inside a pet package")
        .deps(&["game_furni"])
        .packets(&["OpenPetPackageRequested", "OpenPetPackageResult"])
        .layer(95);
}

fn alert(ctx: &mut Ctx, summary: String) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: ALERT_TITLE.into(), summary }));
}

fn is_focused(state: &State) -> bool {
    state.focus.as_ref().is_some_and(|focus| focus.is(NAME, NAME_FIELD))
}

impl PetPackages {
    fn hide(&mut self, state: &mut State) {
        self.package = None;
        if is_focused(state) {
            state.focus = None;
        }
    }

    fn requested(&mut self, ctx: &mut Ctx, request: OpenPetPackageRequested) {
        self.hide(ctx.state);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let picture = request.figure.map(|mut figure| {
            figure.custom_parts.clear();
            Picture::Pet { figure, scale: PET_SCALE }
        });
        let mut window = form::build(&boot.content.ui.gifts, picture.as_ref());
        window.center(ctx.state.screen.size());
        self.drawn_epoch = None;
        self.package = Some(Package {
            object_id: request.object_id,
            picture,
            name: String::new(),
            request: Request::Naming,
            dialog: Dialog::open(window, ctx.state),
        });
    }

    fn answered(&mut self, ctx: &mut Ctx, result: &OpenPetPackageResult) {
        let Some(package) = self.package.as_mut().filter(|package| package.request == Request::Sent) else { return };
        package.request = Request::Naming;
        let error = ctx.state.boot.as_ref().and_then(|boot| name_error(&boot.gamedata.texts, result.status, &result.info));
        match error {
            Some(error) => alert(ctx, error),
            None => self.hide(ctx.state),
        }
    }

    fn pick(&mut self, ctx: &mut Ctx) {
        let Some(package) = self.package.as_mut().filter(|package| package.request == Request::Naming) else { return };
        if package.name.is_empty() {
            return alert(ctx, NAME_MISSING.into());
        }
        package.request = Request::Sent;
        ctx.post(&OpenPetPackage { object_id: package.object_id, name: package.name.clone() });
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "OpenPetPackageRequested" => self.requested(ctx, OpenPetPackageRequested::parse(r)?),
            "OpenPetPackageResult" => self.answered(ctx, &OpenPetPackageResult::parse(r)?),
            _ => {}
        }
        Ok(())
    }
}

impl Module<Client> for PetPackages {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } | Event::RoomLeft = event {
            return self.hide(ctx.state);
        }
        let Some(package) = self.package.as_mut() else { return };
        match package.dialog.clicked(&ctx.state.ui, event).and_then(|path| form::classify(&path)) {
            Some(Click::Pick) => self.pick(ctx),
            Some(Click::Cancel) => self.hide(ctx.state),
            Some(Click::Input) => ctx.state.focus = Some(Focus::new(NAME, NAME_FIELD, package.name.clone())),
            None => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(package) = self.package.as_mut() else { return };
        let caret = match ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, NAME_FIELD)) {
            Some(focus) => {
                package.name.clone_from(&focus.text);
                Caret::Shown
            }
            None => Caret::Hidden,
        };
        form::show_name(&mut package.dialog.window, &package.name, caret);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(package) = self.package.as_mut() else { return };
        let state = &mut *ctx.state;
        let epoch = state.assets.epoch();
        if self.drawn_epoch != Some(epoch) {
            let picture = package.picture.as_ref().unwrap_or(&Picture::Nothing);
            let complete = self.painter.paint(state, picture, PET_IMAGE_SIZE, &mut self.image);
            self.drawn_epoch = complete.then_some(epoch);
        }
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(PET_IMAGE, &self.image)])
            .window(&mut package.dialog.window, &mut state.ui);
    }
}
