"use strict";

const { saudacao, avisar_todos: avisarTodos } = hlmp.config;

hlmp.on("playerJoin", (player) => {
  player.sendMessage(saudacao.replace("{nome}", player.nickname));
  if (avisarTodos) hlmp.world.broadcast(`${player.nickname} chegou ao castelo.`);

  // Fica guardado no banco, mesmo depois de reiniciar o servidor.
  hlmp.storage.set("visitas", hlmp.storage.get("visitas", 0) + 1);
});

hlmp.command("online", { help: "quem está no castelo agora" }, (player) => {
  const nomes = hlmp.players.list().map((p) => p.nickname);
  const lista = nomes.slice(0, 10).join(", ");
  const resto = nomes.length > 10 ? ` e mais ${nomes.length - 10}` : "";
  player.sendMessage(`${nomes.length} online: ${lista}${resto}`);
});

hlmp.command("hora", { help: "a hora e o clima do mundo" }, (player) => {
  const { hour, minute, weather } = hlmp.world.time;
  const climas = {
    clear: "céu limpo",
    cloudy: "nublado",
    rain: "chuva",
    storm: "tempestade",
    fog: "neblina",
    snow: "neve",
  };
  const doisDigitos = (n) => String(n).padStart(2, "0");
  player.sendMessage(`${doisDigitos(hour)}:${doisDigitos(minute)}, ${climas[weather]}`);
});

hlmp.command("visitas", { help: "quantas vezes alguém entrou", permission: "moderator" }, (player) => {
  player.sendMessage(`Entradas até hoje: ${hlmp.storage.get("visitas", 0)}`);
});
