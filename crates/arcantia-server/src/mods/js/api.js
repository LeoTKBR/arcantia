// API dos mods da ARCANTIA (`arcantia`), executada dentro de cada runtime antes do mod.
//
// `rawHost(op, json)` é a única saída: devolve "=" + JSON (ou só "=") se deu certo e "!" + mensagem
// se falhou. Permissões e limites são conferidos do outro lado (Rust), nunca aqui.
//
// Devolve `{ dispatch, kit }`: o Rust chama `dispatch(tipo, json)` a cada evento; `kit` é usado pela
// camada de compatibilidade (compat.js).
(function (rawHost, compile, boot) {
  "use strict";

  const { parse, stringify } = JSON;
  // Cresce a cada evento: é como um `Player` guardado sabe que precisa se atualizar.
  let epoch = 0;

  const kit = {
    player: (view) => new Player(view),
    /** Acréscimo a uma mensagem de erro (compat.js). */
    hint: () => "",
  };

  const revive = (_key, v) => {
    if (v !== null && typeof v === "object") {
      if (v.$player) return kit.player(v.$player);
      if (v.$entity) return new Entity(v.$entity);
    }
    return v;
  };

  /** JSON do que sai deste mod. Funções não atravessam. */
  const pack = (value) =>
    stringify(value, (_key, v) => {
      if (typeof v === "function") throw new TypeError("funções não podem ser enviadas nem guardadas");
      return v;
    });

  function host(op, args) {
    const out = rawHost(op, stringify(args ?? null));
    if (out[0] !== "=") throw new Error(out.slice(1));
    return out.length > 1 ? parse(out.slice(1), revive) : undefined;
  }

  // ---------------------------------------------------------------------------------------
  // Erros e textos
  // ---------------------------------------------------------------------------------------

  function describe(e) {
    // Sem memória nem para criar o erro, o motor lança null.
    if (e === null)
      return 'memória esgotada: limite em memory_mb, na seção [mods] (ou o script fez "throw null")';
    if (!(e instanceof Error)) return `valor lançado: ${inspect(e)}`;
    const title = e.name === "Error" ? e.message : `${e.name}: ${e.message}`;
    const frames = String(e.stack ?? "")
      .split("\n")
      .map((l) => l.trim())
      .filter((l) => l && !l.includes("arcantia:") && !l.includes("(native)"))
      .slice(0, 5);
    return [title + kit.hint(e), ...frames].join("\n");
  }

  function inspect(v) {
    if (typeof v === "string") return v;
    if (v instanceof Error) return describe(v);
    if (v instanceof Player || v instanceof Entity) return `${v} (#${v.id})`;
    if (typeof v === "function") return `[função ${v.name || "anônima"}]`;
    try {
      return (typeof v === "object" && stringify(v)) || String(v);
    } catch {
      return String(v);
    }
  }

  const report = (e) => host("error", { text: describe(e) });

  /** Um erro dentro de uma promessa também vai para o registro. */
  const settle = (out) => {
    if (out !== null && typeof out === "object" && typeof out.then === "function") {
      Promise.resolve(out).catch(report);
    }
  };

  /** Executa uma função do mod; um erro vai para o registro e não atinge as outras. */
  const attempt = (fn) => {
    try {
      const out = fn();
      settle(out);
      return out;
    } catch (e) {
      report(e);
      return undefined;
    }
  };

  const callable = (fn) => {
    if (typeof fn !== "function") throw new TypeError("falta a função a executar");
    return fn;
  };

  // ---------------------------------------------------------------------------------------
  // Eventos
  // ---------------------------------------------------------------------------------------

  const handlers = new Map();

  function listen(event, fn, { once = false, origin = fn } = {}) {
    callable(fn);
    let list = handlers.get(event);
    if (!list) {
      host("listen", { event, on: true });
      handlers.set(event, (list = []));
    }
    list.push({ fn, once, origin });
  }

  function keep(event, test) {
    const left = (handlers.get(event) ?? []).filter(test);
    if (left.length > 0) handlers.set(event, left);
    else if (handlers.delete(event)) host("listen", { event, on: false });
  }

  const unlisten = (event, origin) => keep(event, (h) => h.origin !== origin);

  /** Os ouvintes de agora; os de `once` já saem da lista. */
  function due(event) {
    const list = [...(handlers.get(event) ?? [])];
    if (list.some((h) => h.once)) keep(event, (h) => !h.once);
    return list;
  }

  const BUILTIN = new Set([
    "playerJoin",
    "playerLeave",
    "chat",
    "command",
    "playerDied",
    "entityDied",
    "levelUp",
    "doorChanged",
    "chestOpened",
    "teleported",
    "zoneEntered",
    "zoneLeft",
    "waypointDiscovered",
    "tickMinute",
    "modStop",
  ]);

  const eventKey = (name) => {
    if (BUILTIN.has(name) || /^[a-z0-9][a-z0-9_-]*:./.test(name)) return name;
    throw new Error(
      `evento desconhecido: "${name}" (existem: ${[...BUILTIN].join(", ")} e os de outros mods, "id:nome")`,
    );
  };

  // ---------------------------------------------------------------------------------------
  // Jogadores e criaturas
  // ---------------------------------------------------------------------------------------

  /** Jogador. Os dados são os do momento do evento e se atualizam sozinhos nos seguintes. */
  class Player {
    #view;
    #online = true;
    #epoch = epoch;

    constructor(view) {
      this.#view = view;
    }

    #live() {
      if (this.#epoch !== epoch) {
        this.#epoch = epoch;
        const view = host("player", { player: this.#view.id });
        this.#online = view !== undefined && view !== null;
        if (this.#online) this.#view = view;
      }
      return this.#view;
    }

    #change(op, args) {
      const out = host(op, { player: this.#view.id, ...args });
      this.#epoch = -1;
      return out;
    }

    get id() { return this.#view.id; }
    get accountId() { return this.#view.accountId; }
    get nickname() { return this.#view.nickname; }
    get house() { return this.#view.house; }
    get gender() { return this.#view.gender; }
    get role() { return this.#view.role; }
    get online() { return this.#live() && this.#online; }
    get level() { return this.#live().level; }
    get experience() { return this.#live().experience; }
    get health() { return this.#live().health; }
    get maxHealth() { return this.#live().maxHealth; }
    get alive() { return this.#live().alive; }
    get gold() { return this.#live().gold; }
    get position() { return this.#live().position; }

    /** `{ gold, items: [{ item, quantity }] }` ou `null` se já saiu. */
    inventory() { return host("inventory", { player: this.id }); }
    sendMessage(text) { return host("message", { player: this.id, text: inspect(text) }); }
    kick(reason = "") { return this.#change("kick", { reason: String(reason) }); }
    giveItem(item, quantity = 1, reason = "") {
      return this.#change("giveItem", { item, quantity, reason: String(reason) });
    }
    takeItem(item, quantity = 1) { return this.#change("takeItem", { item, quantity }); }
    addGold(amount, reason = "") {
      return this.#change("addGold", { amount, reason: String(reason) });
    }
    /** Leva o jogador a `x, y, z` (cm), virado para `yaw` (graus). Exige a permissão `map`. */
    teleport(x, y, z, yaw = 0) {
      return this.#change("map.teleport", { position: vec(x, y, z), yaw: Number(yaw) });
    }

    toJSON() { return { $player: this.#view }; }
    toString() { return this.nickname; }
  }

  /** Criatura ou NPC. */
  class Entity {
    #view;
    #exists = true;
    #epoch = epoch;

    constructor(view) {
      this.#view = view;
    }

    #live() {
      if (this.#epoch !== epoch) {
        this.#epoch = epoch;
        const now = host("entity", { entity: this.#view.id });
        this.#exists = now !== undefined && now !== null;
        if (this.#exists) this.#view = now;
      }
      return this.#view;
    }

    get id() { return this.#view.id; }
    get def() { return this.#view.def; }
    get kind() { return this.#view.kind; }
    get name() { return this.#view.name; }
    get level() { return this.#view.level; }
    get exists() { return this.#live() && this.#exists; }
    get health() { return this.#live().health; }
    get maxHealth() { return this.#live().maxHealth; }
    get alive() { return this.#live().alive; }
    get position() { return this.#live().position; }

    remove() {
      this.#epoch = -1;
      return host("removeEntity", { entity: this.id });
    }

    toJSON() { return { $entity: this.#view }; }
    toString() { return this.name; }
  }

  const idOf = (v) => (v !== null && typeof v === "object" ? v.id : v);

  /** `{ x, y, z }` (cm). Um valor que não é número vira `null` no JSON e o servidor recusa. */
  const vec = (x, y, z) => ({ x: Number(x), y: Number(y), z: Number(z) });

  const entityOrNull = (view) => (view ? new Entity(view) : null);

  // ---------------------------------------------------------------------------------------
  // Timers
  // ---------------------------------------------------------------------------------------

  const timers = new Map();
  let nextTimer = 1;

  function schedule(fn, ms, args, repeat) {
    callable(fn);
    const id = nextTimer++;
    host("timer", { id, ms: Number(ms) || 0, repeat });
    timers.set(id, { fn, args, repeat });
    return id;
  }

  function cancel(timer) {
    const id = idOf(timer);
    if (timers.delete(id)) host("clearTimer", { id });
  }

  // ---------------------------------------------------------------------------------------
  // Arquivos do mod (CommonJS) e o que ele publica
  // ---------------------------------------------------------------------------------------

  const modules = new Map();

  function requireFrom(from) {
    return function require(spec) {
      const path = host("resolve", { from, spec: String(spec) });
      const cached = modules.get(path);
      if (cached) return cached.exports;
      const module = { id: path, filename: path, loaded: false, exports: {} };
      modules.set(path, module);
      try {
        if (path.endsWith(".json")) {
          module.exports = parse(host("file", { path }));
        } else {
          const dir = path.slice(0, Math.max(0, path.lastIndexOf("/")));
          const run = compile(path);
          run.call(module.exports, module.exports, requireFrom(path), module, path, dir);
        }
      } catch (e) {
        modules.delete(path);
        throw e;
      }
      module.loaded = true;
      return module.exports;
    };
  }

  const exported = new Map();

  function publish(name, value) {
    host("export", { name: String(name), callable: typeof value === "function" });
    exported.set(String(name), value);
  }

  /** O que outro mod publicou, ou `null` se ele não está ativo. */
  function importFrom(id) {
    const names = host("import", { mod: String(id) });
    if (!names) return null;
    const out = {};
    for (const [name, isFunction] of Object.entries(names)) {
      const call = (...args) => host("call", { mod: String(id), name, json: pack(args) });
      if (isFunction) out[name] = call;
      else Object.defineProperty(out, name, { enumerable: true, get: () => call() });
    }
    return Object.freeze(out);
  }

  // ---------------------------------------------------------------------------------------
  // arcantia
  // ---------------------------------------------------------------------------------------

  const commands = new Map();

  const logger = (level) => (...parts) =>
    void host("log", { level, text: parts.map(inspect).join(" ") });

  const freeze = (v) => {
    if (v === null || typeof v !== "object") return v;
    // Pelos descritores: ler um `get` aqui já faria um pedido ao mundo.
    for (const d of Object.values(Object.getOwnPropertyDescriptors(v))) freeze(d.value);
    return Object.freeze(v);
  };

  const arcantia = {
    id: boot.id,
    version: boot.version,
    config: boot.config,

    on(event, fn) { listen(eventKey(event), fn); },
    once(event, fn) { listen(eventKey(event), fn, { once: true }); },
    off(event, fn) { unlisten(eventKey(event), fn); },
    emit(name, ...args) { host("emit", { name: String(name), json: pack(args) }); },

    command(name, options, fn) {
      if (typeof options === "function") [options, fn] = [{}, options];
      callable(fn);
      const { help = "", permission = null } = options ?? {};
      const key = host("command", { name: String(name), help: String(help), permission });
      commands.set(key, fn);
    },

    players: {
      list: () => host("players").map(kit.player),
      get: (id) => {
        const view = host("player", { player: idOf(id) });
        return view ? kit.player(view) : null;
      },
      find(nickname) {
        const wanted = String(nickname).toLowerCase();
        return arcantia.players.list().find((p) => p.nickname.toLowerCase() === wanted) ?? null;
      },
    },

    world: {
      get time() { return host("time"); },
      setTime: (hour, minute = 0) => host("setTime", { hour: Number(hour) + Number(minute) / 60 }),
      setWeather: (weather) => host("setWeather", { weather }),
      broadcast: (text) => host("broadcast", { text: inspect(text) }),
      spawnEntity: (def, position, { yaw = 0, respawn = false } = {}) =>
        entityOrNull(host("spawnEntity", { def, position, yaw, respawn })),
      entity: (id) => entityOrNull(host("entity", { entity: idOf(id) })),
      removeEntity: (id) => host("removeEntity", { entity: idOf(id) }),
    },

    map: {
      /** Leva o jogador a `x, y, z` (cm), virado para `yaw` (graus). `false` se ele já saiu. */
      teleport: (player, x, y, z, yaw = 0) =>
        host("map.teleport", { player: idOf(player), position: vec(x, y, z), yaw: Number(yaw) }),
      /** `"open"`, `"closed"` (tira a tranca) ou `"locked"`. */
      setDoor: (object, state) => host("map.setDoor", { object: idOf(object), state: String(state) }),
      /** `[{ id, key, type, name, position, door }]` */
      objects: () => host("map.objects"),
      /** `{ id, name, pvp, safe }` ou `null`. */
      zoneOf: (player) => host("map.zoneOf", { player: idOf(player) }),
    },

    storage: {
      get: (key, fallback) => host("storage.get", { key: String(key) }) ?? fallback,
      set(key, value) {
        const json = pack(value);
        if (json === undefined) throw new TypeError("undefined não pode ser guardado; use storage.delete");
        host("storage.set", { key: String(key), json });
      },
      delete: (key) => host("storage.delete", { key: String(key) }),
      keys: (prefix = "") => host("storage.keys", { prefix: String(prefix) }),
    },

    exports: publish,
    mod: importFrom,
    log: Object.assign(logger("info"), {
      info: logger("info"),
      warn: logger("warn"),
      error: logger("error"),
    }),
  };

  freeze(arcantia);

  const define = (values) => {
    for (const [name, value] of Object.entries(values)) {
      Object.defineProperty(globalThis, name, { value, enumerable: false });
    }
  };

  define({
    console: freeze({
      log: arcantia.log.info,
      info: arcantia.log.info,
      debug: arcantia.log.info,
      warn: arcantia.log.warn,
      error: arcantia.log.error,
    }),
  });

  if (boot.native) {
    define({
      arcantia,
      setTimeout: (fn, ms, ...args) => schedule(fn, ms, args, false),
      setInterval: (fn, ms, ...args) => schedule(fn, ms, args, true),
      clearTimeout: cancel,
      clearInterval: cancel,
    });
  }

  Object.assign(kit, {
    host, pack, report, settle, listen, unlisten, schedule, cancel, publish, importFrom, define,
  });

  // ---------------------------------------------------------------------------------------
  // Entrada
  // ---------------------------------------------------------------------------------------

  /** Ouvintes que podem decidir: `false` cancela; um texto substitui (só no chat). */
  function decide(event, args, onText) {
    let cancelled = false;
    for (const h of due(event)) {
      attempt(() => {
        const out = h.fn(...args());
        if (out === false || (onText && typeof out === "string")) {
          host("decide");
          if (out === false) cancelled = true;
          else onText(out);
        }
        return out;
      });
    }
    return cancelled;
  }

  const kinds = {
    run({ main }) {
      const require = requireFrom("");
      for (const path of main) require(`./${path}`);
    },
    event({ name, args }) {
      for (const h of due(name)) attempt(() => h.fn(...args));
    },
    chat({ player, text }) {
      const cancelled = decide("chat", () => [player, text], (changed) => (text = changed));
      return cancelled ? null : text;
    },
    commandEvent({ player, name, args, raw }) {
      return decide("command", () => [player, name, [...args], raw]);
    },
    command({ player, name, args, raw }) {
      attempt(() => commands.get(name)?.(player, args, raw));
    },
    timer({ id }) {
      const timer = timers.get(id);
      if (!timer) return;
      if (!timer.repeat) timers.delete(id);
      attempt(() => timer.fn(...timer.args));
    },
    export({ name, args }) {
      const value = exported.get(name);
      const out = typeof value === "function" ? value(...(args ?? [])) : value;
      if (out !== null && typeof out === "object" && typeof out.then === "function") {
        throw new Error("uma função publicada não pode ser assíncrona");
      }
      return out;
    },
  };

  function dispatch(kind, json) {
    epoch += 1;
    try {
      const out = pack(kinds[kind](parse(json, revive)));
      return out === undefined ? "=" : `=${out}`;
    } catch (e) {
      return `!${describe(e)}`;
    }
  }

  return { dispatch, kit };
});
