# Dead messages

The protocol of the official release names messages that its own client never uses. This page lists them with the reason, so that
the progress of the port is measured against the ones that do something. `python tools/progress.py` reads it: a message listed
here does not count, and the script complains when one of them is unknown, repeated or already handled by this client.

A message is dead when following the reference from what a player can do never reaches it. Before adding one, look for who sends or
listens to it, and for who calls that. When a new release revives a message, take it out of here.

The messages of the old navigator are not dead in the original, but replaced: a few of its buttons, such as Rooms in the me menu,
still open that window. This client opens the new one from them ([deviation](../deviations.md#only-one-navigator)), so it never
needs its messages.

The windows have [their own list](dead-windows.md).

Checked against release 147, the one of every official hotel.

## Incoming

### Nobody listens to it

`AvailabilityTime` `BotReceived` `CameraSnapshot` `CatalogPageExpiration` `CommunityGoalEarnedPrizes` `CreditVaultStatus`
`DirectSMSClubBuyAvailable` `DiscordPreferences` `FaqCategories` `FaqCategory` `FaqClientFaqs` `FaqSearchResults` `FaqText`
`FigureSetIdAdded` `FigureSetIdRemoved` `GoToBreedingNestFailure` `HotelMergeNameChange` `IsOfferGiftable`
`RoomThumbnailUpdateResult` `UserGameAchievements` `WeeklyCompetitiveFriendsLeaderboard` `WeeklyCompetitiveLeaderboard`
`WeeklyGameReward` `WeeklyGameRewardWinners` `YoutubeControlVideo` `YoutubeDisplayPlaylists` `YoutubeDisplayVideo`

### Only for the old navigator, which the new one replaced

`CategoriesWithVisitorCount` `CompetitionRoomsData` `GuestRoomSearchResult` `OfficialRooms` `PopularRoomTagsResult`

### It is heard and nothing happens

- `IsBadgeRequestFulfilled`, `NoSuchFlat`, `RoomSettingsError`: what listens to them is empty.
- `RoomChatSettings`: it keeps how strict the flood filter of the room is, and nothing reads it.

### It needs the web page around the original client

- `Interstitial`: adverts shown by the page.
- `RestoreClient`: closes a page that was opened over the client.

### It is not for players of the official hotels

- `IdentityAccounts`: the answer to the login of the developers.
- `SelfDonationResult`: only in the sandbox hotel.

## Outgoing

### Nobody sends it

`ControlYoutubeDisplayPlayback` `ForwardToRandomCompetitionRoom` `GetBasicMembershipExtendOffer` `GetCatalogPageExpiration`
`GetCategoriesWithUserCount` `GetClientFaqs` `GetCommunityGoalEarnedPrizes` `GetDirectClubBuyAvailable` `GetFaqCategories`
`GetFaqCategory` `GetFaqText` `GetGift` `GetIsBadgeRequestFulfilled` `GetIsOfferGiftable` `GetTargetedOffer`
`GetYoutubeDisplayStatus` `GiveStarGemToUser` `RedeemCommunityGoalPrize` `SearchFaqs` `SetFurnitureRegionData`
`SetYoutubeDisplayPlaylist` `UpdateRoomThumbnail` `WiredUiGetData`

### Only from the old navigator, which the new one replaced

`CompetitionRoomsSearch` `GetOfficialRooms` `GetPopularRoomTags` `GuildBaseSearch` `MyFavouriteRoomsSearch`
`MyFrequentRoomHistorySearch` `MyFriendsRoomsSearch` `MyGuildBasesSearch` `MyRecommendedRooms` `MyRoomHistorySearch`
`MyRoomRightsSearch` `MyRoomsSearch` `PopularRoomsSearch` `RoomAdEventTabAdClicked` `RoomAdEventTabViewed` `RoomAdSearch`
`RoomTextSearch` `RoomsWhereMyFriendsAreSearch` `RoomsWithHighestScoreSearch` `SetRoomSessionTags`

### Nothing calls what sends it

- `CallForHelpFromSelfie`, `CreditVaultStatus`, `GetGuideReportingStatus`, `ResetUnseenItemIds`: no window or link reaches them.
- `ApproveAllMembershipRequests`, `CancelEvent`, `WithdrawCreditVault`: their buttons are not in the windows.
- `Disconnect`: waits for an event of the page that nobody gives.

### It needs the web page around the original client

- `InterstitialShown`: adverts shown by the page.
- `ShopTargetedOfferViewed`: offers the page gives to the client.

### It is not for players of the official hotels

- `SelfDonateItem`: only in the sandbox hotel.

## Not in the official release yet

Release 148, which only the sandbox hotel runs, adds a switch between the avatars of an account. None of it counts until the
official hotels have it.

- Incoming: `AvatarCreated` `AvatarManagementState` `AvatarRoster` `AvatarSwitchResult`
- Outgoing: `CreateAvatar` `GetAvatarRoster` `SwitchAvatar`
- Windows: `avatar_switcher` `avatar_switcher_tile`
