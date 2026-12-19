# ADR 0014 — Como os jogadores chegam no servidor

- **Status:** aceito (substitui o [ADR 0011](0011-upnp.md))
- **Data:** 2026-12-17

## Contexto

O UPnP falhava numa rede comum e o painel só dizia "abra manualmente". A investigação achou defeitos nossos e
limites de rede que nenhum código resolve:

| Causa | De quem é |
|---|---|
| Busca feita em `0.0.0.0`: com placas virtuais (WSL, Hyper-V, VPN) as respostas não chegam | nosso |
| Espera de resposta menor que o prazo que o próprio protocolo dá ao roteador | nosso |
| Uma tentativa só, ao iniciar; IP que muda e roteador que reinicia perdiam a porta | nosso |
| Outro aparelho com UPnP (repetidor, segundo roteador) tomado pelo roteador da internet | nosso |
| Painel oferecendo o IP da rede local como "endereço para divulgar" | nosso |
| Launcher trocando a porta digitada pela que o servidor informa (quebra túneis e portas trocadas) | nosso |
| Switch ou ponto de acesso que não repassa multicast | rede, contornável |
| Roteador só com NAT-PMP/PCP | rede, contornável |
| UPnP desligado no roteador, dois roteadores, CGNAT | rede, só o dono resolve |

## Decisão

Tudo em `crates/arcantia-server/src/net/reach/`, numa tarefa que roda enquanto o servidor está ligado. O servidor
sobe sem esperar por ela.

1. **Placa certa** (`local.rs`): a que tem roteador e a rota padrão. A busca UPnP sai por ela, por multicast e
   direto ao roteador.
2. **Abrir** (`igd.rs`, `pmp.rs`): UPnP, depois PCP e NAT-PMP. Só no roteador da rota padrão, ou num aparelho
   que tenha mesmo o nosso IP público. Porta ocupada por outro aparelho: usa outra porta de fora. Sobra nossa de
   um IP antigo: é removida. Regra feita à mão: é respeitada.
3. **Repetir**: a cada 10 min com tudo certo (renova o prazo de 1 h); de 30 s a 5 min enquanto não.
4. **Uma porta só**: o portal de contas também atende em TCP na porta do jogo. O cliente procura nela e depois
   na seguinte. `accounts_port` (7778) continua valendo.
5. **Endereço livre**: `host[:porta][/porta ou /host:porta]` (`arcantia_protocol::ServerAddress`), para túneis que
   dão um endereço por protocolo. O dono informa em `public_address`.
6. **IPv6**: com `bind = "0.0.0.0"`, escuta também em IPv6.
7. **IP público por STUN** (`public.rs`), desligável em `discover_public_ip`. Um `ping` de um salto até ele diz
   se há outro roteador no caminho.
8. **Dizer a verdade**: "aberto" só com prova, que é o endereço responder com o nosso certificado (jogo e
   contas) ou alguém de fora ter entrado. Sem prova, mostra o que falta com os números da rede do dono.

## Alternativas

- **Retransmissor próprio** (todos se conectam a um servidor nosso): resolveria CGNAT, mas exige infraestrutura
  paga e faz o tráfego dos jogadores passar por terceiros.
- **Perfuração de NAT (iroh e afins)**: depende de retransmissores públicos de terceiros e pesa na DLL do mod.
  Pode voltar a ser avaliada.

## Consequências

- O ADR 0011 evitava qualquer serviço externo. Agora há um pedido STUN vazio à Cloudflare e ao Google, que
  ficam sabendo só o IP de origem. Sem ele não há como saber o IP público quando o roteador não responde.
- Com CGNAT e sem IPv6, VPN ou túnel, ninguém de fora entra: o painel diz isso e as saídas.
- Muitos roteadores não deixam testar o endereço público de dentro da rede. Nesse caso o aviso só some quando
  alguém de fora entra.
- Com túnel nesta máquina, todos os jogadores chegam por `127.0.0.1`: o limite de tentativas por IP é dez vezes
  maior para ele (o bloqueio por conta não muda). Em IPv6 o limite vale por rede /64.
- O protocolo não mudou (v4), mas um launcher antigo não entende endereços com `/`.
