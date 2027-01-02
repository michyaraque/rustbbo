# Reference

Everything the API has. These pages are written from the code, so they are never behind it.

| Page | What it has |
|---|---|
| [Calls](reference/calls.md) | 358 calls in 43 areas: what you can ask of the client |
| [Events](reference/events.md) | 134 events: what you can listen to, change and stop |
| [Places and attributes](reference/places.md) | where a method appears and what goes over a struct or a field |
| [Windows and drawings](reference/interface.md) | the controls of a window and what is drawn over the room |
| [Things](reference/things.md) | users, furni, rooms, looks…: their fields and what can be done with them |
| [Choices](reference/choices.md) | 59 enums: sounds, keys, bubbles, windows… |
| [Permissions](reference/permissions.md) | 33 permissions and what needs each one |
| [Messages](reference/messages.md) | 1246 messages between the client and the hotel |
| [The pretend client](reference/testing.md) | what the tests of a plugin can do and ask |

## Areas

| Area | What it is |
|---|---|
| [Avatar](reference/calls.md#avatar) | The avatars of the room, by their place in it: `user.index`. |
| [Camera](reference/calls.md#camera) | The view of the room. |
| [Chat](reference/calls.md#chat) | The chat of the room. |
| [Clipboard](reference/calls.md#clipboard) | The clipboard of the computer. |
| [Clock](reference/calls.md#clock) | The time. |
| [Collectibles](reference/calls.md#collectibles) | Your collectibles. |
| [Console](reference/calls.md#console) | What the author of the plugin reads while they try it. |
| [Friends](reference/calls.md#friends) | Your friends. |
| [Furniture](reference/calls.md#furniture) | The furni of the room. |
| [Groups](reference/calls.md#groups) | The groups. The answers of the hotel arrive later as events. |
| [Hotel](reference/calls.md#hotel) | The hotel where the client is. |
| [Inventory](reference/calls.md#inventory) | What you have. Each part is asked to the hotel the first time you want it: until it arrives the list is empty. |
| [Keyboard](reference/calls.md#keyboard) | The keyboard. |
| [Looks](reference/calls.md#looks) | The clothes and the wardrobe. |
| [Market](reference/calls.md#market) | The marketplace, where players sell to each other. A plugin can look but never buy nor sell. |
| [Me](reference/calls.md#me) | Your avatar. |
| [MoodLight](reference/calls.md#moodlight) | The dimmer of the room where you are. It only answers when there is one and you may use it. |
| [MyRoom](reference/calls.md#myroom) | The room where you are, when it is yours. In the rooms of others nothing happens. |
| [Navigator](reference/calls.md#navigator) | The navigator, which finds rooms. |
| [Notifications](reference/calls.md#notifications) | The notifications of the corner and the alerts. |
| [Packets](reference/calls.md#packets) | The messages between the client and the hotel. Use it only for what the rest of the API does not reach. |
| [Pets](reference/calls.md#pets) | The care and the orders of the pets of the room. |
| [Pointer](reference/calls.md#pointer) | The pointer of the mouse. |
| [Progress](reference/calls.md#progress) | Your achievements, quests, daily tasks and tracks of prizes. |
| [Purse](reference/calls.md#purse) | Your money. A plugin can see it but never spend it. |
| [Random](reference/calls.md#random) | Chance. |
| [Room](reference/calls.md#room) | The room where you are. |
| [Scenery](reference/calls.md#scenery) | How you see the room. Nobody else sees it, and everything goes back when the plugin stops. |
| [Shop](reference/calls.md#shop) | The shop. A plugin can look and open the window that asks whether to buy, but only the player can accept it. |
| [SnowWar](reference/calls.md#snowwar) | The SnowWar game. |
| [Sounds](reference/calls.md#sounds) | The sounds of the client and the music of the room. |
| [Storage](reference/calls.md#storage) | Files of the plugin, for what is too large for its settings. They live in its own folder and have a common limit of 8 MB. |
| [Theme](reference/calls.md#theme) | The colours of the client. Everything goes back to how it was when the plugin stops. |
| [Trade](reference/calls.md#trade) | The trade with another user. `user.trade()` asks somebody for one. |
| [Users](reference/calls.md#users) | The users of the room and their profiles. |
| [Web](reference/calls.md#web) | Pages of the internet. Only those of the hosts written in the permission `web` of its `Cargo.toml`, with `https`, and only with the methods and headers it lists there. |
| [Windows](reference/calls.md#windows) | The windows and the questions. |
| [Wired](reference/calls.md#wired) | The wired of the room. |
| [Client](reference/calls.md#client) | Client settings and behaviours. Changes the player makes to settings win over plugin overrides. |
| [FloorEditor](reference/calls.md#flooreditor) | The editor of the floor of the room. `Page::FloorEditor` opens it. |
| [FriendBar](reference/calls.md#friendbar) | The bar with your friends, at the bottom. Everything goes back to how it was when the plugin stops. |
| [Ai](reference/calls.md#ai) | The AI of the services the player has connected. What it can do is what the plugin lets it: its methods with `#[tool]` and the groups of each talk. The plugin never sees a key. |
| [Plugins](reference/calls.md#plugins) | The shop of plugins of the client. |
