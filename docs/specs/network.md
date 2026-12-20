# Network spec (from reference/html5)

## Connection
- Ticket regex `^(?:hh([a-z]{2})\.)?([0-9a-z-]{16,120}\.v\d+)(?:\..*)?$` (case-insensitive); only group 2 is sent. Prefix `us`→`com`, `br`→`com.br`, `tr`→`com.tr`, else itself. Hotels: com nl de fr it es fi com.br com.tr; without a prefix try saved hotel, browser-language hotel, then the list.
- code = last dot part of hotel; game = code=="com" ? "us" : code. URL `wss://game-{game}.habbo.com:30001/websocket`. Website `https://www.habbo.{hotel}`.
- WebSocket subprotocol `habbo-classic` (protocol file may override); client closes 1002 if not negotiated. Send `Origin: https://www.habbo.{tld}`.
- One Habbo packet per outgoing WS binary message; incoming WS messages are a continuous byte stream.

## Wire
Big-endian. String = u16 byte length + UTF-8. Bool = 1 byte (non-zero true). Long = i64 BE. Frame = i32 len (bytes after len) + i16 id + body; reject len < 2 or > 262144.

## Handshake
1. C→S ClientHello (unencrypted): str release, str type ("FLASH34"), int 8 (HTML), int 4 (desktop), then if capabilities non-empty: int count + one str per capability (only non-empty strings are kept; anything else is dropped).
2. If key non-empty: C→S InitDiffieHandshake (empty). Else go to 6 in plaintext.
3. S→C InitDiffieHandshake: str encPrime, str encGenerator. Each hex → RSA public verify (PKCS#1 type 1, e=65537) → UTF-8 decimal → BigInt. Require p>2, g<p.
4. Private key: up to 10 tries of 30 random bytes (0..254) as hex; pub = g^priv mod p decimal; stop at first with ≥64 digits, else keep longest. C→S CompleteDiffieHandshake: str lowercase hex of RSA encrypt PKCS#1 type 2 of ASCII decimal pub.
5. S→C CompleteDiffieHandshake: str encServerPub, optional bool serverClientEncryption. shared = serverPub^priv mod p (abort if serverPub<2). RC4 key = minimal big-endian bytes of shared. Outgoing RC4 always; incoming RC4 (separate instance, same key) only if the bool is true. RC4 covers whole packets including the length and id, as one stream.
6. Encrypted: VersionCheck(int 401, str "", str ""), UniqueID(str machineId, str fingerprint 32 hex, str "WEB/0,0,0,0"), SSOTicket(str ticket, int ms since start).
7. S→C UniqueMachineID(str id) store it; AuthenticationOK(int accountId, int n, n×short, int identityId). Then send InfoRetrieve, EventLog("Login","socket","client.auth_ok","",0), GetFurnitureAliases.
- Before encryption only ClientHello/InitDiffie/CompleteDiffie may be sent.
- Ping (empty) → reply Pong (empty). LatencyPingRequest(int id) every 20 s optional.
- Errors: DisconnectReason(optional int), GenericError(int).
- UserObject: int id, str name, str figure, str sex, str customData, str realName, bool directMail, int respectTotal, int respectLeft, int petRespectLeft, bool streamPublishing, str lastAccess, bool nameChangeAllowed, bool safetyLocked, [bool tradeLocked, str nameColor], [int respectReplenishesLeft, int maxRespect].

## Protocol file (built into the client, `crates/proto/protocols/{major}.json`)
`{format:2, release{major, build}, handshake{subprotocol, client_type, capabilities[str], rsa_modulus[64-char hex lines]}, incoming{Name:id}, outgoing{Name:id}}`. Every field is required and unknown fields are rejected. `build` is the full release id the hello sends; `rsa_modulus` lines are concatenated and an empty list disables the key exchange. Names are stored already shortened (suffix `MessageEvent|MessageComposer|Event|Composer` stripped, brand removed) by the protocol sync tool; an id may be named only once per direction. Unlisted messages are neither sent nor read.

## Room entry
- NavigatorSettings(int homeRoomId, int roomIdToEnter): enter roomIdToEnter if >0, else home if ≥1.
- C→S OpenFlatConnection(int roomId, str password, int -1). Server pushes everything after.
- OpenConnection(int flatId). RoomReady(str model, int roomId). RoomProperty(str key floor|wallpaper|landscape|landscapeanim, str value). RoomEntryInfo(int roomId, bool isOwner) → send GetGuestRoom(id,1,0). RoomEntryTile(int x, int y, int dir).
- HeightMap(int width, int count, count×short): -1 not a tile; bit 1<<14 stacking blocked; height=(v&0x3FFF)/256. Arrives before FloorHeightMap.
- HeightMapUpdate(byte count, count×(u8 x, u8 y, short v)).
- FloorHeightMap(bool small, int fixedWallsHeight, str map rows split on '\r'; 'x' blocked else base36; int n areas×(int id,bool on,int x,int y,int w,int l,bool invert); int camX, int camY, float camZ).
- RoomVisualizationSettings(bool wallsHidden, int wallThickness, int floorThickness): multiplier 2^clamp(v,-2,1).
- Objects(int owners×(int id,str name), int n×ObjectData). ObjectData: int id, int typeId, int x, int y, int dir, str z, str sizeZ, int extra, StuffData, int expiry, int usagePolicy, int ownerId, [typeId<0: str staticClass]. ObjectAdd = ObjectData + str ownerName. ObjectUpdate = ObjectData. ObjectRemove(str id, bool expired, int picker, int delay, bool invisible). ObjectRemoveMultiple(int n×int, int picker, bool). ObjectDataUpdate(str id, StuffData). ObjectsDataUpdate(int n×(int id, StuffData)).
- StuffData: int word; format=word&0xFF, flags=word&0xFF00. 0 legacy(str), 1 map(int n×(str,str), state key "state"), 2 strings(int n×str, state [0]), 3 vote(str state,int result), 4 empty, 5 ints(int n×int, state [0]), 6 highscore(str state,int scoreType,int clearType,int n×(int score,int m×str)) never reads serial, 7 crackable(str state,int hits,int target). If flags&256: int serial, int seriesSize.
- Items(owners, int n×ItemData). ItemData: str id, int typeId, str location (":w=X,Y l=X,Y r|l" or legacy), str data, int expiry, int usagePolicy, int ownerId. ItemAdd +str owner. ItemRemove(str id, int picker, bool). ItemStateUpdate(int id, str data). ItemDataUpdate(str id, str data). ItemsStateUpdate(int n×(int,str)).
- Users(int n): int webId, str name, str motto, str figure, int index, int x, int y, str z, int dir, int type; type 1: str sex, int groupId, int groupStatus, str groupName, str swimFigure, int achievementScore, bool isModerator, str ignored, wornCollectibles(str, int k×(int,int,int)), int badgesRank, int ignored; type 2 pet: int subType, int ownerId, str ownerName, int rarity, bool saddle, bool riding, bool breed, bool harvest, bool revive, bool breedPerm, int level, str posture; type 3 bot: nothing; type 4: str sex, int ownerId, str ownerName, int k×short.
- UserUpdate(int n): int index, int x, int y, str z, int headDir, int bodyDir, int jumpingPower, str status, int ignored. Status split '/', parts "key a b": mv X,Y,Z; sit H [1]; lay H; wf; flatctrl; sign; gst; wav; swim; trd; others are postures.
- UserRemove(str index). UserChange(int index, str figure, str sex, str motto, int score, worn, int rank).
- Chat/Whisper/Shout: int index, str text, int gesture, int style, int links×(str,str,bool), int trackingId, [int receiver], [int bubbleWidth], [bool hideName], [≥8 bytes: int x, int y, [int]].
- UserTyping(int index, int typing). Dance(int idx,int style). Expression(int idx,int type). AvatarEffect(int idx,int effect,int delay). Sleep(int idx,bool). CarryObject/UseObject(int idx,int item).
- SlideObjectBundle(int fx,int fy,int tx,int ty,int n×(int id,str fz,str tz),int roller,[int type: 1|2 → int idx,str fz,str tz]).
- Composers: Chat(str,int style,int trackingId per room from 0), Shout(str,int), Whisper(str "name text",int), MoveAvatar(int x,int y), LookTo(int,int), Dance(int), AvatarExpression(int), Sign(int), ChangePosture(int), StartTyping, CancelTyping, Quit, GetGuestRoom(int id,int enter,int forward), Pong.
