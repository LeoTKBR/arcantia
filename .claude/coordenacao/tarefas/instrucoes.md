# Tarefa: instrucoes (`INSTRUCTIONS.md`, o manual de quem desenvolve para o próprio servidor)

Pedido do dono (resumo fiel): gerar na raiz uma estrutura que explique como adicionar coisas customizadas, estruturas
próprias, "mods de mods" e conteúdos customizados dentro do ecossistema. Um agente revisa **todo** o projeto e escreve,
em detalhes e de forma **didática**, o `INSTRUCTIONS.md` na raiz: tudo sobre o mod e o servidor e tudo o que já dá para
desenvolver **na versão atual**. O README diz que esse arquivo existe e para que serve. **Sistemas novos que forem
sendo criados devem entrar nele**, para que os desenvolvedores de servidor entendam e consigam criar coisas para o
servidor deles com esse ecossistema.

## Entregas

1. `INSTRUCTIONS.md` na raiz (pt-BR, com um parágrafo curto em inglês no topo apontando que o texto é em português).
2. Seção curta sobre ele no `README.md` (inglês) e no `README.pt-BR.md` (português), só essa seção.
3. Regra permanente: todo sistema novo (ou mudança no que o dono/desenvolvedor pode customizar) atualiza o
   `INSTRUCTIONS.md`: na definição de pronto do `CLAUDE.md`, em `docs/ia.md`, nas skills que criam sistemas
   (`server-to-client-system`, `map-system`, `server-content`, `server-mods`, `parallel-agents`) e um lembrete no
   `remind.mjs` (com casos em `test-hooks.mjs`).

## Fonte da verdade

O código e os docs do diretório de trabalho (inclusive o mapa do servidor v6, ainda sem commit). Nada inventado:
cada campo, função, evento, permissão, comando e caminho citado precisa existir.
