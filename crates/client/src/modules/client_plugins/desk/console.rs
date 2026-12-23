use plugins::api::ConsoleHost;

use super::Desk;

impl ConsoleHost for Desk<'_, '_> {
    fn log(&mut self, text: &str) {
        self.kept.diary.log(&self.package.about.id, text, self.ctx.time());
    }
}
