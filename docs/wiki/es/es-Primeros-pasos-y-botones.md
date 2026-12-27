# Primeros pasos y botones

## Encender

1. Pon la tarjeta de Lume en la ranura 1 (la misma tarjeta sirve en la GA36 y en la R36S).
2. Pulsa el botón de encendido. Aparece el logo de Lume con una barra de progreso (ver [Arranque y elección de la pantalla](es-Arranque-y-eleccion-de-la-pantalla-DTB)).
3. En unos segundos se abre la lista de consolas, el **Dock**.

![El Dock](images/es/dock.png)

Para añadir juegos: en un PC, copia cada juego a la carpeta de su consola en la tarjeta, `ROMS/roms/<sistema>/` (por ejemplo `ROMS/roms/snes/`). La partición `ROMS` se abre en cualquier PC. Las listas se actualizan solas al arrancar o con **Ajustes → Games → Actualizar listas**.

## Los botones en el launcher

| Botón | En el Dock | En la cuadrícula de juegos | En los menús |
|---|---|---|---|
| Cruceta | gira el Dock | mueve el foco | sube y baja; ◀ ▶ cambian el valor |
| A | entra en el elemento | abre el menú del juego | elige |
| B | — | borra la búsqueda; sin búsqueda, vuelve al Dock | vuelve o cierra |
| X | — | busca por nombre | — |
| Y | — | opciones de la consola | — |
| L1 / R1 | — | salta una parte de la lista | — |
| Volumen + / − | volumen, en cualquier pantalla y en cualquier juego | | |

Las listas dan la vuelta: abajo en el último elemento va al primero.

## El botón Fn

Fn es el botón del sistema, como el botón central de un mando moderno. Tiene tres gestos:

- **Tocar**: abre y cierra el menú (el menú del sistema en el launcher, el [menú del juego](es-Menu-Fn-durante-el-juego) durante un juego).
- **Mantener** (medio segundo): muestra los atajos de esa pantalla; al soltar se ocultan.
- **Mantener + otro botón**: ejecuta el atajo.

![Manteniendo Fn en el launcher](images/es/fn-hint-launcher.png)

### Atajos con Fn

| Atajo | Dónde | Qué hace |
|---|---|---|
| Fn + Volumen + / − | en cualquier pantalla y juego | brillo de la pantalla, en pasos de 5% |
| Fn + Start | en el juego | sale del juego al instante y vuelve al launcher (también con el menú abierto) |
| Fn + R1 | en el juego | guarda el estado en el slot actual |
| Fn + L1 | en el juego | carga el estado del slot actual |
| Fn + ◀ / ▶ | en el juego | slot anterior / siguiente |
| Fn + Y | en el juego | toma una foto de la pantalla del juego (ver [Fotos](es-Fotos)) |
| Fn + X | en el juego | muestra u oculta la barra de estado |
| Fn + B | en el juego | abre y cierra el menú de RetroArch |

Las demás combinaciones Fn + botón quedan libres y no hacen nada. En un Port o un juego LÖVE solo vale Fn + Start.

El brillo y el volumen aparecen como una línea fina en el borde de la pantalla (el brillo a la izquierda, el volumen a la derecha) y desaparecen poco después de la última pulsación.

![La línea del brillo](images/es/brightness-edge.png)

En la GA36, el panel puede romper la imagen con el brillo muy alto: la parte de arriba de la línea se vuelve ámbar como aviso. Ese brillo sigue permitido.

## Menú del sistema (tocar Fn, fuera del juego)

Se abre encima de cualquier pantalla del launcher. Otro toque en Fn, o B, lo cierra, y la pantalla de abajo sigue como estaba.

![Menú del sistema](images/es/system-menu.png)

- **Apagar**: pide confirmación.
- **Reiniciar**: pide confirmación.
- **Ajustes**: abre los [Ajustes](es-Ajustes).

Toda confirmación de Lume sigue la misma regla: la acción está arriba y **Cancelar está abajo, con el foco**. Solo ▲ ▼ cambian la elección, y B vuelve sin hacer nada.

![Confirmación de apagar](images/es/system-menu-power.png)

## Botón de encendido: suspender y apagar

- **Tocar** (soltar antes de 1 s): suspende la consola, con el launcher o con un juego abierto. El juego se pausa y la pantalla, la luz y el sonido se apagan. Otro toque la despierta en el mismo punto, y el juego sigue solo. Los demás botones no la despiertan.
- **Mantener 2 s**: apaga, guardando lo pendiente.
- **Sola, sin uso**: con el launcher parado, la pantalla se oscurece a los 2 min y la consola se suspende unos minutos después (ajústalo en **Ajustes → Energía**). Nunca con un juego abierto.

Antes de suspender, lo pendiente se escribe en la tarjeta: quedarse sin batería con la consola suspendida no pierde la partida.

## Cargar

Usa el puerto de carga de la consola. En la R36S, carga por el puerto DC (el puerto OTG es para el PC y para otra consola). Con la **protección de la batería** activada (de fábrica), la carga se detiene en un nivel elegido para cuidar la batería; ver **Ajustes → Energía**.

Con un juego abierto, sea cual sea, cuando la batería llega al nivel de aviso (10%) aparece **Batería baja** en la esquina unos segundos, sin parar el juego (en pruebas).

## Mando externo

Un mando USB o Bluetooth con botón central (el botón Xbox, Home, PS) usa ese botón como su propio Fn: tocar abre el menú, mantener muestra la ayuda, central + Start sale del juego, y los demás atajos valen igual. Cada mando conectado es el siguiente jugador.
