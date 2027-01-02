# Deviations

The client is a 1:1 port of the original HTML5 client, called the reference here. This page lists, one by one, what it
does differently on purpose. Anything that differs and is not here is a mistake.

A deviation comes from the user asking for it, or from the reference giving a bad experience (rules 17 and 23 of
`CLAUDE.md`). It is the smallest change that does the job, and the hotel only receives messages the reference could send.

Each entry says:

- **Here**: what this client does.
- **Reference**: what the original does.
- **Option**: how the player changes it, when they can.
- **Code**: where it lives, when the name helps to find it.

To add one, write its entry in the area it belongs to, in the same commit as the change.

- [Windows](#windows)
- [Texts and pictures](#texts-and-pictures)
- [Login, start and exit](#login-start-and-exit)
- [Settings, updates and the program](#settings-updates-and-the-program)
- [Hotel view and first steps](#hotel-view-and-first-steps)
- [Bars, purse and toolbar](#bars-purse-and-toolbar)
- [Room](#room)
- [Avatars and menus](#avatars-and-menus)
- [Furni](#furni)
- [Chat](#chat)
- [Navigator](#navigator)
- [Shop and warehouse](#shop-and-warehouse)
- [Inventory and trading](#inventory-and-trading)
- [Collectibles](#collectibles)
- [Friends, groups and profiles](#friends-groups-and-profiles)
- [Quests, competitions and games](#quests-competitions-and-games)
- [Moderation](#moderation)
- [Wired](#wired)
- [Plugins](#plugins)
- [What the hotel is told](#what-the-hotel-is-told)
- [Under test](#under-test)

## Windows

### Windows are always inside the game

- **Here**: a window that can be dragged is kept whole inside the game when it opens, when it is dragged and when the
  game changes size. Minimising the client leaves the windows where they were.
- **Reference**: windows can end outside the screen.
- **Code**: `WindowPainter::window`, `Window::keep_inside`.

### The breeds of a nest stay in their list

- **Here**: on a low screen, the pictures of the breeds are cut where the list ends, like its texts.
- **Reference**: they are drawn over the buttons under the list.
- **Code**: `list_breeds` in `game_pet::breeding::nest`.

### The edge of the bubbles of the Ubuntu style

- **Here**: the pieces of the border meet, with the size they have in the picture.
- **Reference**: `habbo_skin_bubble_7_xml` puts the three pieces of the right side at different distances and squeezes the others,
  so the border is broken at the corners.
- **Code**: `views/skin/skins/skin_bubble_7.css`, which `layout_views` leaves as it is (`MENDED_SKINS`).

### The pointer of the bubbles

- **Here**: it is seen whole, over what is beside the bubble.
- **Reference**: the bubble cuts it where it ends, so it loses its point.
- **Code**: `tag::POINTER` in `ui::paint`.

### The title of the window of the keyboard controls

- **Here**: the window grows until its title is read whole. A title that is still too long ends with "...".
- **Reference**: the width only depends on the keys, so the button at the right covers the end of a long title, such as "Controles do
  teclado".
- **Code**: `width_for_title` in `game_wired/dialogs/keyboard.rs`.

### Clicking a user and walking behind them

- **Here**: with the room's wired click option, or a plugin calling `Pointer.turn_on_walk_behind_users()`, a click selects the
  user, opens their information and walks to the tile behind, without their menu, and their name does not appear under the pointer.
  The plugin override affects users only; server updates are remembered and `Pointer.turn_off_walk_behind_users()` restores the
  latest one without changing the furni click setting or showing a wired notification.
- **Reference**: it calls the wired option game mode (`HabboUserDefinedRoomEvents.isGameMode`) and nothing reads it, so the click
  is as always. There is no plugin API.
- **Code**: `wired::clicks`, `State::is_playing_game`, `Pointer`.

### The values of a highlighted variable

- **Here**: the bubbles with the value over each user and furni belong to the room, so every window, menu and card is seen over them.
- **Reference**: `VariableInfoBubbleView` puts them among the windows and brings them to the front, so they cover the window where the
  variable was chosen.
- **Code**: `game_wired::menu::bubbles`.

### The inspector of the wired while its variables are asked again

- **Here**: the values that are already shown stay until the new ones arrive.
- **Reference**: the whole window says that it is loading for a moment, such as when "Give variable" is clicked.
- **Code**: `Phase::Refreshing` in `game_wired/menu/inspection.rs`.

### Windows that open centred

These windows open in the centre the first time instead of at a fixed place:

| Window | Reference |
|---|---|
| Achievements, daily tasks | at the top (20 px), and at the position of the layout |
| Shop | `DEFAULT_VIEW_LOCATION_LARGE` (100, 5) |
| Wired creator tools | (36, 35) |
| Inventory | (120, 150) |
| Navigator, keeping its saved height and left pane | the saved x and y, or (1, 1) |
| Avatar editor | `DEFAULT_LOCATION` (100, 30) |
| Room password | the position of the layout |

### The cards of the plugins can be opened

- **Here**: a card of the plugin window gets lighter under the pointer and shows the hand.
- **Reference**: it has no plugins.

### Escape closes the top window

- **Here**: Escape cancels the focused field, then a furni being placed, then presses the close button of the highest
  window that has one.
- **Reference**: Escape only works inside some fields and lists.
- **Option**: Settings, Controls.
- **Code**: `engine::keybinds`.

### A switch that is on has its knob on the right

- **Here**: a switch is green with the knob on the right when it is on, and red with the knob on the left when it is off. It is
  the picture of the reference, seen as in a mirror.
- **Reference**: the knob is on the left when it is on.
- **Code**: `MIRRORED` in `engine::assets`.

### The resize corner shows a hand

- **Here**: the corner that resizes a window shows the hand.
- **Reference**: it shows the arrow.

### Windows are HTML and CSS that travel with the client

- **Here**: layouts, composite controls, skins and the element table are converted from the XML of the reference and
  shipped with the client. Only the images are assets. `cargo run -p client --bin layout_views` checks them against the
  reference.
- **Reference**: the XML is read from the bundles of the hotel.

## Texts and pictures

### The interface keeps its size with any system scale

- **Here**: with 125, 150 or 175 % the interface has the size of the reference, but only the pixels between two are
  blended. The first window grows with the scale.
- **Reference**: it draws at resolution 1 and the browser smooths the whole picture.
- **Option**: Settings, Graphics, interface size.
- **Code**: `render::stretch`.

### A line never begins with a space

- **Here**: the spaces that do not fit at the end of a line are not drawn. What is typed in a field keeps them.
- **Reference**: they go to the next line, which is drawn out of place (`wrapParagraph`).
- **Code**: `ui::wrap::Spaces`.

### Texts that other languages cut or overlap

- **Here**: the room tools and the items of the progression and me menus are as wide as their longest text. The
  earnings title of the purse and the title of the group panel stay clear of the edge and the icon. The edit link of the
  room event grows with its text. The earnings labels wrap onto two lines. The gift text of the club center and the
  premium tip of the reward track wrap before their button.
- **Reference**: the widths are fixed, so these texts are cut or overlap.

### Drop menus end with an ellipsis

- **Here**: a chosen text that does not fit ends with an ellipsis before the arrow.
- **Reference**: it runs under the arrow.

### A double click selects a whole `$(name)`

- **Here**: from the dollar to the bracket.
- **Reference**: the selection stops at brackets, dots and underscores.

### Waiting pictures fade in

- **Here**: a picture that was waiting behind a placeholder fades in over 250 ms when it arrives.
- **Reference**: it appears at once.
- **Code**: `Placeholders::arrived`.

### Pictures in help pages

- **Here**: the blank lines that make room for a picture stay beside it when it is wider than the window.
- **Reference**: they move below it and leave a large gap.

### Searches forgive typos

- **Here**: accents, case, word order and spaces do not matter, and a word may be misspelt: one letter from four letters
  on, two from eight. Misspelt matches only appear when nothing matches better. It covers the inventory, the shop, the
  warehouse and your own and private marketplace offers. For the public marketplace, which the hotel searches, the text
  is corrected before the only request goes out, and the box shows what was searched.
- **Reference**: it looks for the exact text.
- **Code**: `client::search`.

## Login, start and exit

### The login screen

- **Here**: a centred card with the logo, a title, the field, a wide green Play button and a link that closes the
  client. It starts in the language of the computer until the player has chosen a hotel, with the field focused, and its
  prompt is `login.login_code.title`, which every hotel translates.
- **Reference**: a layout at the top left with a red Cancel and a green Play button, that starts in English with
  `connection.login.code.prompt`, which only exists in English.

### The login code can be pasted as it comes

- **Here**: surrounding spaces, percent-encoded characters and a trailing part with dots are accepted. The first three
  parts between dots give the hotel and the code.
- **Reference**: it refuses anything but three or four parts (`SsoTokenView.validateToken`).

### Login links open the client

- **Here**: a green button under the login card makes this client the program of the login links of the website. If the
  login screen is already open, the link types the code there and enters. The program that had the links before is
  remembered to give them back. Tried on Windows and Linux; on macOS it has only been compiled.
- **Reference**: it has no such button.
- **Code**: `platform::deeplink`.

### The loading screen

- **Here**: our own design, which stays until the hotel view has all its pictures or a room is entered. It never shows
  the address of the server or the names of the messages: while connecting it reads `Connecting to game`. When the hotel
  refuses the login or closes the connection, it goes away and the disconnection alert says why.
- **Reference**: it goes away when the room engine and the core are running.

### The title of the window

- **Here**: `Rustbbo <HOTEL>`, and `Rustbbo <HOTEL> | <name>` once the user is known.
- **Reference**: the same idea with its own product name (`SessionDataManager.updateDocumentTitle`).

### The disconnection alert

- **Here**: a short title, then what happened with the name and code of the reason, and a button that goes back to the
  login. When banned or with an incompatible version the button stays Ok, and goes back to the login too if nobody had
  entered yet. If the hotel runs a release this client does not have and closes the login without a reason, the alert says
  that the version is old.
- **Reference**: the whole sentence is in the title, where it is cut, and again in the text. Ok only closes the alert.

### The exit dialog

- **Here**: the logout button asks whether to close the client or go back to the login screen.
- **Reference**: the logout button restarts the client.
- **Code**: `client_exit`.

## Settings, updates and the program

### One window for every setting

- **Here**: a single window with pages, with its texts in the nine hotel languages.
- **Reference**: a dropdown that opens several panels.
- **Code**: `game_settings`.

### Editable shortcuts

- **Here**: the keys of the client can be changed. On a Mac they start with Cmd, and full screen is Ctrl Cmd F because the
  system keeps F11.
- **Reference**: its keys are fixed.
- **Option**: Settings, Controls.
- **Code**: `engine::keybinds`.

### Updates

- **Here**: the client looks for a newer version when it starts and shows a notice that can be ignored, already on the
  login screen. With a login link it waits for the answer before connecting, so the login code is not used up and the new
  version logs in with it. It asks before downloading, always asks before installing, and checks the signature of the
  package. If the first start of the new version ends badly, it offers to go back. It sends nothing about the user.
- **Reference**: a web page does not need it.
- **Option**: Settings, Updates.
- **Code**: `client_update`, `docs/updates.md`.

### Choosing the graphics card

- **Here**: a graphics card is preferred over drawing with the processor, the next one is tried when one fails, and
  drawing with the processor is limited to 30 pictures per second when the limit is Monitor, which the player is told
  once.
- **Reference**: the browser decides.
- **Option**: Settings, Graphics, graphics engine.
- **Code**: `docs/graphics.md`.

### The performance panel

- **Here**: a panel of our own at the top left, hidden at first, shown with `:debug`. The command is never sent to the
  hotel. The memory is the one of the client alone, as the task manager of each system shows it, and the processor is told
  for the whole computer and for one core, over two seconds.
- **Reference**: it has none like it.
- **Option**: Settings, Graphics, performance panel.
- **Code**: `client_stats`.

### A file with the crashes

- **Here**: `crash.log`, beside the program, keeps with their date the errors of the client, what the system closed and the
  times it ended without closing, which the next start finds out. Each one has the version, the system and the graphics card,
  and nothing of the account. The oldest ones go when it is longer than 256 KB.
- **Reference**: a page has no file of its own.
- **Code**: `shell::crashes`, `platform::faults`.

### The licences window

- **Here**: it lists the libraries this client uses (`tools/licenses.py`).
- **Reference**: it lists its own.

## Hotel view and first steps

### Promotions without texts

- **Here**: when the hotel has not published a text, it is left out, and the button to the shop says
  `generic.go_to_shop`.
- **Reference**: it shows the internal names of the texts, or an empty button.

### The button of the safety quiz

- **Here**: it opens the booklet. In slot 2 the promotion overlaps the right column and the button still does nothing.
- **Reference**: the promotion goes past the end of its slot, so the button receives no clicks.

### Choosing a name and a room

- **Here**: it waits until the hotel accepts the name, never sends the prompt as if it were the name, centres the first
  rooms and shows the name of a room whose picture is missing.
- **Reference**: it goes on without waiting, an untouched field sends the prompt, and a missing picture stops the step.

### Phone verification

- **Here**: every answer that is not a success is explained and unlocks the field.
- **Reference**: some answers, such as a wrong code, are ignored and the field stays blocked.

### Talent track

- **Here**: the texts left as placeholders ("Level title", "TASK NAME") are hidden, the picture of the level is loaded
  and the window stays inside the screen.
- **Reference**: the placeholders stay on the screen.

## Bars, purse and toolbar

### The chat input goes down into the bottom bar

- **Here**: it does so whenever it fits between the icons and the friends, and leaves the centre only as much as it
  needs.
- **Reference**: it also asks for 100 free px beside the icons and for the exact centre, and otherwise stays above the
  bar (`RoomChatInputView.updatePosition`).

### The chat input leaves the icons of the shrunken bar free

- **Here**: when the bottom bar is shrunk, the chat input begins after its last icon.
- **Reference**: it keeps 185 px for the bar whatever it shows (`BottomBarLeft.COLLAPSED_MARGIN`), so in a narrow window the
  chat input covers the icons past them.
- **Code**: `client_toolbar::bar::BottomBar::area`.

### Buttons of the purse

- **Here**: help and settings open their windows and logout opens the exit dialog.
- **Reference**: logout restarts the client and settings opens the dropdown.

### The right column in a low window

- **Here**: the boxes that would cover the information of the selected user, furni or pet are hidden until it is closed.
- **Reference**: they are drawn over it.

### Help bubbles point at their target

- **Here**: they point at the friend bar, the me menu, the purse, the room tools and the chat when they name them. The
  one of `ROOM_HISTORY_FORWARD_BUTTON` points at the forward button.
- **Reference**: every name that is not an icon of the toolbar leads to a hidden picture (`BottomBarLeft.geIcon`), and
  the forward one points at the back button.

### The help button of the chat

- **Here**: the help page opens just above the chat input, aligned with its left edge.
- **Reference**: it opens at (22, 40).

### Visited rooms

- **Here**: long names end with three dots, all begin at the left edge, and only the latest that fit above the toolbar
  are listed.
- **Reference**: long names leave the panel and keep their leading blanks.

### The name of the room stays

- **Here**: in the rooms of others, the room tools keep the name of the room and its owner over the zoom.
- **Reference**: it is only shown for a few seconds on entering.
- **Code**: `game_room::tools::title`.

## Room

### Framing the room

- **Here**: the camera frames the floor of the main group of tiles, so tiles far away, towers and stretched walls do not
  move it. Tiles that touch on the screen are one island, and islands of at least half of the largest are framed with it
  when they fit. The floor rests a little under the middle, up to 3 units, and over the chat input. An avatar on a far
  island is followed, and the room is framed again when it comes back. Hiding or showing an area does not move the view.
- **Reference**: it frames the rectangle of every floor and wall, and in a room that does not fit it only moves half of
  the way up or down.
- **Code**: `game_room::framing`, `game_room::camera`.

### The fireworks of the end of the year glow

- **Here**: the bursts, their trails and the faces of the people are of soft lights, with the colours of each avatar. The user
  prefers it to the look of the release 153.
- **Reference**: release 151 drew them so. Since 153 they are small sprites of nine colours, and the faces are hard to
  tell.
- **Code**: `game_room::year_show`.

### A zoomed out room is as smooth with lights as without them

- **Here**: at the farthest zoom the whole room is drawn at its size and reduced, whatever furni it has.
- **Reference**: one furni that gives light turns that off for the room, and only the avatars are still reduced well.
- **Code**: `scene::painter`, `render::zoom_proxy`.

### The camera belongs to the player once they move it

- **Here**: after dragging or zooming, nothing moves the room by itself. Until then the room is framed again when what is
  framed changes, also with the follow option off, such as when a wired brings the avatar from the hall.
- **Reference**: it goes on following the avatar.
- **Option**: Settings, Room, camera follow.

### Clicks through the avatar, pet and bot information windows

- **Here**: clicks pass through these windows to the room only while placing or moving something. The furniture
  information window always lets clicks through outside its controls and the wheel through everywhere.
- **Reference**: they always go through, also when nothing is being placed.
- **Code**: `Window::lets_clicks_through`.

### The queue window

- **Here**: it closes when the room is entered.
- **Reference**: it stays open when entering the same room again.

### The word filter of the room

- **Here**: the words belong to their room and hovering has its own colour.
- **Reference**: the words of the last room are still there, and hovering looks like a selection until a word is
  selected.

### Editing the sticky notes

- **Here**: the editor opens beside the clicked note.
- **Reference**: it opens at (100, 100).

### Photos of a zoomed in room

- **Here**: the photo the hotel draws has the same middle as the finder at any zoom. From double size on it is sent with the zoom
  of the photo editor, which is the largest the hotel draws.
- **Reference**: the more the room is zoomed in, the further the photo is from what the finder shows, until it is only the
  background.
- **Code**: `Area::seen_through`.

### Saving pictures tells what happened

- **Here**: a notice tells when a photo of the camera or a `:screenshot` is saved and in which folder, or why it could not be. A
  click on it opens the folder. The file of `:screenshot` is named by its date only.
- **Reference**: it says nothing, and adds the name of the room to the file.

### A window for the screenshots

- **Here**: `:screenshot` alone opens a window with the picture as it will be saved, where the player chooses what appears, takes
  it again and saves it. `:ss`, and `:screenshot` with options, save it at once.
- **Reference**: both save it at once, and the options are only written in the command.
- **Code**: `game_chat::screenshot::window`.

## Avatars and menus

### A second click closes the menu also when the name can be changed

- **Here**: clicking a user whose menu is open closes it, always.
- **Reference**: it does the same, except with the own menu while the account can change its name: it opens again.
- **Code**: `AvatarMenu::is_user_menu_of`.

### Users blocked before they come

- **Here**: a blocked user who enters the room is hidden.
- **Reference**: only the ones blocked while in the room are.

### An avatar turned on a chair stays seated

- **Here**: when a wired turns somebody who sits on a chair towards a corner, the avatar is still drawn seated, towards the
  next side.
- **Reference**: it has no picture to sit towards a corner, so it draws the avatar standing although it is still seated.
- **Code**: `Unit::facing`.

### Names while clicks go through the avatars

- **Here**: with the option on, the name of a user does not appear when the pointer passes over them. It appears with Ctrl,
  Shift or Alt held down, when clicks reach the avatar again.
- **Reference**: the clicks go through, but the name still covers what is behind.
- **Option**: Settings, Room, click through avatars.
- **Code**: `State::passes_clicks`.

### The name over the avatar under the pointer

- **Here**: the name stays while the pointer is on the avatar, whatever furni is in front of it or behind. Of several avatars one over another, it
  is the name of the nearest, and that of the next one when the pointer leaves it.
- **Reference**: each furni the pointer enters takes the name away, the avatar behind takes it from the one in front, and after 3 seconds it
  fades although the pointer has not moved. The AIR client did the last two as well; there a furni took the name away only when the
  pointer left it.
- **Code**: `game_avatar::menu::tag`.

### Turning the avatar by its effect

- **Here**: dragging an effect turns the avatar that wears it. Clicks go through the effect to what is behind.
- **Reference**: an effect cannot be dragged or clicked.
- **Code**: `Hits::first_to_drag`.

### Dancing while sitting

- **Here**: the own menu does not offer to dance while the avatar sits or lies, as it already does while riding.
- **Reference**: it offers it and nothing happens.

### Arrows in the menus

- **Here**: the avatar and pet menus show the arrows of the entries that open another list and of the one that goes back.
- **Reference**: it places them and hides them again by mistake (`ButtonMenuView.showButton`).

### Colours of the figures

- **Here**: they are read from the XML of the figure data.
- **Reference**: it reads the JSON, where the colours that look like numbers lose digits, and paints five of them wrong.
  Two are of hair: 1354, a blue that comes out almost black, and 1052, a green that comes out blue.

### Who got the seed

- **Here**: the result of breeding names the winner.
- **Reference**: it names the wrong one and leaves a mark without its text.

### A motto of several lines

- **Here**: Ctrl+Enter breaks the line of the motto that is being written in the infostand, up to its usual length. Enter alone
  saves it, as always. The hotel receives the motto with its line breaks.
- **Reference**: Ctrl+Enter saves the motto, as Enter does. Its field has a single line, so it never sends a line break, and it shows
  a motto that has them with its lines together. The AIR client had it, according to players.
- **Code**: `game_infostand::user`, `UserStand::submit`.

### The name of a friend is not taken by a bot

- **Here**: only players get the green name of a friend, so a friend has it also when a bot of the room has the same name.
- **Reference**: whoever arrives first with that name takes it. If it is a bot, nothing is shown over either of them.
- **Code**: `game_avatar::menu::friends`.

## Furni

### A ball rolls the same at any frame rate

- **Here**: its animation stops when it has been still for 41 ms, a step of the animations.
- **Reference**: it stops on the first frame in which it does not move. That is right at the 60 frames it draws, but with
  more the ball stops and starts at every tile.
- **Code**: `pushable::Rest`.

### Clicks go through the glow of a furni

- **Here**: a layer that adds light catches the mouse only where it gives at least half of its light. The rest of the
  glow, which is dark or faint, lets clicks, double clicks and names reach what is behind. The other layers of the furni
  are clicked as always, and a furni made only of light is clicked whole.
- **Reference**: the whole picture of the glow catches the mouse, also its black pixels, which nobody sees. A lamp takes
  the clicks meant for what is around it.
- **Code**: `pick::Substance`, `Painter::draw_layers`.

### The menu of a furni is as wide as its texts

- **Here**: it grows until its longest button fits, such as the ones of a group furni in Spanish.
- **Reference**: it has a fixed width, and what does not fit is cut.
- **Code**: `context_menu::buttons::widen`.

### Icons of furni without one

- **Here**: a furni whose library has no icon, such as the room backgrounds, shows the icon file of the hotel.
- **Reference**: the cell is blank.

### Wrapped presents

- **Here**: they show their own box and ribbon in the inventory, in trades, under the pointer and when they fly to the
  inventory.
- **Reference**: the cell is blank and an empty picture flies.

### Badge displays

- **Here**: they show their badge in the inventory preview and in the infostand, and change when their data changes.
- **Reference**: neither shows it, and the first badge stays.

### Rotating a wall item

- **Here**: the rotate buttons depend only on the furni that is shown.
- **Reference**: they can stay disabled because of the furni shown before.

### The warehouse line of the infostand

- **Here**: it always opens the Builders Club warehouse on that furni: at the page of its offer, else at a search of its
  name, else at the first page. It never closes the warehouse.
- **Reference**: it only looks for the offer of the shop, so it often does nothing, and hides an open warehouse.

### New furni data

- **Here**: it is loaded as soon as the hotel publishes the catalogue.
- **Reference**: it is loaded the next time the shop opens.

### Values of branded furni

- **Here**: a value keeps every `=` it has.
- **Reference**: it is cut.

### Labels in a zoomed out room

- **Here**: the bubble of a label keeps its size.
- **Reference**: it is scaled by 0.5.

### A song that waits for the samples of another

- **Here**: when its turn comes and its samples are already there, it plays.
- **Reference**: it ends the load of a song that is not loading, which does nothing, so the song is not heard. It happens when a
  song that waits shares its samples with the one that has just been loaded.
- **Code**: `Music::load_next_song`.

### A song with a sample that does not arrive

- **Here**: the rest of its samples are not waited for.
- **Reference**: they are, so another of them that fails later cuts the load of the song that comes after.
- **Code**: `Music::abandon_loading`.

## Chat

### Translator

- **Here**: the settings have a translator that works on the computer of the player, with the models of Firefox. It translates what is received, what is sent or both. Models are only downloaded after accepting,
  for each pair of languages. A translated bubble has a small globe that goes back and forth between the translation and
  the original. Commands are never translated.
- **Reference**: it has none.
- **Option**: Settings, Chat, Translation. Off by default.
- **Code**: `game_chat::translate`.

### Tab completes commands

- **Here**: Tab completes the `:` commands.
- **Reference**: Tab does nothing with them.

### Words for whispering, shouting and speaking

- **Here**: they also work in lower case behind a colon where the hotel names them without one (`:susurrar`). `x` as the
  name of a whisper is the selected user with every form of the word.
- **Reference**: only the exact word of the hotel works (`Susurrar`).

### Typing bubble of a whisper

- **Here**: it appears once there are words after the name.
- **Reference**: it appears from the word for whispering on, and never when that word begins with a colon.

## Navigator

### Only one navigator

- **Here**: every button that looks for rooms opens the new navigator with that search.
- **Reference**: Rooms in the me menu, the groups of a profile, Find groups in the shop and the tags of a room open the old
  navigator, which looks different and has other lists.

### Look of the categories

- **Here**: white backgrounds have corners of 2 px, and open categories have 5 px more under their last row.
- **Reference**: square corners and no extra space.

### The list makes room for its scroll bar

- **Here**: categories and rooms get narrower when the scroll bar appears.
- **Reference**: they keep their width and are cut.

### Rooms without an event

- **Here**: in the lists of events they show their own name.
- **Reference**: the name is blank (`RoomEntryElementFactory`).

### Icons of the group in the room popup

- **Here**: they appear when they arrive.
- **Reference**: they are missing if they arrive after the popup.

### Links of a report

- **Here**: only one converted room follows a link.
- **Reference**: the link is kept and followed again with later answers.

## Shop and warehouse

### Shop and warehouse at the same time

- **Here**: they are separate windows, each with its own page, search, selection and palette. The one under the pointer
  takes the input.
- **Reference**: opening one hides the other (`toggleCatalog`).

### Pages the hotel does not answer

- **Here**: they are asked for again after 5 seconds, and then less and less often, while the window is open.
- **Reference**: only opening the window again asks for them.

### Dragging from the shop

- **Here**: the item is placed only after Buy is pressed and if it is the one that was bought. Dragging from the preview
  asks too, wallpaper, floor and landscape are applied, and a refused purchase removes the ghost at once.
- **Reference**: these cases can place something else, do nothing or leave the ghost.

### A furni that does not fit in its preview

- **Here**: when a state of the furni is larger than the preview of the shop or of the inventory, such as a gift that bursts, what
  does not fit is cut and the furni stays in its place.
- **Reference**: the whole preview is drawn at half its size (`RoomPreviewer.validatePreviewSize`).
- **Code**: `scene::live_furni`.

### The avatar preview

- **Here**: it is zoomed only at 1x and 2x, moving in whole pixels, follows a change of the own figure at once and goes
  straight to its place.
- **Reference**: it scales by fractions, waits until the product is chosen again and slides 10 px per frame.

### Points of a page

- **Here**: the balance is shown for whichever currency the page uses.
- **Reference**: only for one of them.

## Inventory and trading

### Furni by room

- **Here**: the tab is always shown, and says that the rooms could not be loaded when nobody answers in 20 s.
- **Reference**: it is hidden unless the hotel sends `enable_furni_by_room_fetching`, and stays loading without an
  answer.

### Pages of the grids

- **Here**: buttons of 22x18 with colours for hover and current page, arrows, numbers from 1 and, past nine pages, only
  the first, the last and those around the current one.
- **Reference**: every page from 0 as a bare number of 8 px, and one empty page after a full one.

### Searches and filters

- **Here**: a new one starts at the first page.
- **Reference**: it stays in the page it was.

### Menus as wide as their text

- **Here**: they take the width they need and the search field gives it.
- **Reference**: the text is cut at fixed widths.

### Counters of the tabs

- **Here**: the title of a tab makes room for its counter.
- **Reference**: the counter covers it.

### Names in the scam warning

- **Here**: they are sorted.
- **Reference**: they come in any order.

### The whole name of a traded item

- **Here**: a name that does not fit in the card that appears over an item of a trade goes on in another line. The picture
  moves down and leaves some room under the name.
- **Reference**: it is one line, cut at both sides.
- **Code**: `ItemPopup::call`.

## Collectibles

### A button that asks again

- **Here**: a button under the emeralds asks again, once a minute at most, for what the reference asks for once per
  session, so what is bought on the website appears without restarting. A notification says what is new, only after
  pressing it.
- **Reference**: it needs a restart.
- **Code**: `game_collectibles::reload`.

### New collectibles in the me menu

- **Here**: they are counted there, and opening their window resets the count.
- **Reference**: the tab that counts them only exists while trading.

## Friends, groups and profiles

### Heads stand on their face

- **Here**: the heads of the relationships of a profile and of the members of a group rest on the face, whatever the
  hair or the hat measures.
- **Reference**: the whole picture is aligned by its bottom, which hides the face under long hair.
- **Code**: `profile_view::head_rect`.

### The game notice of a friend

- **Here**: a click on it opens the games.
- **Reference**: it does nothing.

### A gap over the buttons of the card of a friend

- **Here**: with notifications in the card, there are 3 pixels between the last one and the buttons, so that the button
  under the pointer, which goes up, does not step on it.
- **Reference**: the buttons go right after the last notification.
- **Code**: `game_friend::bar::strip`, `NOTIFICATION_GAP`.

### Notifications that grow with their text

- **Here**: a bubble takes its whole height in the pile.
- **Reference**: it keeps the height of its layout, so the next bubble covers the text.

## Quests, competitions and games

### Name of a quest

- **Here**: one that does not fit drops the label before it, then uses a smaller letter, and only then is cut with an
  ellipsis.
- **Reference**: it runs past both edges.

### The bar of the room competition

- **Here**: it hides the slots that are not used and its timer stops with a new answer.
- **Reference**: old slots stay, and the old timer closes the new answer.

### The seasonal calendar

- **Here**: it opens only when asked for or on the first login of the day.
- **Reference**: any answer of the hotel with the quests opens it.

### Snow War

- **Here**: record holders that are not known are hidden and furni that are not in the furni data are skipped.
- **Reference**: they leave a placeholder, and the arena never ends loading.

## Moderation

### The start panel and reported messages

- **Here**: the panel has no close button, and the messages stay inside their list.
- **Reference**: the button does nothing and the messages leave the list.

## Wired

### The styles of the wired window in every hotel

- **Here**: the styles of release 149 (Light, Dark, Midnight, Twilight, Forest, Rose, Frost, Crimson) can be chosen in every
  hotel, in Settings of the wired menu. In a hotel with an older release the choice stays in the computer, the hotel receives
  the style it already had, and who has not chosen sees Light. Holidays can be chosen there at any time of the year.
- **Reference**: only release 149 has them, where who has not chosen sees Midnight, or Holidays from the first of December to
  the sixth of January. That is what this client does in those hotels too.
- **Code**: `game_wired::style`, `game_wired::shades`, `game_wired::holidays`.

### Changing the style of an open wired

- **Here**: the open wired changes at once, with a short fade, and keeps what was being written.
- **Reference**: the new style is seen the next time a wired is opened.
- **Code**: `game_wired::restyle`, `ui::window::crossfade`.

### The safety warning

- **Here**: its button works from the start. The dialog to stop seeing it keeps its countdown.
- **Reference**: the button counts down 5 seconds first.
- **Option**: Settings, Room, wired warning.

### Lists of groups

- **Here**: they show twelve rows with a scroll bar and a search field, and move with their window.
- **Reference**: they list every group down to the end of the screen and stay behind when the window moves.
- **Code**: `game_wired::search_menu`.

### Searching variables in the inspector

- **Here**: a field filters them by name or value, forgives typos, marks what matches and is kept when another furni or
  user is inspected. Ctrl+F goes to it and Escape empties it. The names have 72 % of the table and are cut in the middle.
- **Reference**: there is no search, and the names have 65 %.
- **Code**: `game_wired::menu::search`.

### Leaderboards in the room

- **Here**: the variable leaderboard and the high score table stay under the chat bubbles and turn with a mirrored room. The
  leaderboard grows with the zoom and keeps its size in a zoomed out room.
- **Reference**: they are over the chat and go a whole screen away in a mirrored room, and the leaderboard is scaled by 0.5 in a
  zoomed out room.

### Conditions of the context menu

- **Here**: they open without the advanced mode.
- **Reference**: without it their button does nothing.

### Pick icons of the coloured Volter styles

- **Here**: they use the ones of the Volter style.
- **Reference**: the pictures they ask for do not exist.

### Copying the example of a placeholder

- **Here**: a click on `$(name)` or `#(name)`, in the text that explains how to use it, copies it. The rest of the text is not
  selected.
- **Reference**: nothing of it can be copied.
- **Code**: `windows::copying`.

### Thousands of highlighted furni

- **Here**: the glows of the wired have at most about 4 ms of each frame and 256 MB. When there are more, some move slower, stay
  still or are not shown, and the room can still be used. Equal glows are drawn once, so it takes thousands of different ones.
- **Reference**: it draws every one on every frame, whatever it takes.
- **Code**: `Compositions::request_look`, `LOOKS_TIME`, `MOST_BYTES`.

### The scene window in narrow windows

- **Here**: it rests above the chat input when the bar moves up.
- **Reference**: it covers it.

## Plugins

The reference has no plugins, so everything about them is ours (`docs/plugins.md`). These parts change something it has:

### The button of the plugins

- **Here**: the settings button under the logout one gives its left half to a green one that opens the plugins, except on
  the web.
- **Reference**: the settings button takes the whole width.

### Entries and lights of a plugin

- **Here**: a plugin can add entries to the menu of a friend, give its entries of any menu an icon and turn on a light under the
  icons of the bottom bar. An entry of a friend with an icon is one more button in their card of the friend bar.
- **Reference**: it has neither.

### The icon of a plugin in the bottom bar

- **Here**: the player puts the icon of each plugin in the bottom bar or takes it away, in the page of the plugin. One whose author
  gave it no icon there shows its own, which opens its window or its settings.
- **Reference**: it has none.
- **Code**: `client_plugins::manager::in_bar`, `client_plugins::fixtures`.

### Zoom between two sizes

- **Here**: a plugin can ask for a room zoom between two whole sizes. Only then does it happen.
- **Reference**: its zoom has fixed steps.

### The sound of a private message

- **Here**: the confirmation of your own does not ring, and neither do the ones a plugin sends.
- **Reference**: the confirmation rings.

### Colour of the bottom bar

- **Here**: the colour a plugin gives keeps the light edges of the original.
- **Reference**: its colour cannot be changed.

### Windows without their conditions

- **Here**: a plugin can let the list of users, the list of furni, the floor editor, the camera and the wired menu open
  always. The conditions come back when it stops. The hotel still accepts or refuses what is done in them.
- **Reference**: they open with rights in the room, or while the room allows them.
- **Code**: `UnlockedWindows`, `Page::unlock`.

### An avatar that walks before the hotel says so

- **Here**: a plugin can show a user, a bot or a pet on its way without waiting for the hotel. It goes two tiles ahead at
  most, takes the way of the hotel when it is another one, and goes back after 1 s without an answer. Only the player sees
  it and the hotel receives the same. Without a plugin, everybody walks as in the reference.
- **Reference**: an avatar moves when the answer of the hotel arrives.
- **Code**: `game_avatar::ahead`, `game_walk::ground`, `walk_ahead` and `way_to` of the plugin library.

### Words that can be clicked

- **Here**: a plugin can choose words that can be clicked in what people write: bubbles, history, notes, private messages,
  mottos, descriptions of rooms and groups, forums and scenes of the wired. The pointer turns into a hand, they light up
  under it and they can have a tip. While a text is being written its words are only text. Without a plugin, nothing
  changes.
- **Reference**: a click on a bubble selects who said it, one on a note writes in it, and the others do nothing.
- **Code**: `windows::words`, `text_shown`, `message_shown` and `words_clicked` of the plugin library.

### The names and the pointer a plugin changes

- **Here**: a plugin can take away the name that appears over an avatar under the pointer and the green one of a friend in the
  room, and give another pointer to what it chooses. Over a window the pointer is always the usual one. Everything goes back
  when the plugin stops.
- **Reference**: both names are always shown, and the pointer is an arrow or a hand.
- **Code**: `hide_name`, `hide_friend_name` and `cursor` of the plugin library.

### A plugin arranges the friend bar

- **Here**: a plugin can choose the order of the friends in the bar, the colour of their tabs and a frame round those that are
  together, and add tabs of its own, with a name, an icon (an image, a furni or a badge), a number and a tip. A tab of its own can hold friends: they leave the
  bar, it says how many are online and shows their news. Only the player sees it, and the bar goes back to normal when the plugin
  stops.
- **Reference**: every friend who is online has a tab, one after another.
- **Code**: `game_friend::bar::added`, `additions::friend_bar`, `client_plugins::friend_bar`.

### The letters of the code

- **Reference**: its fonts have no letters of the same width, and draw a heart for `|`.
- **Here**: what a plugin writes with `ui.code` is in Ubuntu Mono, of the same family, in a dark box with colours. Nothing else uses it.
- **Code**: `client_plugins::window::code`, `crates/client/fonts`, written by `tools/mono_font.py`.

### What a plugin paints

- **Here**: it goes back when the plugin stops. Painted tiles lie under what stands on them and are not in photos, and
  its marks go above the open menu of the client. Its windows have its icon in the title.
- **Reference**: it has none.

### A plugin controls the User Chooser's wired click

- **Here**: `Pointer.user_chooser_wired_click()`, `Pointer.set_user_chooser_wired_click(is_on)` and
  `Pointer.reset_user_chooser_wired_click()` let a plugin inspect, change or restore the `WiredClickUser` sent by selecting a
  user from the User Chooser. Selections from elsewhere are not affected, and the default remains enabled. The value goes back
  when the plugin stops.
- **Reference**: selecting a user sends `WiredClickUser`; it has no separate control for the User Chooser.
- **Code**: `Pointer`, `game_wired::environment`.

### A plugin has the clothes of the editor in its windows

- **Here**: `ui.garments` and `ui.garment_colors` show every garment and colour of a part as the editor of looks draws them, also
  what is of the club or is sold, with its mark. They change a copy of a look, never the avatar. `ui.header` is the band of that
  window. `ui.avatar` shows a look with an effect, something in the hand, a dance, a sign, a gesture or sitting, and `Looks` asks for the
  collectible and the featured looks with the messages of the editor. The editor of the client is as in the reference.
- **Reference**: it has no plugins.
- **Code**: `imaging::clothes`, `client_plugins::window::{clothes, header, avatars}`.

### A plugin draws its controls, boxes and scroll bars in its own way

- **Here**: `ui.boxed` is a box painted as the plugin says, `.style(…)` paints any control of its windows, its tabs and its header, and `Scrollbar` changes the bar of what is scrolled in its windows: its
  thickness, its place, when it is seen, and how its track, its thumb and its buttons are painted, or the one of the client as it is. A
  `Style` has colours, a picture, borders, corners, margins, a shadow and its states. `ui.across` scrolls to the sides. The bars of the
  client are as in the reference.
- **Reference**: it has no plugins.
- **Code**: `client_plugins::window::{boxed, bars, paints, styled}`, `ui::paintwork`, `ui::scrollbar`.

### A plugin moves what hangs on a wall by its numbers

- **Here**: `furni.spot()` says where a furni is, on the floor or on a wall, and `furni.move_to(spot)` moves it. One of the wall goes to
  the tile, the side and the pixels the plugin says, also where the pointer would not leave it: the hotel decides whether it stays.
  It needs the same rights as moving it by hand and sends the same message, `MoveWallItem`.
- **Reference**: what hangs is only moved with the pointer, inside of the walls that are seen.
- **Code**: `plugins::room::spot`, `client_plugins::desk::room`, `game_furni::actions::move_on_wall`.

### A plugin simulates a message of the hotel

- **Here**: `Incoming::….simulate(…)` gives a message to the client without telling the hotel nor the other plugins. When it opens a
  notice, the window has the name of the plugin as its title and a line that says who sent it, which the plugin cannot take away.
  They count as windows that a plugin opens, so there are a few at most.
- **Reference**: it has no plugins.
- **Code**: `framework::Host::signed`, `additions::Speaker`, `client_plugins::desk::packets`.

## What the hotel is told

### The times of the client are not reported

- **Here**: `PerformanceLog` is not sent unless `client.tells.performance=true`, which only somebody who works on the client sets.
  Even then it says nothing of the computer: the system, the browser and the memory are the values the reference has when it does not
  know them.
- **Reference**: every minute, ten times at most, it tells the hotel how long its frames take, with its browser and its system. When
  the average is not a whole number it is left out, and the message arrives without one of its fields.
- **Code**: `game_tracking::performance`.

### A room without camera says why

- **Here**: the message of a room that turns the camera off has a text, in the language of the client.
- **Reference**: the hotels have no text for `camera.alert.disabled_in_room`, so the window opens empty.
- **Code**: `game_camera::texts`.

### Lights in the rooms

- **Here**: the lamps, the candles, the fires, the neon signs and the balls of the Christmas trees light the floor, the walls, the
  furni and the users around them. The windows let in the light of the day or of the night, with the shadow of their bars. Users and
  furni cast a shadow with their own outline, and a lamp turned on or off fades. What is walked on, such as
  tiles, water, grass or blocks, takes the light as one floor. Settings, Graphics, has Off, Soft and Night, and how
  strong they are. A furni shines where its pictures have a layer that adds light, and one of the category `lighting`, or with a word such
  as `candle` in its code, also where its colours are vivid. The dimmer of the room is the light where no lamp reaches. They turn off
  alone in a computer that is slow because of them, and begin off when the processor draws. A window explains the lights once, in
  the first room, and lets the player choose among three pictures of the same room.
- **Reference**: a layer that adds light only brightens what is under it, and the dimmer darkens the lamps too, unless its option to
  keep the lights of the furni is on.
- **Published photos**: they come without these lights, because the hotel draws them. The finder of the camera shows them without
  lights too.
- **Code**: `scene::lighting`, `client_graphics::lights`, `render::lighting`, `assets::emission`.

### The window to change the name in the language of the client

- **Here**: its title, its rules and its requirements are in the language of the client.
- **Reference**: no hotel has those twenty texts (`avatareditor.name.*`), so they are read in English everywhere.
- **Code**: `game_name_change::translations`.

## Under test

### The hotel is not told about the focus

- **Here**: `ClientFocusLost` and `ClientFocusGained` are not sent unless `client.tells.focus=true`. With them a crowded
  room stopped after coming back from another window. The cause is not proved.
- **Reference**: it sends both.
