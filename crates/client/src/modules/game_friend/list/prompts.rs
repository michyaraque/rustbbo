use proto::messages::write_id_list;

use super::chooser::RelationshipChooser;
use super::dialogs::{self, Answer, Dialog, DialogKind};
use super::notices::alert;
use super::view;
use super::{FriendList, INVITE_FIELD, NAME};
use crate::host::{Ctx, Focus};

const ROOM_INVITATION_DELAY: f32 = 6e4 / 1e3;

impl FriendList {
    pub(super) fn invite(&mut self, ctx: &mut Ctx) {
        if self.last_invite.is_some_and(|t| self.clock - t < ROOM_INVITATION_DELAY) {
            alert(ctx, "${friendlist.invite.frequentalert.title}", "${friendlist.invite.frequentalert.text}");
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ids: Vec<i32> = self.friends.selected().iter().map(|f| f.friend.id).collect();
        let texts = &boot.gamedata.texts;
        let dialog = dialogs::invite(&boot.content.ui.friend_list, ids, |k| texts.get(k).unwrap_or_default());
        self.replace_dialog(dialog);
        ctx.state.focus = Some(Focus::new(NAME, INVITE_FIELD, ""));
    }

    pub(super) fn open_remove(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let selected = self.friends.selected();
        let ids: Vec<i32> = selected.iter().map(|f| f.friend.id).collect();
        let names = selected.iter().map(|f| f.friend.name.as_str()).collect::<Vec<_>>().join(", ");
        let texts = &boot.gamedata.texts;
        let info = dialogs::remove_info(&names, |k| texts.get(k).unwrap_or_default());
        let state = &mut *ctx.state;
        let Some(window) = state.views.window(dialogs::REMOVE_VIEW, &boot.content.ui, texts, &mut state.text, &[("remove_info", info)])
        else {
            return;
        };
        self.replace_dialog(dialogs::remove(window, ids));
    }

    fn replace_dialog(&mut self, dialog: Dialog) {
        let same = |d: &Dialog| std::mem::discriminant(&d.kind) == std::mem::discriminant(&dialog.kind);
        self.dialogs.retain(|d| !same(d));
        self.dialogs.push(dialog);
    }

    pub(super) fn send_invite(&mut self, ctx: &mut Ctx, ids: &[i32], message: &str) -> bool {
        if message.is_empty() {
            alert(ctx, "${friendlist.invite.emptyalert.title}", "${friendlist.invite.emptyalert.text}");
            return false;
        }
        self.last_invite = Some(self.clock);
        ctx.send("SendRoomInvite", |w| {
            write_id_list(w, ids);
            w.str(message);
        });
        true
    }

    pub(super) fn dialog_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(index) = self.dialogs.iter().rposition(|d| d.window.contains(x, y)) else { return false };
        let answer = self.dialogs[index].window.hit(x, y).and_then(|p| dialogs::answer(&p));
        let kind = self.dialogs[index].kind.clone();
        match (answer, kind) {
            (Some(Answer::Cancel), _) => {
                self.dialogs.remove(index);
            }
            (Some(Answer::Ok), DialogKind::Remove { ids }) => {
                ctx.send("RemoveFriend", |w| write_id_list(w, &ids));
                self.dialogs.remove(index);
            }
            (Some(Answer::Ok), DialogKind::Invite { ids, message }) => {
                if self.send_invite(ctx, &ids, &message) {
                    self.dialogs.remove(index);
                }
            }
            (Some(Answer::Message), DialogKind::Invite { message, .. }) => {
                ctx.state.focus = Some(Focus::new(NAME, INVITE_FIELD, message));
            }
            _ => {}
        }
        true
    }

    pub(super) fn open_chooser(&mut self, ctx: &Ctx, id: i32) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let row = view::friend_row_name(id);
        let Some(region) = self.window.as_ref().and_then(|w| w.rect_at(&[&row, view::RELATIONSHIP_REGION])) else { return };
        self.chooser = Some(RelationshipChooser::at(&boot.content.ui.friend_list, id, (region.x, region.y)));
    }
}
