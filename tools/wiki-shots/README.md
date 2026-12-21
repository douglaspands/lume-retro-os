# wiki-shots: as imagens do manual da wiki

O manual do usuário fica em `docs/wiki/` (tarefa 22.1 da change `launcher-adjustments`), em português, inglês e espanhol, no formato da wiki do GitHub. As imagens saem do protótipo das telas (`docs/lume-launcher/prototipo`), a 640x480, por este script.

```
docs/wiki/
  Home.md, _Sidebar.md          raiz da wiki: escolha do idioma
  Changelog.md                  só em inglês (decisão do usuário, 2026-12-21)
  pages.json                    as páginas de cada idioma, na ordem da Home e do _Sidebar
  pt/ en/ es/                   as páginas de cada idioma (pt-Home.md, ..., _Sidebar.md, _Footer.md)
  images/pt/ images/en/ images/es/   uma PNG por tela e idioma
```

## Refazer as imagens

Quando uma tela do protótipo muda:

```sh
asdf exec node tools/wiki-shots/render.mjs                          # todas, nos três idiomas
asdf exec node tools/wiki-shots/render.mjs --lang en --only dock,games   # só algumas
```

- Usa o Chrome sem tela pelo protocolo DevTools (`/opt/google/chrome/chrome`, ou `LUME_CHROME=<caminho>`), sem puppeteer nem playwright.
- Cada tela é uma URL do protótipo (`index.html`, `jogo.html`, `carregamento.html` com `?tela=...`, tema Lume, 640x480, hora fixa) e, se precisa, teclas apertadas depois de abrir. A lista está em `SHOTS`, no começo do script: uma tela nova é uma linha nova (e a página que a cita).
- **Nada de dado real:** o script recusa rodar com um `catalog.js` ou `fs.js` no protótipo (gerados de uma coleção pessoal), troca os nomes dos jogos de demonstração por "Jogo de exemplo N" (en "Sample game N", es "Juego de ejemplo N"), troca qualquer endereço `10.55.x.y` do cabo por `10.55.0.1` e o título fixo da página do jogo pelo do idioma.
- Com o ImageMagick (`magick`), cada PNG vira paleta de 256 cores sem pontilhado (as telas são cores lisas), uns 13 KiB por imagem; sem ele, fica a PNG do Chrome.
- O perfil do Chrome e os rascunhos ficam em `cache/tmp/wiki-shots/` e o perfil é apagado no fim.
- Depois de refazer, confira algumas imagens a olho e rode o teste:

```sh
uv run pytest tests/unit/test_wiki_manual.py
```

O teste confere que cada página existe nos três idiomas, que as páginas só citam imagens que existem (do próprio idioma), que os três idiomas mostram as mesmas imagens, que os links levam a páginas que existem, que o Desenvolvimento é o último link da Home e do `_Sidebar` (com o Changelog logo antes) e que as imagens em disco são exatamente as telas do script.

## Escrever ou mudar uma página

- Uma página nova entra no `pages.json` com o nome nos três idiomas, prefixado pelo idioma (`pt-`, `en-`, `es-`): a wiki é plana e os nomes não podem repetir.
- Links entre páginas são pelo nome, sem `.md`: `[Configurações](pt-Configuracoes)`.
- Imagens pelo caminho a partir da raiz da wiki: `![Dock](images/pt/dock.png)`.
- As três línguas têm as mesmas páginas e as mesmas imagens, na mesma ordem.
- Sem nome de jogo de verdade, caminho do cartão de alguém ou dado pessoal.

## Publicar (tarefa 22.2)

A publicação é um `git push` para o repositório da wiki (`<repo>.wiki.git`) e só acontece com o OK do usuário. A wiki precisa existir: crie a primeira página pelo navegador uma vez, para o GitHub criar o repositório.

1. Clonar a wiki ao lado do repositório: `git clone git@github.com:<dono>/<repo>.wiki.git`.
2. Copiar para a raiz do clone:
   - `docs/wiki/Home.md`, `docs/wiki/_Sidebar.md` e `docs/wiki/Changelog.md`;
   - a pasta `docs/wiki/images/` inteira (fica `images/pt/...`, como as páginas citam);
   - cada `docs/wiki/<idioma>/` como a pasta `<idioma>/` do clone, com as páginas, o `_Sidebar.md` e o `_Footer.md` dela.
3. Conferir com `git status` que só entraram páginas e imagens, fazer o commit e, com o OK do usuário, o `git push`.
4. Abrir a wiki no navegador e conferir, nos três idiomas, as páginas, as imagens e o `_Sidebar` de cada idioma.

Os nomes já levam o idioma, então as URLs continuam únicas mesmo com as páginas em pastas (a wiki do GitHub mostra as páginas pelo nome, sem a pasta). Cada pasta de idioma leva o seu `_Sidebar` e o seu `_Footer`, que valem para as páginas dela; as páginas da raiz (Home e Changelog) usam o `_Sidebar` da raiz. **A conferir na 22.2:** se a wiki não usar o `_Sidebar` da pasta, a saída é juntar os três `_Sidebar` de idioma no da raiz (um bloco por idioma) e apagar os das pastas.
