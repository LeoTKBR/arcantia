// Camada de compatibilidade: recursos com `package.json` e bloco `mafiahub`.
//
// Escrita do zero sobre a nossa própria API (api.js): traduz os nomes mais usados por scripts de
// servidor. O que não existe aqui lança um erro que diz isso, em vez de fingir que funcionou.
(function (kit) {
  "use strict";

  const REFUSED = "não suportado pela camada de compatibilidade";
  const refuse = (what) => {
    throw new Error(`${what}: ${REFUSED}`);
  };
  kit.hint = (e) => (e instanceof ReferenceError ? ` (${REFUSED}?)` : "");

  // O próprio JavaScript consulta estes nomes (await, JSON, conversão para texto).
  const PROBED = new Set(["then", "toJSON", "toString", "valueOf", "constructor"]);

  /** Objeto em que um nome desconhecido é um erro claro, e não `undefined`. */
  const strict = (name, members) =>
    new Proxy(Object.freeze(members), {
      get(target, key) {
        if (key in target || typeof key === "symbol" || PROBED.has(key)) return target[key];
        return refuse(`${name}.${key}`);
      },
      set: (_target, key) => refuse(`${name}.${String(key)} = ...`),
    });

  // ---------------------------------------------------------------------------------------
  // Jogadores
  // ---------------------------------------------------------------------------------------

  // Um objeto por jogador: os recursos costumam usá-lo como chave de Map.
  const known = new Map();
  const MAX_KNOWN = 5000;
  const nativePlayer = kit.player;

  kit.player = (view) => {
    const current = nativePlayer(view);
    const entry = known.get(view.id);
    if (entry) {
      entry.current = current;
      return entry.player;
    }
    if (known.size >= MAX_KNOWN) known.delete(known.keys().next().value);
    const cell = { current };
    cell.player = strict("player", {
      id: view.id,
      accountId: view.accountId.toString(16).padStart(32, "0"),
      nickname: view.nickname,
      house: view.house === "Unknown" ? "Unaffiliated" : view.house,
      get connected() { return cell.current.online; },
      get health() { return cell.current.health; },
      get maxHealth() { return cell.current.maxHealth; },
      get position() { return cell.current.position; },
      sendChat(text) { cell.current.sendMessage(text); },
      kick(reason = "") { cell.current.kick(reason); },
      toJSON: () => cell.current.toJSON(),
      toString: () => view.nickname,
    });
    known.set(view.id, cell);
    return cell.player;
  };

  const idOf = (player) => (player !== null && typeof player === "object" ? player.id : player);

  // ---------------------------------------------------------------------------------------
  // Eventos
  // ---------------------------------------------------------------------------------------

  const joined = ["playerJoin", (fn) => fn];
  const gone = ["playerLeave", (fn) => fn];

  /** Nome do evento → [evento nosso, adaptador do ouvinte]. */
  const SYSTEM = new Map([
    ["playerConnected", joined],
    ["playerConnect", joined],
    ["playerDisconnected", gone],
    ["playerDisconnect", gone],
    [
      "playerDied",
      ["playerDied", (fn) => (player, killer) => fn(player, killer?.entity?.id ?? null)],
    ],
    [
      "npcDied",
      [
        "entityDied",
        (fn) => (entity, killer) =>
          fn(entity.id, entity.def, killer?.id ?? null, killer ? [killer.id] : []),
      ],
    ],
    // Com alguém ouvindo, quem repassa a mensagem é o recurso: a original é cancelada.
    [
      "chatMessage",
      [
        "chat",
        (fn) => (player, message) => {
          try {
            kit.settle(fn(player, message));
          } catch (e) {
            kit.report(e);
          }
          return false;
        },
      ],
    ],
    [
      "chatCommand",
      [
        "command",
        (fn) => (player, command, args, raw) => {
          kit.settle(fn(player, raw ? `/${command} ${raw}` : `/${command}`, command, args));
        },
      ],
    ],
  ]);

  const on = (name, fn, once) => {
    const [event, adapt] = SYSTEM.get(name) ?? [`@${name}`, (f) => f];
    if (event === "chat") kit.host("decide");
    if (typeof fn !== "function") throw new TypeError("falta a função a executar");
    kit.listen(event, adapt(fn), { once, origin: fn });
  };

  const Events = strict("Events", {
    on: (name, fn) => on(String(name), fn, false),
    once: (name, fn) => on(String(name), fn, true),
    off: (name, fn) => kit.unlisten(SYSTEM.get(String(name))?.[0] ?? `@${name}`, fn),
    emit: (name, ...args) => kit.host("emit", { name: String(name), json: kit.pack(args) }),
  });

  // ---------------------------------------------------------------------------------------
  // Mundo, chat e exports
  // ---------------------------------------------------------------------------------------

  const WEATHER = [
    [/snow/, "snow"],
    [/storm|thunder/, "storm"],
    [/rain/, "rain"],
    [/fog|mist/, "fog"],
    [/cloud|overcast/, "cloudy"],
    [/clear|sun/, "clear"],
  ];

  const World = strict("World", {
    get hour() { return kit.host("time").hour; },
    get minute() { return kit.host("time").minute; },
    get second() { return kit.host("time").second; },
    get weather() { return kit.host("time").weather; },
    getPlayerCount: () => kit.host("time").players,
    setTime(hour, minute = 0) {
      kit.host("setTime", { hour: Number(hour) + Number(minute) / 60 });
    },
    setWeather(name) {
      const wanted = String(name).toLowerCase();
      const found = WEATHER.find(([pattern]) => pattern.test(wanted));
      if (!found) refuse(`World.setWeather("${name}")`);
      kit.host("setWeather", { weather: found[1] });
    },
  });

  const PlayerManager = strict("PlayerManager", {
    getAll: () => kit.host("players").map(kit.player),
    getById(id) {
      const view = kit.host("player", { player: id });
      return view ? kit.player(view) : undefined;
    },
  });

  const Chat = strict("Chat", {
    sendToAll(text) { kit.host("broadcast", { text: String(text) }); },
    sendToPlayer(player, text) {
      kit.host("message", { player: idOf(player), text: String(text) });
    },
  });

  const Exports = strict("Exports", { register: kit.publish });

  const Imports = strict("Imports", {
    get(name) {
      const found = kit.importFrom(name);
      if (!found) throw new Error(`o recurso "${name}" não está ativo`);
      return found;
    },
  });

  // No Node, o timer é um objeto.
  const timer = (repeat) => (fn, ms, ...args) => {
    const id = kit.schedule(fn, ms, args, repeat);
    const handle = { id, ref: () => handle, unref: () => handle };
    return handle;
  };

  kit.define({
    Events, World, PlayerManager, Chat, Exports, Imports,
    ExecutionEnvironment: strict("ExecutionEnvironment", { isServer: true, isClient: false }),
    setTimeout: timer(false),
    setInterval: timer(true),
    clearTimeout: kit.cancel,
    clearInterval: kit.cancel,
  });
});
