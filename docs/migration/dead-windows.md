# Dead windows

The original client has layouts that no player of the official hotels ever sees. This page lists them with the reason, so that the
progress of the port is measured against the ones that do something. `python tools/progress.py` reads it: a window listed here
does not count, and the script complains when one of them is unknown or already ported.

A window is dead when following the reference from what a player can do never reaches it. Before adding one, look for who opens it
and for who calls that. When a new release revives a window, take it out of here. The [messages](dead-messages.md) have their own
list.

Checked against release 147, the one of every official hotel.

## Nobody opens it

- `main_help`, `emergency_help_request`, `bully_report`, `chat_report`, `chat_report_item`: the old help. Nothing opens its first
  window, and the reports go through the new one.
- `memenu`, `memenu_main`, `memenu_dance`, `memenu_dance_button`, `memenu_settings`, `memenu_settings_menu`: the old me menu waits
  for a click that the toolbar no longer reports.
- `friend_request_tab`, `friend_requests_tab`: the friend bar counts zero requests, whatever it receives.
- `habbo_window_alert_link`, `marketplace_no_credits`, `toolbar_hover`: what opens them is never called.
- `toggle`, `effect_selector`, `room_loading_bar`, `moving_object`: behind a condition that is always false.
- `user_tag`, `user_tag_highlighted`: the infostand prepares the list of tags and never fills it.
- `purchasewidgetbuyvipstub`: loaded and never shown.
- `phonenumber_verify_minimized`: the window it comes from has neither the link nor the close button that would minimize it.
- `new_items_label`: shown over the icon of the shop and hidden in the same moment, because the page of the new furni opens by
  itself.
- `video_offer_promotion`: nothing ever allows the videos.

## Only for the old navigator, which the new one replaced

A few buttons of the original still open it; this client opens the new one from them
([deviation](../deviations.md#only-one-navigator)).

`grs_category_selector` `grs_guest_room_details_long` `grs_guest_room_details_phase_one` `grs_main_window_new`
`grs_official_room_row_phase_one` `grs_popular_tag_row` `grs_promoted_room_category` `grs_room_ads_details_phase_one`
`grs_usercount`

## Only for the old pages of the shop

The pages of today carry these pieces inside; the separate ones were for the previous version of each page, whose layout is still
in the bundles and nothing asks for.

`bundlesinfoitem` `clubbuywidget` `clubgiftwidget` `discountpromoitem` `discountvalueitem` `marketplace_offer_row_legacy`
`marketplaceownitemswidget` `marketplacewidget` `petpreviewwidget` `redeemitemcodewidget` `singleviewwidget` `spinnerwidget`
`textinputwidget` `totalpricewidget` `traxpreviewwidget` `trophywidget`

## Pieces of the engine, not windows

Boxes the original builds other windows with. Here the engine does the same without a layout.

- Widgets: `badge_image` `balloon` `furniture_image` `hover_bitmap` `illumina_border` `pet_image` `pixel_limit`
  `progress_indicator` `room_previewer` `room_thumbnail` `room_usercount` `separator`
- Wired dialogs: `bitmap_wrapper_view` `container_view` `growing_container_view` `horizontal_list_view` `radio_group_view`
  `static_bitmap_view` `vertical_list_view`
- The screen: `extension_grid` `room_desktop_layout` `room_view_container`

## The name is a coincidence

The code uses the same word for something else and never loads the layout.

`avatareditor` `bar` `entity` `inventory_effects` `logout` `main` `notification`

## The hotel has it switched off

- `new_user_help`: the bubble over a new player while the room appears little by little. Every official hotel has
  `room.enter.effect.enabled=false`. If one switches it on, both the bubble and the effect have to be ported.

## It needs the web page around the original client

- `targeted_offer_habbomall`: offers the page gives to the client.

## This client has its own

- `login_window`, `login_environment_list_item`: the login of the developers.
- `error_popup`: the errors of JavaScript; here they go to the log.
