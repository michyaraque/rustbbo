use proto::messages::write_decline;
use ui::window::Window;

use super::links::{self, Link};
use super::model::{RequestState, TabId};
use super::notices::variable;
use super::view::{Click, Field};
use super::web_popup::WebPage;
use super::{EMBEDDED_MINIMAIL, FILTER_FIELD, FriendList, NAME, QUERY_FIELD};
use crate::host::{Ctx, Event, Focus, FriendListAction, MessengerAction};

impl FriendList {
    pub(super) fn publish(&self, ctx: &mut Ctx) {
        ctx.state.friends = self.friends.all().map(|f| (f.friend.id, f.friend.clone())).collect();
    }

    fn open_with(&mut self, tab: TabId) {
        if !self.initialized {
            return;
        }
        self.visible = true;
        if self.tabs.selected() != Some(tab) {
            self.tabs.toggle(Some(tab));
        }
        if tab == TabId::Requests {
            self.requests_opened = true;
        }
        self.dirty = true;
    }

    pub(super) fn toggle(&mut self, ctx: &mut Ctx, action: FriendListAction) {
        match action {
            FriendListAction::Toggle => {
                if let Some(id) = self.window.as_ref().filter(|_| self.visible).map(Window::id)
                    && ctx.state.ui.hidden_by_others(id)
                {
                    return ctx.state.ui.activate(id);
                }
                if self.visible {
                    self.visible = false;
                } else {
                    let tab = if self.requests.open_count() > 0 { TabId::Requests } else { TabId::Friends };
                    self.open_with(tab);
                }
                let state = if self.visible { "open" } else { "close" };
                ctx.send("EventLog", |w| {
                    w.str("Toolbar").str("FRIENDLIST").str(state).str("").int(0);
                });
            }
            FriendListAction::OpenSearch if self.visible && self.tabs.selected() == Some(TabId::Search) => self.visible = false,
            FriendListAction::OpenSearch => {
                self.open_with(TabId::Search);
                ctx.state.focus = Some(Focus::new(NAME, QUERY_FIELD, self.query.text.clone()));
            }
            FriendListAction::AcceptRequest(id) => {
                self.accept(ctx, id);
                self.dirty = true;
            }
            FriendListAction::DeclineRequest(id) => {
                self.decline(ctx, id);
                self.dirty = true;
            }
        }
    }

    pub(super) fn follow_link(&mut self, ctx: &mut Ctx, link: &str) {
        let own_id = ctx.state.me.as_ref().map_or(0, |me| me.id);
        let Some(link) = links::parse(link, own_id) else { return };
        self.open_with(TabId::Friends);
        if let Some(id) = self.window.as_ref().map(Window::id) {
            ctx.state.ui.activate(id);
        }
        if let Link::Chat(id) = link {
            ctx.emit(Event::Messenger(MessengerAction::Start(id)));
        }
    }

    pub(super) fn handle(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Relationship(id) => return self.open_chooser(ctx, id),
            Click::Close => self.visible = false,
            Click::Tab(tab) => {
                if self.requests_opened {
                    self.requests.clear(true);
                }
                self.tabs.toggle(Some(tab));
                if self.tabs.selected() == Some(TabId::Requests) {
                    self.requests_opened = true;
                }
                self.scroll = 0;
            }
            Click::Category(id) => {
                if let Some(c) = self.friends.category_mut(id) {
                    let open = !c.open;
                    c.set_open(open);
                }
            }
            Click::SelectAll(id) => {
                let filter = self.filter.clone();
                if let Some(c) = self.friends.category_mut(id) {
                    let all = c.friends.iter().all(|f| f.selected);
                    for f in c.friends.iter_mut().filter(|f| filter.is_empty() || f.friend.name.to_lowercase().contains(&filter)) {
                        f.selected = !all;
                    }
                }
            }
            Click::Page(id, page) => {
                if let Some(c) = self.friends.category_mut(id) {
                    c.page = page;
                }
            }
            Click::Friend(id) => {
                if let Some(f) = self.friends.find_mut(id).filter(|f| f.friend.id > 0) {
                    f.selected = !f.selected;
                }
            }
            Click::Chat(id) => ctx.emit(Event::Messenger(MessengerAction::Start(id))),
            Click::Follow(id) => {
                ctx.send("FollowFriend", |w| {
                    w.int(id);
                });
                ctx.send("EventLog", |w| {
                    w.str("Navigation").str("Friend List").str("go.friendlist").str("").int(0);
                });
            }
            Click::Profile(id) => ctx.send("GetExtendedProfile", |w| {
                w.int(id).bool(true);
            }),
            Click::Minimail => {
                let recipients: Vec<i32> = self.friends.selected().iter().map(|f| f.friend.id).collect();
                if !recipients.is_empty() && !variable(ctx, EMBEDDED_MINIMAIL) {
                    self.web_popup.open(ctx, &WebPage::Compose { recipients });
                }
            }
            Click::Home => {
                let home = self.friends.selected().first().map(|f| WebPage::Home { id: f.friend.id, name: f.friend.name.clone() });
                if let Some(home) = home {
                    self.web_popup.open(ctx, &home);
                }
            }
            Click::EditCategories => self.web_popup.open(ctx, &WebPage::Preferences),
            Click::Invite => self.invite(ctx),
            Click::OpenFilter => {
                self.filter_field = Some(Field { text: String::new(), focused: true });
                ctx.state.focus = Some(Focus::new(NAME, FILTER_FIELD, ""));
            }
            Click::FilterField => {
                let text = self.filter_field.as_ref().map(|f| f.text.clone()).unwrap_or_default();
                ctx.state.focus = Some(Focus::new(NAME, FILTER_FIELD, text));
            }
            Click::ClearFilter => {
                self.filter_field = None;
                self.filter.clear();
            }
            Click::Remove => self.open_remove(ctx),
            Click::Accept(id) => self.accept(ctx, id),
            Click::Decline(id) => self.decline(ctx, id),
            Click::AcceptAll => self.accept_all(ctx),
            Click::DeclineAll => {
                ctx.send("DeclineFriend", |w| write_decline(w, &[]));
                for r in self.requests.list.iter_mut().filter(|r| !matches!(r.state, RequestState::Accepted | RequestState::Declined)) {
                    r.state = RequestState::Declined;
                    ctx.emit(Event::FriendRequestAnswered { id: r.id });
                }
            }
            Click::SearchField => ctx.state.focus = Some(Focus::new(NAME, QUERY_FIELD, self.query.text.clone())),
            Click::SearchButton => self.search_avatar(ctx),
            Click::AskFriend(id) => self.ask(ctx, id),
        }
        self.dirty = true;
    }
}
