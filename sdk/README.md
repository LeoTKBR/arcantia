# SDK do Hogwarts Legacy (dump)

Dump da reflexão do Unreal Engine 4.27 do Hogwarts Legacy (pacote principal: `Phoenix`), gerado por um
dumper no estilo *UnrealDumper*. Serve de **referência** para o gerador `tools/sdk-gen`.

| Caminho | Conteúdo | No git? |
|---|---|---|
| `headers-1613387/` | **dump em uso** (conteúdo 1613387): 2.757 headers gerados por nós com o jogo no mundo | sim |
| `headers/` | dump antigo, para consulta: 7.380 headers: 21.800 classes/structs e 2.615 enums, com offsets, tamanhos e assinaturas de funções | sim (18 MB) |
| `dumps/NamesDump.txt` | Dump do FNamePool (GNames) | não |
| `dumps/ObjectsDump_0*.txt` | Dump do GObjects com endereços de uma sessão específica | não |
| `bindings.toml` | Lista de tipos que o gerador expõe em `crates/arcantia-sdk` | sim |

Os dumps (~230 MB) ficam fora do git porque são grandes e presos a uma execução do jogo. Guarde-os
localmente em `sdk/dumps/` se precisar consultá-los.

## Avisos

- Os endereços de função (`@ game+0x...`) **provavelmente estão errados** (aviso do autor do dump). O projeto
  localiza funções por nome em runtime.
- Offsets e tamanhos valem para a versão do jogo em que o dump foi gerado. Após um patch do jogo, gere um dump
  novo em outra pasta (passo a passo em [docs/sdk.md](../docs/sdk.md)).

Como usar e estender: [docs/sdk.md](../docs/sdk.md).
