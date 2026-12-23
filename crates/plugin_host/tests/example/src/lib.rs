use plugins::prelude::*;

#[plugin]
struct Example {
    stand_still: bool,
    word: String,
    #[default(80)]
    light: u8,
}

#[events]
impl Events for Example {
    fn walk(&mut self, step: &mut Walk) {
        if self.stand_still {
            step.cancel();
        }
    }

    fn chat(&mut self, line: &mut Line) {
        if !self.word.is_empty() && line.contains(&self.word) {
            Sound::CuckooClock.play();
        }
    }
}

#[actions]
impl Example {
    /// Stops walking, or walks again.
    #[key(Key::F6)]
    #[command("still")]
    fn toggle_still(&mut self) {
        self.stand_still = !self.stand_still;
    }

    #[menu(Menu::User, "Copy the look")]
    #[command("clone")]
    fn copy_look(&mut self, user: User) {
        Me.wear(&user.look);
    }

    #[command("break")]
    fn stop_working(&mut self) {
        panic!("on purpose");
    }

    #[command("forever")]
    fn never_end(&mut self) {
        while self.light > 0 {
            self.light = self.light.max(1);
        }
    }

    #[window("Example", width = 320)]
    #[command("example")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.tab("Protection", |ui| {
            ui.toggle("Stand still", &mut self.stand_still);
            ui.input("Ring when they say", &mut self.word);
        });
        ui.tab("Room", |ui| {
            ui.slider("Light", &mut self.light, 0..=255);
            if ui.button("Reset").clicked() {
                self.light = 80;
            }
        });
    }
}
