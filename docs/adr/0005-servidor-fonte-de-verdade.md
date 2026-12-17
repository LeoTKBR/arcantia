# ADR 0005 — Servidor como fonte de verdade, contas e personagem no banco

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

Na versão 1, o jogador digitava apelido e casa no launcher e o mod anunciava isso no `Hello`: o cliente
decidia quem era. Para um servidor público isso não serve: qualquer um se passa por qualquer um, e o
personagem não sobrevive a uma troca de PC.

## Decisão

- Contas (usuário + senha) são criadas **no servidor**, pelo launcher, via portal de contas.
- O login devolve um **token de sessão** (24 h). O mod apresenta só o token no `Hello`; o servidor
  descobre a conta pelo token e envia o personagem do banco no `Welcome`.
- Conta nova: o launcher escolhe casa e corpo (`CreateCharacter`). O visual é feito no **criador de
  personagem do próprio jogo** na primeira entrada; o mod captura o resultado e envia (`SubmitLook`), e o
  servidor valida e grava. Depois disso o visual sempre vem do servidor e o mod só o aplica.
- Posição, progresso (XP/nível) e regras de combate também vêm do servidor.
- O mod entra no mundo direto, sem passar pelo menu do jogo (`runtime::bootstrap`).

## Consequências

- O cliente é "burro": executa o que o servidor manda. Trapaças locais não alteram o estado oficial.
- Protocolo incompatível com a v1 (`PROTOCOL_VERSION = 2`).
- O bootstrap e a aplicação/captura do visual dependem de funções do jogo localizadas por nome. Isso
  **compila, mas não foi validado no jogo** (fase 1 do roadmap).
