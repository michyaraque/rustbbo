use super::Plugins;
use super::manager::name_of;
use crate::assistant::Doing;
use crate::host::Ctx;

impl Plugins {
    pub(super) fn show_assistant(&self, ctx: &mut Ctx) {
        let doing = self.running.iter().find_map(|plugin| {
            let (since, progress) = plugin.talks().progress()?;
            let about = plugin.about();
            Some(Doing { plugin: about.id.clone(), name: name_of(ctx.state, about), since, progress })
        });
        ctx.state.assistant.does(doing);
    }

    pub(super) fn stop_assistant(&mut self, plugin: &str) {
        if let Some(index) = self.index_of(plugin) {
            self.running[index].stop_talks();
        }
    }

    pub(super) fn forget_talks(&mut self, plugin: &str) {
        if let Some(index) = self.index_of(plugin) {
            self.running[index].forget_talks();
        }
    }
}
