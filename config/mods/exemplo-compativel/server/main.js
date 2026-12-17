"use strict";

// Para usar, no server.toml:
//
//   [mods]
//   compat = true
//
//   [mods.permissions]
//   exemplo-compativel = ["chat"]

Events.on("playerConnected", (player) => {
  player.sendChat(`Bem-vindo, ${player.nickname}!`);
});

Events.on("chatCommand", (player, _message, command) => {
  if (command !== "contagem") return;
  const casa = PlayerManager.getAll().filter((p) => p.house === player.house);
  player.sendChat(`${World.getPlayerCount()} online, ${casa.length} da sua casa.`);
});

Events.on("resourceStart", (name) => {
  if (name === "exemplo-compativel") console.log("recurso iniciado");
});
