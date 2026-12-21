# Jugar con otra consola por el PC

> **La manera normal es el cable USB-C directo entre las consolas** ([Jugar con otra consola](es-Jugar-con-otra-consola)). El camino por el PC sirve cuando no tienes ese cable, o quieres probar una partida con las dos consolas ya conectadas al PC. Está **en pruebas**, como el juego con otra consola.

## Qué es

Cada consola está conectada al PC con su propio cable USB, en el puerto OTG. El PC **reenvía** la conexión entre las dos: una consola hospeda (el centro) y la otra entra por el PC.

```
 R36S --cable USB-- PC --cable USB-- GA36
 centro             reenvía          la otra
```

## Lo que hace falta

- Un PC con Linux y el proyecto de Lume descargado, con [`uv`](https://docs.astral.sh/uv/) instalado (ver [Desarrollo](es-Desarrollo); no hace falta generar la imagen).
- Dos cables USB, uno por consola, en los puertos **OTG** (sin adaptador).
- En cada consola, **Ajustes → USB → Acceso por cable** activado.
- El mismo juego en las dos (o, en la Game Boy, juegos que se conectan), con el mismo nombre de archivo o una parte en común.

## Los pasos

1. Enciende las dos consolas y conecta cada una al PC.
2. En la carpeta del proyecto, ejecuta, cambiando `<sistema>` por la consola emulada (`gba`, `snes`, `megadrive`, `psx`...) y `<texto>` por una parte del nombre del archivo del juego:

   ```sh
   uv run python tests/device/link_match.py --system <sistema> --game <texto> --keep-open
   ```

   El comando abre el juego en las dos consolas, activa el reenvío en el PC, comprueba que la conexión está arriba y deja la partida abierta para que juguéis. Guarda la partida y los ajustes antes y los devuelve al final.
3. Jugad. Para terminar, cierra el juego en las consolas y pulsa Ctrl+C en el PC.

Para elegir quién hospeda, añade `--center r36s` o `--center ga36`.

### Solo el reenvío

Si ya sabes abrir la partida a mano, ejecuta solo el reenvío:

```sh
uv run lume link-proxy --center r36s
```

Muestra cada conexión, con la duración y los bytes. Abre la partida en el centro como servidor; en la otra consola, conéctate a la dirección del PC en la red de su cable (el comando la muestra).

## Límites

- **Más retardo que el cable directo**: la ida y vuelta por el PC ronda los **3,5 ms**, frente a **1,7 ms** en el cable USB-C directo. En la mayoría de los juegos no se nota, pero el cable directo es mejor.
- El PC tiene que quedar encendido durante la partida, con los dos cables.
- Con el acceso por cable desactivado en una consola, elige el centro por su dirección en lugar del modelo.
