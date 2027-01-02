# Permissions

This page is written from the code. Do not change it by hand.

What a plugin has to write in the `permissions` of its `Cargo.toml` when it uses one of these calls or events, and what the player reads about it before turning it on. What is not here needs none. [Permissions and limits](../limits.md#permissions) tells how to write them.

## walk

Move your avatar.

Calls: [`Me.walk`](calls.md#me), [`Me.look_at`](calls.md#me).

## click

Click in the room for you.

Calls: [`Avatar.click`](calls.md#avatar), [`Furniture.click`](calls.md#furniture), [`Pointer.click_tile`](calls.md#pointer).

## furni

Use, move and pick up the furni of the room in your name.

Calls: [`Furniture.use_it`](calls.md#furniture), [`Furniture.move_to`](calls.md#furniture), [`Furniture.turn`](calls.md#furniture), [`Furniture.pick_up`](calls.md#furniture), [`Furniture.recolor`](calls.md#furniture), [`Furniture.set_stack_height`](calls.md#furniture), [`Furniture.recolor_alike`](calls.md#furniture), [`MoodLight.switch`](calls.md#moodlight), [`MoodLight.ask`](calls.md#moodlight), [`MoodLight.apply`](calls.md#moodlight).

Events: [move_furni](events.md#move_furni), [moods](events.md#moods).

## travel

Take you to other rooms.

Calls: [`Room.go`](calls.md#room), [`Room.go_home`](calls.md#room), [`Room.leave`](calls.md#room), [`Room.reload`](calls.md#room).

Events: [enter_room](events.md#enter_room).

## look

Change your look, motto, dance, gestures and home room.

Calls: [`Looks.ask_wardrobe`](calls.md#looks), [`Looks.save`](calls.md#looks), [`Looks.ask_collectibles`](calls.md#looks), [`Looks.wear_collectible`](calls.md#looks), [`Me.wear`](calls.md#me), [`Me.change_motto`](calls.md#me), [`Me.dance`](calls.md#me), [`Me.express`](calls.md#me), [`Me.hold_sign`](calls.md#me), [`Me.rest`](calls.md#me), [`Me.change_home_room`](calls.md#me), [`Me.drop_hand_item`](calls.md#me), [`Me.use_effect`](calls.md#me).

Events: [wear](events.md#wear), [wardrobe](events.md#wardrobe), [collectible_looks](events.md#collectible_looks).

## speak

Write in the chat in your name.

Calls: [`Chat.say`](calls.md#chat), [`Chat.shout`](calls.md#chat), [`Chat.whisper`](calls.md#chat), [`Chat.say_with`](calls.md#chat), [`Chat.whisper_with`](calls.md#chat), [`Chat.choose_bubble`](calls.md#chat), [`Chat.written`](calls.md#chat), [`Chat.write`](calls.md#chat), [`Chat.run`](calls.md#chat), [`Pets.order`](calls.md#pets).

Events: [speak](events.md#speak), [chat_written](events.md#chat_written), [complete](events.md#complete).

## chat

Read what is said in the room and what others write in notes, mottos, descriptions and forums, and who does.

Calls: [`Chat.history`](calls.md#chat).

Events: [chat](events.md#chat), [text_shown](events.md#text_shown).

## users

See who is in the room: their names, looks and profiles, and what they do in it.

Calls: [`Pointer.target`](calls.md#pointer), [`Users.all`](calls.md#users), [`Users.named`](calls.md#users), [`Users.with_id`](calls.md#users), [`Users.selected`](calls.md#users), [`Users.ask_profile`](calls.md#users), [`Users.ask_badges`](calls.md#users).

Events: [click](events.md#click), [double_click](events.md#double_click), [right_click](events.md#right_click), [hover](events.md#hover), [wired_click](events.md#wired_click), [user_entered](events.md#user_entered), [user_left](events.md#user_left), [user_changed](events.md#user_changed), [user_renamed](events.md#user_renamed), [user_moved](events.md#user_moved), [user_arrived](events.md#user_arrived), [user_posed](events.md#user_posed), [user_danced](events.md#user_danced), [user_expressed](events.md#user_expressed), [user_signed](events.md#user_signed), [user_effect](events.md#user_effect), [doorbell](events.md#doorbell), [user_typing](events.md#user_typing), [user_away](events.md#user_away), [user_hand_item](events.md#user_hand_item), [user_respected](events.md#user_respected), [badges](events.md#badges), [profile](events.md#profile), [quiz_voted](events.md#quiz_voted).

## interact

Give respect, ask to trade or to be friends, and ignore users in your name.

Calls: [`Avatar.give_hand_item`](calls.md#avatar), [`Pets.scratch`](calls.md#pets), [`Room.like`](calls.md#room), [`Room.vote`](calls.md#room), [`Users.respect`](calls.md#users), [`Users.trade`](calls.md#users), [`Users.ask_as_friend`](calls.md#users), [`Users.ignore`](calls.md#users), [`Users.stop_ignoring`](calls.md#users).

## moderate

Kick, mute and ban users in the rooms where you may, give or take rights, and answer who rings at the door.

Calls: [`MyRoom.ask_rights`](calls.md#myroom), [`MyRoom.take_all_rights`](calls.md#myroom), [`MyRoom.ask_bans`](calls.md#myroom), [`MyRoom.unban`](calls.md#myroom), [`Room.let_in`](calls.md#room), [`Room.refuse`](calls.md#room), [`Users.kick`](calls.md#users), [`Users.mute`](calls.md#users), [`Users.ban`](calls.md#users), [`Users.give_rights`](calls.md#users), [`Users.take_rights`](calls.md#users).

Events: [room_rights](events.md#room_rights), [room_bans](events.md#room_bans).

## room_settings

See and change the settings of your rooms: their name, who may enter and what may be done there.

Calls: [`MyRoom.ask_settings`](calls.md#myroom), [`MyRoom.save`](calls.md#myroom).

Events: [room_settings](events.md#room_settings).

## moderator_alerts

See what moderators say to you, and hide it.

Events: [moderator_alert](events.md#moderator_alert).

## friends

See your friends, follow them, accept them and remove them.

Calls: [`Friends.all`](calls.md#friends), [`Friends.online`](calls.md#friends), [`Friends.named`](calls.md#friends), [`Friends.with_id`](calls.md#friends), [`Friends.follow`](calls.md#friends), [`Friends.set_relationship`](calls.md#friends), [`Friends.requests`](calls.md#friends), [`Friends.accept`](calls.md#friends), [`Friends.decline`](calls.md#friends), [`Friends.remove`](calls.md#friends), [`FriendBar.set_tabs`](calls.md#friendbar).

Events: [friend_online](events.md#friend_online), [friend_offline](events.md#friend_offline), [friend_request](events.md#friend_request).

## messages

Read and write your private messages.

Calls: [`Friends.send`](calls.md#friends), [`Friends.invite`](calls.md#friends).

Events: [private_message](events.md#private_message), [send_private_message](events.md#send_private_message), [invitation](events.md#invitation), [message_shown](events.md#message_shown).

## groups

Join and leave groups, and choose the one you show.

Calls: [`Groups.ask_mine`](calls.md#groups), [`Groups.join`](calls.md#groups), [`Groups.leave`](calls.md#groups), [`Groups.show_on_me`](calls.md#groups).

Events: [my_groups](events.md#my_groups).

## inventory

See the furni, badges, bots and pets you have.

Calls: [`Collectibles.ask`](calls.md#collectibles), [`Inventory.is_loaded`](calls.md#inventory), [`Inventory.furni`](calls.md#inventory), [`Inventory.kinds`](calls.md#inventory), [`Inventory.find`](calls.md#inventory), [`Inventory.count`](calls.md#inventory), [`Inventory.badges`](calls.md#inventory), [`Inventory.bots`](calls.md#inventory), [`Inventory.pets`](calls.md#inventory), [`Inventory.carried`](calls.md#inventory).

Events: [inventory_loaded](events.md#inventory_loaded), [furni_arrived](events.md#furni_arrived), [furni_gone](events.md#furni_gone), [badge_arrived](events.md#badge_arrived), [pet_arrived](events.md#pet_arrived), [bot_arrived](events.md#bot_arrived), [collections](events.md#collections).

## use_inventory

Place things of your inventory in the room and choose the badges you wear.

Calls: [`Furniture.carry_like`](calls.md#furniture), [`Inventory.place`](calls.md#inventory), [`Inventory.place_at`](calls.md#inventory), [`Inventory.place_bot`](calls.md#inventory), [`Inventory.place_pet`](calls.md#inventory), [`Inventory.wear_badges`](calls.md#inventory), [`Inventory.place_many`](calls.md#inventory), [`Inventory.place_lent`](calls.md#inventory), [`Inventory.place_many_lent`](calls.md#inventory), [`Inventory.stop_placing`](calls.md#inventory), [`Inventory.place_looking`](calls.md#inventory), [`Inventory.place_lent_at`](calls.md#inventory).

## see_trade

See what is offered in your trades, and stop them from opening.

Calls: [`Trade.state`](calls.md#trade).

Events: [trade_asked](events.md#trade_asked), [trade_opened](events.md#trade_opened), [trade_changed](events.md#trade_changed), [trade_completed](events.md#trade_completed), [trade_closed](events.md#trade_closed).

## trade

Trade in your name: ask for a trade, add your furni, accept and confirm. What is traded does not come back.

Calls: [`Trade.add`](calls.md#trade), [`Trade.remove`](calls.md#trade), [`Trade.accept`](calls.md#trade), [`Trade.unaccept`](calls.md#trade), [`Trade.confirm`](calls.md#trade), [`Trade.close`](calls.md#trade).

## purse

See your credits and your other currencies. It cannot spend them.

Calls: [`Purse.amount`](calls.md#purse), [`Purse.credits`](calls.md#purse).

Events: [payment](events.md#payment).

## shop

Look at the shop and the marketplace, and open the window that asks whether to buy. Only you can accept it.

Calls: [`Market.ask`](calls.md#market), [`Market.ask_prices`](calls.md#market), [`Market.ask_sales`](calls.md#market), [`Shop.ask_pages`](calls.md#shop), [`Shop.ask_offers`](calls.md#shop), [`Shop.ask_to_buy`](calls.md#shop).

Events: [shop_pages](events.md#shop_pages), [shop_offers](events.md#shop_offers), [market_found](events.md#market_found), [market_prices](events.md#market_prices), [market_sales](events.md#market_sales).

## navigator

Look for rooms, change what the navigator shows and your favourite rooms.

Calls: [`Navigator.ask`](calls.md#navigator), [`Navigator.ask_list`](calls.md#navigator), [`Navigator.favourites`](calls.md#navigator), [`Navigator.add_favourite`](calls.md#navigator), [`Navigator.remove_favourite`](calls.md#navigator).

Events: [found_rooms](events.md#found_rooms), [room_search](events.md#room_search), [navigator_results](events.md#navigator_results).

## progress

See your achievements, quests, daily tasks and prizes.

Calls: [`Progress.ask_achievements`](calls.md#progress), [`Progress.ask_quests`](calls.md#progress), [`Progress.ask_daily_tasks`](calls.md#progress), [`Progress.reward_tracks`](calls.md#progress).

Events: [achievements](events.md#achievements), [quests](events.md#quests), [daily_tasks](events.md#daily_tasks), [achievement_unlocked](events.md#achievement_unlocked), [quest_advanced](events.md#quest_advanced), [quest_completed](events.md#quest_completed), [task_advanced](events.md#task_advanced), [track_advanced](events.md#track_advanced), [prize_won](events.md#prize_won).

## quests

Begin and leave quests in your name.

Calls: [`Progress.accept_quest`](calls.md#progress), [`Progress.cancel_quest`](calls.md#progress).

## clipboard

Write in the clipboard.

Calls: [`Clipboard.write`](calls.md#clipboard).

## read_clipboard

Read what you have copied, only when you click something in its window.

Calls: [`Clipboard.read`](calls.md#clipboard).

## web

Ask for and send things to the pages it names, which know nothing about you unless it tells them.

Calls: [`Web.ask`](calls.md#web), [`Web.send_json`](calls.md#web), [`Web.request`](calls.md#web).

Events: [web_page](events.md#web_page), [web_reply](events.md#web_reply).

## packets

Read and change everything the client and the hotel say to each other, private messages too, and act in your name. It cannot sign in for you, see your account or spend your money.

Calls: [`Packets.send`](calls.md#packets), [`Packets.block`](calls.md#packets), [`Packets.unblock`](calls.md#packets), [`Packets.simulate`](calls.md#packets).

Events: [packet_in](events.md#packet_in), [packet_out](events.md#packet_out).

## wired

Change the values of the wired of the rooms where you may. That can also move and turn their furni and users.

Calls: [`Wired.set_value`](calls.md#wired), [`Wired.set_up`](calls.md#wired).

## external_variables

Change how the hotel sets up the client, such as the pictures of the hotel view.

Calls: [`Hotel.set_external_variable`](calls.md#hotel), [`Hotel.reset_external_variable`](calls.md#hotel).

## automation

Repeat what its other permissions allow, such as speaking or using furni, without you doing anything and also while you are away.

Calls: [`Clock.automate`](calls.md#clock).

## floor

Change the floor of the rooms where you may, for everybody, only when you click something in its window.

Calls: [`FloorEditor.save`](calls.md#flooreditor).

## ai

Use the AI you have chosen, which can cost you money, and tell it what the plugin can see.

Calls: [`Ai.stop`](calls.md#ai), [`Ai.forget`](calls.md#ai), [`Ai.models`](calls.md#ai), [`Ai.model`](calls.md#ai).

Events: [ai_reply](events.md#ai_reply), [ai_tool](events.md#ai_tool).

## plugins

Use your other plugins: their commands, menus, windows and panels, and what they show.

Calls: [`Plugins.search`](calls.md#plugins), [`Plugins.run`](calls.md#plugins), [`Plugins.read`](calls.md#plugins), [`Plugins.touch`](calls.md#plugins).
