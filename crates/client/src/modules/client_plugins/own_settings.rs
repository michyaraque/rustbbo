use plugins::actions::{Argument, Place};

use super::Plugins;
use super::interface::{Seat, View};
use super::roster::running_named;
use super::window::Embedded;
use crate::host::{Ctx, Event, Frame};

const WIDTH: i32 = 474;

impl Plugins {
    /// Follows the page of the plugin that is open in the manager, whose settings are drawn by the plugin itself.
    pub(super) fn settle_own_settings(&mut self, ctx: &mut Ctx) {
        let wanted = self.manager.open_plugin().and_then(|id| {
            let index = self.index_of(id).filter(|&index| self.running[index].is_well())?;
            let action = self.running[index].actions().iter().position(|action| action.places.contains(&Place::Settings))?;
            Some((index, action))
        });
        let current = self.interface.own_settings.as_ref().and_then(|view| Some((self.index_of(&view.plugin)?, view.action)));
        if wanted != current {
            if let Some(view) = self.interface.own_settings.take() {
                view.leave(ctx);
            }
            self.interface.own_settings =
                wanted.map(|(plugin, action)| Embedded::new(self.running[plugin].cover(), action, Argument::Nothing, WIDTH));
        }
        self.touch(ctx, View::Inside(Seat::OwnSettings), None);
    }

    /// Gives the plugin what the player does over its own settings, and says whether it was there.
    pub(super) fn touches_own_settings(&mut self, ctx: &mut Ctx, event: &Event) -> bool {
        let Some((name, at)) = self.manager.touched_settings(ctx, event) else { return false };
        let view = self.interface.own_settings.as_mut();
        let outcome = match *event {
            Event::Press { x, .. } => view.and_then(|view| view.press(&name, at, x as i32)),
            Event::Click { .. } => view.and_then(|view| view.click(ctx, &name, at)),
            _ => None,
        };
        if let Some(outcome) = outcome {
            self.react(ctx, View::Inside(Seat::OwnSettings), outcome);
        }
        true
    }

    pub(super) fn draw_manager(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let mut bitmaps = Vec::new();
        if let Some(view) = &mut self.interface.own_settings
            && let Some(plugin) = running_named(&self.running, &view.plugin)
        {
            bitmaps = view.bitmaps(ctx, plugin.cover());
            if let Some((node, revision)) = view.node(ctx) {
                self.manager.show_settings(ctx, node, revision);
            }
        }
        self.manager.draw(ctx, frame, &bitmaps);
        if let Some(view) = &mut self.interface.own_settings {
            view.draw_popup(ctx, frame);
        }
    }
}
