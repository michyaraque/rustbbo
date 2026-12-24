# The demo hotel

This page is written from the code. Do not change it by hand.

What the demo hotel does when it is asked, in the terminal of `cargo plugin dev`, in the chat with `:try` in front, or in
`cargo plugin shot "enter Pip"`. [Trying and testing](../trying.md#making-things-happen) explains it.

| Order | What happens | It wakes |
|---|---|---|
| `click Pip` | You click on somebody or on a furni of the room | [click](events.md#click) |
| `select Pip` | You see the information of somebody or of a furni of the room |  |
| `enter Pip` | Somebody enters the room | [user_entered](events.md#user_entered) |
| `leave Pip` | Somebody leaves the room | [user_left](events.md#user_left) |
| `say Pip hello` | Somebody says something | [chat](events.md#chat), [text_shown](events.md#text_shown) |
| `shout Pip hello` | Somebody shouts something | [chat](events.md#chat) |
| `whisper Pip hello` | Somebody whispers something to you | [chat](events.md#chat) |
| `dance Pip` | Somebody starts to dance, or stops | [user_danced](events.md#user_danced) |
| `walk Pip` | Somebody takes a step | [user_moved](events.md#user_moved), [user_arrived](events.md#user_arrived) |
| `sit Pip` | Somebody sits down, or stands up | [user_posed](events.md#user_posed) |
| `wave Pip` | Somebody waves the hand | [user_expressed](events.md#user_expressed) |
| `sign Pip 11` | Somebody holds a sign up | [user_signed](events.md#user_signed) |
| `effect Pip 4` | Somebody puts an effect on | [user_effect](events.md#user_effect) |
| `ring Pip` | Somebody rings at the door | [doorbell](events.md#doorbell) |
| `points Pip 50` | A value of the wired of somebody changes | [wired_value](events.md#wired_value) |
| `type Pip` | Somebody starts to write, or stops | [user_typing](events.md#user_typing) |
| `sleep Pip` | Somebody falls asleep, or wakes up | [user_away](events.md#user_away) |
| `hold Pip` | Somebody takes something in the hand | [user_hand_item](events.md#user_hand_item) |
| `dress Pip` | Somebody changes their look and their motto | [user_changed](events.md#user_changed) |
| `rename Pip Leo` | Somebody changes their name | [user_renamed](events.md#user_renamed) |
| `respect Pip` | Somebody receives respect | [user_respected](events.md#user_respected) |
| `furni throne` | A furni appears in the room. With a tile behind, on top of what is there: `furni throne 4 7` | [furni_added](events.md#furni_added) |
| `change` | The last furni changes its state | [furni_changed](events.md#furni_changed) |
| `remove` | The last furni goes away | [furni_removed](events.md#furni_removed) |
| `online Alma` | A friend comes to the hotel | [friend_online](events.md#friend_online) |
| `offline Alma` | A friend leaves the hotel | [friend_offline](events.md#friend_offline) |
| `request Pip` | Somebody asks to be your friend | [friend_request](events.md#friend_request) |
| `message Alma hello` | A friend sends you a message | [private_message](events.md#private_message), [sound](events.md#sound), [message_shown](events.md#message_shown) |
| `invite Alma come` | A friend invites you to a room | [invitation](events.md#invitation) |
| `trade` | A trade opens | [trade_opened](events.md#trade_opened) |
| `endtrade` | The other one closes the trade | [trade_closed](events.md#trade_closed) |
| `pay 50` | You receive credits, or lose them with a number below 0 | [payment](events.md#payment) |
| `duckets 50` | You receive duckets | [payment](events.md#payment) |
| `gift throne` | A furni arrives to your inventory | [furni_arrived](events.md#furni_arrived) |
| `lose` | A furni leaves your inventory | [furni_gone](events.md#furni_gone) |
| `badge` | You receive a badge and an achievement | [badge_arrived](events.md#badge_arrived), [achievement_unlocked](events.md#achievement_unlocked) |
| `task` | You advance in a daily task and in a track of prizes | [task_advanced](events.md#task_advanced), [track_advanced](events.md#track_advanced) |
| `quiz` | Somebody asks the whole room a question | [quiz_asked](events.md#quiz_asked) |
| `vote Pip` | Somebody answers the question | [quiz_voted](events.md#quiz_voted) |
| `endquiz` | The question is over | [quiz_finished](events.md#quiz_finished) |
| `poll` | The hotel offers a poll | [poll_offered](events.md#poll_offered) |
| `alert` | The hotel sends an alert to everybody | [hotel_alert](events.md#hotel_alert) |
| `moderator` | A moderator tells you something | [moderator_alert](events.md#moderator_alert) |
| `notice` | The hotel shows a notification | [notification](events.md#notification) |
| `mute` | You have written too fast | [chat_blocked](events.md#chat_blocked) |
