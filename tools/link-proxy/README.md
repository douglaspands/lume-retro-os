# lume-link-proxy

Liga numa mesma partida os consoles plugados num PC, sem cabo entre eles. Um console hospeda (o centro) e todos os outros entram por ele.

```
 R36S (.1) --cabo-- (.2) PC (.2) --cabo-- (.1) GA36
 centro                  |  (.2) --cabo-- (.1) outro console
                         +--(.2) --cabo-- (.1) ...
```

```
uv run lume-link-proxy --center r36s
```

Depende só do Python 3.11 ou mais novo, sem `sudo`. As opções (portas, atraso, perda e corte de propósito) estão em `--help`. Por padrão repassa as portas TCP do netplay do RetroArch e do cabo do Game Boy; `--udp N` repassa uma porta UDP (o ENet de um jogo LÖVE), cada origem num fluxo próprio, e `--udp` sozinho deixa de fora as portas TCP padrão.

## Partes

| Módulo | O que faz | Não sabe de |
|---|---|---|
| `relay` | repassa TCP e UDP entre endereços, com falhas de propósito | consoles |
| `plan` | quem hospeda, quem entra e onde escutar | rede |
| `lume` | acha os consoles do Lume Retro OS nos cabos USB | partidas |
| `cli` | o comando | |

Outro sistema, ou outro tipo de ligação, é um módulo ao lado do `lume` que devolve objetos `Console`.

## Levar para outro repositório

A pasta é um projeto completo e não importa nada de fora dela. Com o histórico:

```
git subtree split --prefix=tools/link-proxy -b link-proxy
```

O branch `link-proxy` fica só com este projeto, na raiz.

## Limites

- **O número de consoles numa partida** vem do jogo e do emulador, não do repasse.
- **Velocidade:** são dois trechos de USB, então o atraso é maior que o de um cabo direto.
- **O modelo do console** é lido por SSH. Com o acesso pelo cabo desligado no console, escolha o centro pelo endereço.
