use plugins::prelude::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Choice)]
enum Who {
    #[default]
    Everybody,
    OnlyMyFriends,
    #[label("Nobody at all")]
    Nobody,
}

#[view("card.html")]
struct Card;

#[plugin]
struct Interface {
    is_on: bool,
    name: String,
    secret: String,
    notes: String,
    #[default(40)]
    light: u8,
    #[default(0.5_f32)]
    speed: f32,
    who: Who,
    #[default(Sound::Respect)]
    sound: Sound,
    #[default(Color::ORANGE)]
    color: Color,
    clicks: u32,
    friends: Vec<String>,
}

#[events]
impl Events for Interface {
    fn page_opening(&mut self, window: &mut Opening) {
        if self.is_on && window.page == Page::Catalog {
            window.cancel();
        }
    }

    fn answered(&mut self, answer: &Answered) {
        if answer.is_yes_to("Do you want another click?") {
            self.clicks += 1;
        }
    }

    fn page_opened(&mut self, window: &Opened) {
        Notifications.show(format!("{} is open", window.page.name()));
    }
}

#[actions]
impl Interface {
    /// Shows every widget.
    #[window("Every widget", width = 420)]
    #[command("widgets")]
    #[toolbar("icon.png", "Every widget", count = self.clicks)]
    fn widgets(&mut self, ui: &mut Ui) {
        ui.tab("Controls", |ui| self.controls(ui));
        ui.tab("Pictures", |ui| self.pictures(ui));
        ui.tab("Lists", |ui| self.lists(ui));
        ui.tab("My view", |ui| {
            ui.view(|card: &mut Card| {
                card.who.text(if self.name.is_empty() { "Nobody" } else { &self.name });
                card.word.input(&mut self.name);
                card.still.toggle(&mut self.is_on);
                card.more.show(self.is_on);
                if card.go.clicked() {
                    self.clicks += 1;
                }
            });
        });
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.title("Values");
        ui.toggle("Warn me when somebody enters", &mut self.is_on).tip("It also plays a sound");
        ui.input("Name", &mut self.name).placeholder("Write a name").longest(16);
        ui.input("Password", &mut self.secret).password();
        ui.input("Notes", &mut self.notes).lines(3).placeholder("What you want to remember");
        ui.slider("Light", &mut self.light, 0..=255);
        ui.slider("Speed", &mut self.speed, 0.0..=1.0).step(0.05);
        ui.choice("Sound", &mut self.sound);
        ui.radio("Who can see it", &mut self.who);
        ui.color("Colour", &mut self.color);
        ui.progress("Done", self.speed);
        ui.separator();
        ui.row(|ui| {
            if ui.button("Play").tip("Plays the sound").clicked() {
                self.sound.play();
                self.clicks += 1;
            }
            if ui.button("Start again").confirm("Do you want to put everything as it was?").clicked() {
                *self = Self::default();
            }
            ui.enabled(self.is_on, |ui| _ = ui.button("Only when on").clicked());
        });
    }

    fn pictures(&mut self, ui: &mut Ui) {
        let look = Look { figure: "hd-180-1.ch-210-66.lg-270-82.sh-290-91.hr-100-61".into(), gender: Gender::Male };
        ui.row(|ui| {
            ui.avatar(&look);
            ui.avatar(&look).facing(Direction::South);
            ui.avatar(&look).head();
            ui.image(image!("icon.png")).tip("A picture of the plugin");
            ui.furni_icon("throne");
            ui.badge("ADM");
        });
        ui.group("A box with a title", |ui| {
            ui.text("A long paragraph that does not fit in one line and goes on in the next one, as many times as it needs.");
            ui.text("Something that matters less.").small();
            ui.text("Something that went wrong.").bold().color(Color::RED);
            ui.text("In the middle").centred();
            _ = ui.link("A link to somewhere").clicked();
        });
    }

    fn lists(&mut self, ui: &mut Ui) {
        ui.list(150, |ui| {
            for number in 1..=12 {
                ui.id(number, |ui| {
                    ui.row(|ui| {
                        ui.text(format!("{number} users in the room"));
                        if ui.button("Forget").clicked() {
                            self.clicks += number;
                        }
                    });
                });
            }
        });
        ui.grid(3, |ui| {
            for name in ["One", "Two", "Three", "Four", "Five"] {
                ui.group(name, |ui| _ = ui.text("Cell"));
            }
        });
    }

    #[command("tall")]
    #[window("Tall", width = 300)]
    fn tall(&mut self, ui: &mut Ui) {
        for number in 1..=40 {
            ui.text(format!("Line {number}"));
        }
    }

    #[command("sizes")]
    #[window("Sizes", width = 260, height = 240, resizable = true)]
    fn sizes(&mut self, ui: &mut Ui) {
        self.controls(ui);
    }

    /// Forgets the friends.
    #[command("forget")]
    #[confirm("Do you want to forget everything?")]
    fn forget(&mut self) {
        self.friends.clear();
    }

    /// Adds a friend.
    #[command("add")]
    #[ask("Who do you want to add?")]
    fn add(&mut self, name: String) {
        Notifications.show_with(&format!("{name} is here"), NotificationPicture::Image(image!("icon.png")));
        self.friends.push(name);
    }

    #[command("another")]
    fn another(&mut self) {
        Windows.confirm("Do you want another click?");
    }

    #[command("paint")]
    fn paint(&mut self) {
        Theme.window_color(Some(self.color));
        Theme.window_opacity(80);
        Theme.header_color(Some(self.color));
        Theme.bar_color(Some(self.color));
        Theme.bar_opacity(60);
    }

    #[command("pages")]
    fn pages(&mut self, name: String) {
        if let Some(page) = Page::ALL.iter().find(|page| page.name().eq_ignore_ascii_case(&name)) {
            if page.is_open() { page.close() } else { page.open() }
        }
    }

    #[menu(Menu::User, "Count one more", if self.clicks < 1000 && !user.name.is_empty())]
    #[command("count")]
    fn count(&mut self, user: User) {
        self.clicks += user.name.len() as u32;
    }

    #[menu(Menu::Furni, "Remember its number")]
    #[menu(Menu::Pet, "Remember its place")]
    #[menu(Menu::Me, "Count me")]
    fn remember(&mut self, words: String) {
        self.notes = words;
    }

    #[panel(Panel::Furni, "Number")]
    fn about_furni(&mut self, ui: &mut Ui, furni: Furni) {
        ui.text(format!("This is the furni {}", furni.id));
    }

    #[tab(Page::Settings, "Interface")]
    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        self.controls(ui);
    }

    #[panel(Panel::User, "Notes")]
    fn about_user(&mut self, ui: &mut Ui, user: User) {
        ui.text(format!("{} has {} clicks", user.name, self.clicks));
        ui.input("", &mut self.notes);
    }

    #[panel(Panel::Side, "Clicks", if self.is_on)]
    fn side(&mut self, ui: &mut Ui) {
        ui.text(format!("{} clicks", self.clicks));
    }

    #[overlay]
    fn marks(&mut self, over: &mut Overlay) {
        over.tile((4, 5)).paint(self.color).opacity(50);
        over.tile((4, 5)).text("Here").background(Color::BLACK);
        if let Some(me) = Me.user() {
            over.user(&me).text("You").color(Color::GREEN);
            over.user(&me).line_to(Anchor::Tile(Tile { x: 4, y: 5 })).color(self.color).width(2);
        }
        over.corner(Corner::TopLeft).image(image!("icon.png"));
    }
}
