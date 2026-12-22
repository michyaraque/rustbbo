import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import vm from "node:vm";

const [root, out] = process.argv.slice(2);
const game = "game/game/snowwar";
const data = "game/communication/messages/parser/game/snowwar/data";

const context = vm.createContext({ console, Date, __name: (f) => f });
vm.runInContext(
  `
  var Component = class { constructor() { this.disposed = false; } queueInterface() {} registerUpdateReceiver() {} removeUpdateReceiver() {} };
  var GamesMainViewController = class { updateGameStartingStatus() {} close() {} };
  var GameArenaView = class {
    constructor(engine) { engine.view = this; this.log = []; }
    addPendingFuseObjects() {} update() {} updateGamesLeft() {}
    stopWaitingForSnowball() {} flashOwnScore(gained) { this.log.push(gained ? "gain" : "loss"); }
    showChecksumError(color) { this.log.push(color); }
  };
  var AvatarAction = { POSTURE_SNOWWAR_RUN: "run", POSTURE_SNOWWAR_DIE_BACK: "die", POSTURE_SNOWWAR_DIE_FRONT: "front", POSTURE_SNOWWAR_PICK: "pick", POSTURE_SNOWWAR_THROW: "throw", POSTURE_STAND: "stand" };
  var ClassUtils = {};
  for (let name of ["WindowManager", "CommunicationManager", "ConfigurationManager", "LocalizationManager", "RoomSessionManager", "SoundManager", "RoomUI", "Catalog", "Help", "FriendList", "GroupsManager"])
    globalThis["IIDHabbo" + name] = class {};
  var IIDSessionDataManager = class {}, IIDAvatarRenderManager = class {}, IIDRoomEngine = class {};
  var __ocWords;
  `,
  context,
);
for (const file of [
  "other/flash/utils/FlashProxy.js",
  "core/utils/HabboMap.js",
  "game/sound/HabboSoundTypesEnum.js",
  ...["JavaMathUtil", "SquareRoot", "QuickRandom", "Direction8", "Direction360", "Location3D", "CollisionDetection", "AbstractAStarNode"].map((n) => `${game}/utils/${n}.js`),
  ...["parseSnowStormMode", "parseSnowmanOutcome", "snowStormModeFromTeamCount"].map((n) => `${data}/${n}.js`),
  `${data}/object/SnowWarGameObjectData.js`,
  `${data}/event/SnowWarGameEventData.js`,
  ...["Human", "Snowball", "SnowballMachine", "SnowballPile", "Snowman", "Tree"].map((n) => `${data}/object/${n}GameObjectData.js`),
  ...["CreateBot", "CreateSnowball", "HumanGetsSnowballsFromMachine", "HumanLeftGame", "HumanStartsToMakeASnowball", "HumanThrowsSnowballAtHuman", "HumanThrowsSnowballAtPosition", "MachineCreatesSnowball", "NewMoveTarget", "SnowmanFinish", "SnowmanWave"].map((n) => `${data}/event/${n}EventData.js`),
  `${game}/Tile.js`,
  ...["SnowWar", "Human", "SnowBall", "SnowballGiving", "SnowballMachine", "SnowballPile", "SnowmanObjective", "Tree"].map((n) => `${game}/gameobjects/${n}GameObject.js`),
  ...["SnowWarGame", "CreateSnowball", "DeferredGameEvents", "HumanGetsSnowballsFromMachine", "HumanJoinedGame", "HumanLeftGame", "HumanStartsToMakeASnowball", "HumanThrowsSnowballAtHuman", "HumanThrowsSnowballAtPosition", "MachineCreatesSnowball", "NewMoveTarget", "SnowmanObjectiveFinished", "SnowmanObjectiveWave"].map((n) => `${game}/events/${n}Event.js`),
  ...["DefaultGameStage", "SynchronizedGameStage", "SynchronizedGameArena"].map((n) => `${game}/arena/${n}.js`),
  `${game}/SnowWarGameArena.js`,
  `${game}/SnowWarGameStage.js`,
  `${game}/enum/SnowWarViewMode.js`,
  `${game}/SnowWarEngine.js`,
  `${game}/SnowWarIncomingMessages.js`,
])
  vm.runInContext(readFileSync(join(root, file), "utf8"), context, { filename: file });

vm.runInContext(readFileSync(new URL("./snowwar_scenarios.js", import.meta.url), "utf8"), context, { filename: "scenarios" });
const golden = context.runScenarios();
writeFileSync(out, gzipSync(JSON.stringify(golden), { level: 9 }));
for (const { name, steps, kinds } of golden) console.log(name, `${steps.length} steps`, JSON.stringify(kinds));
