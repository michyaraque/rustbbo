use super::Inventory;
use crate::host::{Ctx, Event};
use crate::session::recycler::{RecycledItem, RecyclerEvent};

impl Inventory {
    pub(super) fn follow_recycler(&mut self, ctx: &mut Ctx) {
        ctx.state.recycling.trading = self.trading.sub_view || self.wired.sub_view;
        if self.recycler_seen == Some(ctx.state.recycling.revision()) {
            return;
        }
        self.recycler_seen = Some(ctx.state.recycling.revision());
        let locked = ctx.state.recycling.locked();
        self.recycled = self.items.iter().filter(|item| locked.contains(&item.id)).map(|item| item.ref_id).collect();
        self.recycler_runs = ctx.state.recycling.is_running();
        self.rebuild_thumbs();
    }

    pub(super) fn recycler_event(&mut self, ctx: &mut Ctx, event: &RecyclerEvent) {
        let &RecyclerEvent::Pick { slot } = event else { return };
        let group = self.groups.get(self.selected);
        let item = group.and_then(|group| group.items.iter().find(|item| item.recyclable && !self.is_locked(item.ref_id)));
        let item = item.map(|item| RecycledItem {
            id: item.id,
            type_id: item.type_id,
            wall: item.wall,
            extra: if item.wall { item.data.state.clone() } else { item.extra.to_string() },
        });
        if let Some(item) = &item {
            ctx.state.recycling.lock(item.id);
        }
        ctx.emit(Event::Recycler(RecyclerEvent::Picked { slot, item }));
    }

    pub(super) fn recyclable_count(&self, index: usize) -> usize {
        self.groups[index].items.iter().filter(|item| item.recyclable && !self.is_locked(item.ref_id)).count()
    }
}
