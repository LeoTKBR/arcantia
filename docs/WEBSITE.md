# Site oficial do Arcantia

O site estático usa a pasta `docs/` como fonte do GitHub Pages. Não há dependências, CMS, workflow de CI próprio ou etapa de build. Os arquivos Markdown técnicos anteriores continuam no repositório.

## Publicação

Em Settings → Pages, selecione **Deploy from a branch**, `main` e `/docs`. O endereço padrão é https://leotkbr.github.io/arcantia/. O arquivo `.nojekyll` permite publicar os arquivos estáticos diretamente.

## Manutenção

- As páginas em inglês ficam na raiz do site; as mesmas páginas em português ficam em `pt-br/`.
- Ao publicar um release, atualize as duas páginas de downloads (links, nomes, tamanhos, SHA-256, versão e data), os dados estruturados da home, os guias, o FAQ e o `llms.txt`, quando aplicável.
- Ao adicionar páginas, mantenha os links canônicos, hreflang e `sitemap.xml` coerentes.
- Altere a documentação técnica Markdown original, não duplique seu conteúdo detalhado. A página `reference/` aponta para os documentos mantidos no repositório.
- As artes em `site-assets/` são as imagens originais do projeto. Os PNGs e as versões `_2.png` (backup) são preservados. O site utiliza cópias WebP otimizadas (`background.webp`, `banner.webp`, `launcher.webp`, `server.webp`, `logo.webp` e `icon.webp`) e um `favicon.png` pequeno. Ao substituir uma arte original, gere novamente a versão WebP correspondente.
- O CSS e o JavaScript próprios estão em `site-assets/style.css` e `site-assets/site.js`. O menu móvel, busca no FAQ e documentação, cópia de checksums/comandos e botão voltar ao topo são aprimoramentos progressivos, sem dependências externas. Conteúdo, navegação e downloads funcionam sem JavaScript.
- `robots.txt` permite OAI-SearchBot e outros crawlers; para o site de projeto em `/arcantia/`, a política efetiva é o arquivo na raiz do host (https://leotkbr.github.io/robots.txt). Se houver um domínio próprio, atualize o endereço canônico, sitemap, links absolutos e sirva o robots.txt na raiz desse domínio. Não modifique a política de outros sites do proprietário sem autorização.

## Prévia local

Na raiz do repositório, execute `python -m http.server 8000 --directory docs` e abra `http://localhost:8000/`. Links canônicos e de compartilhamento apontam para o endereço público. 
