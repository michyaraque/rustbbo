const OWN_USER = 101;
const T = 3200;
const Sent = (name) =>
  class {
    constructor(...values) {
      this.sent = [name, ...values];
    }
  };
var Game2SetUserMoveTargetMessageComposer = Sent("move");
var Game2MakeSnowballMessageComposer = Sent("make");
var Game2ThrowSnowballAtHumanMessageComposer = Sent("human");
var Game2ThrowSnowballAtPositionMessageComposer = Sent("position");
var Game2RequestFullStatusUpdateMessageComposer = Sent("full");

const SOUNDS = {
  HBSTG_snowwar_get_snowball: "get",
  HBSTG_snowwar_hit1: "hit",
  HBSTG_snowwar_hit3: "down",
  HBSTG_snowwar_miss: "miss",
  HBSTG_snowwar_throw: "throw",
};
const POSTURES = ["stand", "run", "throw", "pick", "die"];

function randomizer(seed) {
  let state = seed;
  const next = (n) => {
    state = (Math.imul(state, 1103515245) + 12345) & 0x7fffffff;
    return (state >> 8) % n;
  };
  return next;
}

const fuse = (x, y, xDimension, yDimension, direction, height, canStandOn) => ({ x, y, xDimension, yDimension, direction, height, canStandOn });
const LEVEL = {
  width: 14,
  height: 12,
  heightMap: ["xx0000000000xx", "x000000000000x", ...Array(4).fill("00000000000000"), "000000xx000000", ...Array(3).fill("00000000000000"), "x000000000000x", "xx0000000000xx"].join("\r"),
  fuseObjects: [
    fuse(5, 3, 1, 1, 0, 2500, false),
    fuse(8, 8, 2, 1, 2, 4000, false),
    fuse(3, 7, 1, 1, 0, 0, true),
    fuse(11, 2, 1, 1, 0, 3200, false),
    fuse(2, 9, 2, 2, 0, 1500, false),
    fuse(3, 7, 1, 1, 0, 100, true),
    fuse(6, 10, 1, 1, 0, 6000, false),
  ],
};

const human = (id, x, y, team, extra = {}) => {
  const v = { hit: 5, balls: 5, bot: 0, timer: 0, state: 0, nx: x, ny: y, score: 0, user: 100 + id, ...extra };
  return [5, id, x * T, y * T, x, y, 3, v.hit, v.balls, v.bot, v.timer, v.state, v.nx, v.ny, v.nx * T, v.ny * T, v.score, team, v.user];
};
const machine = (id, x, y, balls) => [4, id, x * T, y * T, 2, 5, balls, 900 + id];
const pile = (id, x, y, balls) => [3, id, x * T, y * T, 12, balls, 900 + id];
const tree = (id, x, y, hits) => [2, id, x * T, y * T, 4, 3200, 900 + id, 4, hits];
const snowman = (id, x, y) => [6, id, x * T, y * T, 4, 5000, 6, 6, 0, 3, 0, 0];

function objectData(values) {
  const object = SnowWarGameObjectData.create(values[0], values[1]);
  values.forEach((value, index) => object.setVariable(index, value));
  if (values[0] === 5) for (const key of ["_name", "_mission", "_figure", "_sex"]) object[key] = "";
  return object;
}

const FIELDS = {
  1: ["_humanGameObjectId"],
  2: ["_humanGameObjectId", "_x", "_y"],
  3: ["_humanGameObjectId", "_targetHumanGameObjectId", "_trajectory"],
  4: ["_humanGameObjectId", "_targetX", "_targetY", "_trajectory"],
  7: ["_humanGameObjectId"],
  8: ["_snowBallGameObjectId", "_humanGameObjectId", "_targetX", "_targetY", "_trajectory"],
  11: ["_snowBallMachineReference"],
  12: ["_humanGameObjectId", "_snowBallMachineReference"],
  13: ["_snowmanGameObjectId", "_currentWave", "_waveEnemyCount"],
  14: ["_human"],
  15: ["_snowmanGameObjectId", "_outcome"],
};

function eventData([kind, ...values]) {
  const event = SnowWarGameEventData.create(kind);
  FIELDS[kind].forEach((field, index) => (event[field] = kind === 14 ? objectData(values) : values[index]));
  return event;
}

function statusData({ turn, checksum, events }) {
  const map = new HabboMap();
  for (let subturn = 0; subturn < 3; subturn++) map.add(subturn, events.filter(([at]) => at === subturn).map(([, ...event]) => eventData(event)));
  return { turn, checksum, events: map };
}

function createPlayer(mode, objects, ghost) {
  const engine = new SnowWarEngine({}, {});
  engine._sessionDataManager = { userId: OWN_USER };
  engine._isGhostEnabled = ghost !== "off";
  engine._ghostImmediateEnabled = ghost === "immediate";
  engine.outbox = [];
  engine.send = (message) => engine.outbox.push(message.sent);
  engine.initArena(0, 10, mode === 1 ? 1 : 2, [], mode);
  engine.gameArena.getCurrentStage().initialize(engine.gameArena, LEVEL);
  const messages = new SnowWarIncomingMessages(engine);
  messages.initGameObjects({ gameObjects: objects.map(objectData) });
  engine._gameState = SnowWarEngine.STATE_STAGE_RUNNING;
  engine.view.stopWaitingForSnowball = () => engine.view.log.push("ready");
  return { engine, messages, stage: engine.gameArena.getCurrentStage() };
}

function dumpObject(object) {
  const values = [];
  for (let index = 1; index < object.numberOfVariables; index++) values.push(object.getVariable(index));
  if (object instanceof HumanGameObject)
    values.push(Number(object._isMoving), object._snowballThrowTimer, object._pickPostureTimer, POSTURES.indexOf(object.posture));
  values.push(Number(object.isActive));
  return values;
}

function createRecorder({ engine, stage }) {
  let known = new Map();
  let order = "";
  let scores = "";
  let checked = -1;
  return () => {
    const frame = {};
    const current = new Map(stage.getGameObjects().map((object) => [object.gameObjectId, dumpObject(object)]));
    const ids = [...current.keys()];
    if (ids.join() !== order) frame.order = ids;
    order = ids.join();
    const delta = [];
    for (const [id, values] of current) {
      const before = known.get(id);
      if (before == null || before.length !== values.length) delta.push([id, ...values]);
      else {
        const changes = values.flatMap((value, index) => (value === before[index] ? [] : [index, value]));
        if (changes.length > 0) delta.push([id, changes]);
      }
    }
    known = current;
    if (delta.length > 0) frame.delta = delta;
    const turn = engine.gameArena.getTurnNumber() - 1;
    if (turn !== checked && engine.gameArena.getCheckSum(turn) != null) frame.checksum = [turn, engine.gameArena.getCheckSum(turn)];
    checked = turn;
    const total = engine.gameArena.getTeamScores().slice();
    if (total.join() !== scores) frame.scores = total;
    scores = total.join();
    const removed = stage.resetRemovedGameObjects().flatMap((object) => {
      if (object instanceof HumanGameObject) return [[object.gameObjectId]];
      return object instanceof SnowBallGameObject ? [[object.gameObjectId, Number(!object.isActive)]] : [];
    });
    if (removed.length > 0) frame.removed = removed;
    const log = engine.view.log.splice(0);
    if (log.length > 0) frame.log = log;
    const sent = engine.outbox.splice(0);
    if (sent.length > 0) frame.sent = sent;
    return frame;
  };
}

function fullStatus(server, status) {
  const objects = server.stage.getGameObjects().filter((object) => object.isActive && !object.isGhost);
  return { ...status, objects: objects.map((object) => Array.from({ length: object.numberOfVariables }, (_, index) => object.getVariable(index))) };
}

function inventEvents(random, server, turn, mode, state) {
  const events = [];
  const add = (...event) => events.push([random(3), ...event]);
  const all = server.stage.getGameObjects();
  const humans = all.filter((object) => object instanceof HumanGameObject);
  const givers = all.filter((object) => object instanceof SnowballGivingGameObject);
  for (const actor of humans) {
    if (actor.isDefeatedBot) continue;
    const choice = random(16);
    const id = actor.gameObjectId;
    if (choice < 2) add(2, id, random(14) * T, random(12) * T);
    else if ((choice === 2 || (mode === 2 && choice > 5 && choice < 10)) && humans.length > 1) {
      const rivals = mode === 2 ? humans.filter((human) => human.isBot !== actor.isBot && !human.isDefeatedBot) : humans;
      const target = (actor.isBot || rivals.length === 0) && state.snowman != null ? state.snowman : rivals[random(rivals.length)];
      if (target === actor || actor.snowballs < 1) continue;
      const at = target === state.snowman ? target.location3D : target.currentLocation;
      const trajectory = random(4);
      const subturn = random(3);
      if (target === state.snowman) events.push([subturn, 4, id, at.x, at.y, trajectory]);
      else events.push([subturn, 3, id, target.gameObjectId, trajectory]);
      events.push([subturn, 8, state.nextId++, id, at.x, at.y, trajectory]);
    } else if (choice === 3 && actor.snowballs > 0) {
      const [x, y, trajectory, subturn] = [random(14) * T, random(12) * T, random(3), random(3)];
      events.push([subturn, 4, id, x, y, trajectory], [subturn, 8, state.nextId++, id, x, y, trajectory]);
    } else if (choice === 4) add(7, id);
    else if (choice === 5) {
      const giver = givers.find((object) => object.location3D.distanceTo(actor.currentLocation) < 4 * T);
      if (giver != null) add(12, id, giver.gameObjectId);
    }
  }
  for (const giver of givers) if (giver instanceof SnowballMachineGameObject && random(12) === 0) add(11, giver.gameObjectId);
  const leaver = state.leavers[turn];
  if (leaver != null) add(1, leaver);
  if (mode === 2) {
    const objective = state.snowman;
    if (turn % 40 === 5 && objective.outcome === 0 && objective.enemiesRemaining === 0 && objective.currentWave < 3) add(13, objective.gameObjectId, objective.currentWave + 1, 2);
    if (turn % 40 === 7 || turn % 40 === 9) {
      const spawn = [2 + random(10), random(2) * 11];
      add(14, ...human(state.nextId++, ...spawn, 2, { bot: 1, user: 0, hit: 1 }));
    }
    if (turn === state.finish) add(15, objective.gameObjectId, 3);
  }
  return events;
}

function runScenario({ name, mode, seed, turns, ghost = "off", objects, leavers = {}, faults = {}, stalls = {}, commands = false, finish = -1 }) {
  const random = randomizer(seed);
  const server = createPlayer(mode, objects, "off");
  const client = createPlayer(mode, objects, ghost);
  const kinds = {};
  let active = null;
  SnowWarEngine._sharedSoundManager = { playSound: (sound) => active?.engine.view.log.push(SOUNDS[sound]), stopSound() {} };
  const state = { nextId: 1000, leavers, finish, snowman: server.stage.snowmanObjective };
  const record = createRecorder(client);
  const steps = [];
  const initial = record();
  let backlog = [];
  let needsFull = false;
  for (let turn = 0; turn < turns; turn++) {
    for (let subturn = 0; subturn < 3; subturn++) server.engine.gameArena.pulse();
    server.stage.resetRemovedGameObjects();
    const events = inventEvents(random, server, turn, mode, state).sort((a, b) => a[0] - b[0]);
    for (const [, kind] of events) kinds[kind] = (kinds[kind] ?? 0) + 1;
    const status = { turn, checksum: server.engine.gameArena.getCheckSum(turn) | 0, events };
    const full = needsFull && random(3) === 0 ? fullStatus(server, status) : null;
    server.messages.handleGameStatus(statusData(status));
    active = client;
    const step = { statuses: [], frames: [] };
    if (full != null) {
      step.full = full;
      const parsed = { gameStatus: statusData(status), gameObjects: { gameObjects: full.objects.map(objectData) }, mode };
      client.messages.onFullGameStatus({ getParser: () => ({ fullStatus: parsed }) });
      needsFull = false;
      backlog = [];
    } else {
      backlog.push({ ...status, checksum: status.checksum + (faults[turn] ?? 0) });
      if (stalls[turn] == null) {
        for (const pending of backlog) client.messages.handleGameStatus(statusData(pending));
        step.statuses = backlog;
        backlog = [];
      }
    }
    for (let subturn = 0; subturn < 3; subturn++) {
      const frame = { ms: 45 + random(30) };
      if (commands && random(4) === 0) {
        const command = [["move", random(14), random(12)], ["make"], ["position", random(14), random(12), random(3)], ["human", 2, random(4)]][random(4)];
        frame.command = command;
        const engine = client.engine;
        if (command[0] === "move") engine.moveOwnAvatarTo(command[1], command[2]);
        else if (command[0] === "make") engine.makeSnowball();
        else if (command[0] === "position") engine.throwSnowballAt(command[1], command[2], command[3]);
        else engine.throwSnowballAtHuman(command[1], command[2]);
      }
      client.engine.update(frame.ms);
      Object.assign(frame, record());
      for (const entry of frame.log ?? []) kinds[entry] = (kinds[entry] ?? 0) + 1;
      if (frame.sent?.some(([kind]) => kind === "full")) needsFull = true;
      step.frames.push(frame);
    }
    active = null;
    steps.push(step);
  }
  kinds.wave = server.stage.snowmanObjective?.currentWave;
  kinds.outcome = server.stage.snowmanObjective?.outcome;
  return { name, mode, ghost, ownUser: OWN_USER, level: LEVEL, objects, initial, steps, kinds };
}

function runScenarios() {
  const field = [machine(20, 4, 5, 2), pile(21, 9, 4, 12), pile(22, 1, 3, 0), tree(23, 7, 4, 0), tree(24, 5, 8, 3)];
  const teams = [human(1, 3, 4, 1), human(2, 8, 5, 2), human(3, 4, 6, 1, { hit: 1 }), human(4, 10, 6, 2, { nx: 11, ny: 6 }), human(5, 6, 5, 2, { hit: 2 })];
  const flying = [1, 90, 5 * T, 4 * T, 3000, 135, 1, 14, 2, 9, 1800];
  return [
    runScenario({ name: "teams", mode: 0, seed: 11, turns: 150, objects: [...teams, ...field, flying], leavers: { 110: 5 }, faults: { 60: 1 }, stalls: { 130: 1, 131: 1, 132: 1, 133: 1, 134: 1 } }),
    runScenario({ name: "death match", mode: 1, seed: 29, turns: 90, objects: [...teams.map((player) => player.with(17, 1)), ...field] }),
    runScenario({ name: "cooperative", mode: 2, seed: 47, turns: 150, objects: [human(1, 3, 4, 1), human(2, 8, 5, 1), ...field, snowman(30, 7, 7)], finish: 140 }),
    runScenario({ name: "large user ids", mode: 0, seed: 5, turns: 12, objects: [...teams.map((player) => player.with(18, player[18] + 1e9)), ...field] }),
    runScenario({ name: "ghost", mode: 0, seed: 83, turns: 80, ghost: "scheduled", commands: true, objects: [...teams.slice(0, 3), ...field], faults: { 50: 2 } }),
    runScenario({ name: "immediate ghost", mode: 0, seed: 97, turns: 40, ghost: "immediate", commands: true, objects: [...teams.slice(0, 2), ...field] }),
  ];
}
