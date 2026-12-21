# Jogar com outro console pelo PC

> **O jeito normal é o cabo USB-C direto entre os consoles** ([Jogar com outro console](pt-Jogar-com-outro-console)). O caminho pelo PC serve quando você não tem esse cabo, ou quer testar uma partida com os dois consoles já ligados ao PC. Ele está **em teste**, como o jogo com outro console.

## O que é

Cada console fica ligado ao PC pelo seu próprio cabo USB, na porta OTG. O PC **repassa** a ligação entre os dois: um console hospeda (o centro) e o outro entra pelo PC.

```
 R36S --cabo USB-- PC --cabo USB-- GA36
 centro            repassa         o outro
```

## O que é preciso

- Um PC com Linux e o projeto do Lume baixado, com o [`uv`](https://docs.astral.sh/uv/) instalado (ver [Desenvolvimento](pt-Desenvolvimento); não precisa gerar a imagem).
- Dois cabos USB, um por console, nas portas **OTG** (sem adaptador).
- Em cada console, **Configurações → USB → Acesso do PC pelo cabo** ligado.
- O mesmo jogo nos dois (ou, no Game Boy, jogos que se ligam), com o mesmo nome de arquivo ou um trecho dele em comum.

## Os passos

1. Ligue os dois consoles e conecte cada um ao PC.
2. Na pasta do projeto, rode, trocando `<sistema>` pelo console emulado (`gba`, `snes`, `megadrive`, `psx`...) e `<trecho>` por uma parte do nome do arquivo do jogo:

   ```sh
   uv run python tests/device/link_match.py --system <sistema> --game <trecho> --keep-open
   ```

   O comando abre o jogo nos dois consoles, liga o repasse no PC, confere que a ligação subiu e deixa a partida aberta para vocês jogarem. Ele guarda o save e as configurações antes e os devolve no fim.
3. Joguem. Para terminar, feche o jogo nos consoles e aperte Ctrl+C no PC.

Para escolher quem hospeda, acrescente `--center r36s` ou `--center ga36`.

### Só o repasse

Quem já sabe abrir a partida à mão pode rodar só o repasse:

```sh
uv run lume link-proxy --center r36s
```

Ele mostra cada conexão, com a duração e os bytes. Abra a partida no centro como servidor; no outro console, conecte ao endereço do PC na rede do cabo dele (o comando mostra).

## Limites

- **Mais atraso que o cabo direto**: a ida e volta pelo PC fica em torno de **3,5 ms**, contra **1,7 ms** no cabo USB-C direto. Na maioria dos jogos não se nota, mas o cabo direto é melhor.
- O PC precisa ficar ligado durante a partida, com os dois cabos.
- Com o acesso do PC pelo cabo desligado num console, escolha o centro pelo endereço em vez do modelo.
