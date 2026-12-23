use std::path::Path;

use plugin_host::Fault;
use plugins::actions::Argument;
use plugins::ui::Widget;
use ui::skin::Rect;

use super::Plugins;
use super::desk::Wish;
use super::manager;
use super::manager::Summary;
use super::opened::{Opened, Unopened};
use super::running::Running;
use super::window::PluginWindow;
use crate::host::Ctx;

/// A window that was open when its plugin was loaded again.
struct Reopened {
    name: String,
    at: Rect,
    given: Argument,
}

/// The same window, as the new version draws it.
struct Drawn {
    action: usize,
    at: Rect,
    widgets: Vec<Widget>,
    wishes: Vec<Wish>,
}

struct Tried {
    plugin: Running,
    summary: Summary,
    windows: Vec<Drawn>,
    lie: Option<Fault>,
}

pub fn name_of(path: &Path) -> String {
    path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Plugins {
    /// Puts what its author has just built in the place of the version that is running, with its settings and its windows. That one
    /// goes on when the new one breaks while it starts or while it draws the windows that were open.
    pub(super) fn renew(&mut self, ctx: &mut Ctx, path: &Path, plugin: Result<Opened, Unopened>) {
        let Some(before) = self.running.iter().position(|plugin| plugin.path() == path) else { return };
        let tried = plugin.map_err(|e| e.to_string()).and_then(|opened| self.try_out(ctx, before, opened));
        let Tried { plugin, summary, windows, lie } = match tried {
            Ok(tried) => tried,
            Err(why) => return self.workbench.fail(&name_of(path), &why, ctx.time()),
        };
        self.workbench.show_lie(&name_of(path), lie.as_ref());
        self.leave(ctx, path);
        self.shelf.arrive(path.into(), Ok(summary));
        self.join(ctx, before, plugin);
        for Drawn { action, at, widgets, wishes } in windows {
            self.interface.windows.extend(PluginWindow::open(ctx, &self.running[before], action, widgets, Some(at)));
            self.grant(ctx, before, wishes);
        }
    }

    fn try_out(&mut self, ctx: &mut Ctx, before: usize, Opened { package, machine, lie }: Opened) -> Result<Tried, String> {
        let language = manager::language(ctx.state).tag();
        let summary = Summary::of(&package, &machine, language);
        let icon = package.about.icon.as_deref().and_then(|icon| package.image(icon));
        self.manager.show_icon(ctx.state, &package.about.id, icon);
        self.running[before].save(ctx);
        let (path, saved) = (self.running[before].path().to_owned(), self.running[before].saved());
        let disk = self.files.disk().clone();
        let mut plugin = Running::start(machine, path, package, language, self.shared(), (saved, disk)).map_err(|e| e.to_string())?;
        let mut windows = Vec::new();
        for Reopened { name, at, given } in self.reopened(before) {
            let Some(action) = plugin.window_named(&name) else { continue };
            let (widgets, wishes) = plugin.view(ctx, action, given, None);
            if let Some(fault) = plugin.fault() {
                return Err(fault.to_string());
            }
            windows.extend(widgets.map(|widgets| Drawn { action, at, widgets, wishes }));
        }
        Ok(Tried { plugin, summary, windows, lie })
    }

    /// The windows a plugin has open, to open them again in their place.
    fn reopened(&self, index: usize) -> Vec<Reopened> {
        let plugin = &self.running[index];
        let own = self.interface.windows.iter().filter(|window| window.plugin == plugin.about().id && window.panel.is_none());
        own.filter_map(|window| {
            let name = plugin.action(window.action)?.path();
            Some(Reopened { name, at: window.place(), given: window.given.clone() })
        })
        .collect()
    }
}
