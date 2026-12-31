# Lista de consolas y juegos

## El Dock

El Dock es la primera pantalla: una fila de iconos que gira con ◀ ▶. Debajo del icono con el foco aparecen el nombre y cuántos juegos tiene. **A** entra.

![El Dock](images/es/dock.png)

El orden es:

- **Favoritos** (la estrella), siempre primero;
- las **consolas que tienen juegos** en la tarjeta, en orden alfabético (una consola sin juegos no aparece). Cada consola tiene su color y su sigla; el tema "Lume Marcas" muestra el color de la marca y los logos que pongas en la tarjeta;
- **Capturas**, con las fotos tomadas en los juegos, solo cuando hay al menos una (ver [Fotos](es-Fotos));
- **Almacenamiento** (la tarjeta), para copiar, mover y borrar juegos y partidas (ver [Almacenamiento](es-Almacenamiento));
- **Ajustes** (el engranaje), al final.

![Favoritos en el Dock](images/es/dock-favorites.png)

Arriba están el Wi-Fi y el Bluetooth (cuando están activados), el reloj y la batería. Abajo, las ayudas de los botones, con **Fn Menú** (un toque en Fn abre el menú del sistema).

## La cuadrícula de juegos

![La cuadrícula de juegos](images/es/games.png)

- La cruceta mueve el foco; **L1 / R1** saltan una parte de la lista (más lejos si repites rápido).
- Abajo aparecen el nombre del juego con el foco y la posición en la lista.
- **A** abre el [menú del juego](es-Menu-del-juego).
- **B** vuelve al Dock.
- Un juego con opción propia (emulador, aspecto o suavizado solo suyo) lleva un punto en la esquina de la carátula.

**Con dos tarjetas** (en pruebas), los juegos de las dos aparecen en la misma lista. Un juego que está en las dos aparece dos veces, una al lado de la otra, con **SD1** o **SD2** en la carátula y después del nombre: cada uno tiene su partida, sus estados guardados y su favorito. Un juego que está en una sola tarjeta no lleva marca. Si sacas la tarjeta 2, sus juegos salen de la lista y el foco va al mismo juego en SD1 o a un vecino.

Las carátulas y los nombres vienen de las listas de EmulationStation (`gamelist.xml` y la carpeta de imágenes de cada consola), si las tienes en la tarjeta; sin ellas, Lume dibuja una carátula con el nombre del archivo.

## Búsqueda (X)

**X** en la cuadrícula abre el teclado en pantalla. Escribe parte del nombre: la búsqueda ignora mayúsculas y acentos y exige todas las palabras. **OK** o **B** cierra el teclado y deja la lista filtrada; **B** otra vez borra la búsqueda.

![Búsqueda](images/es/games-search.png)

## Opciones de la consola (Y)

**Y** en la cuadrícula abre las opciones de toda la consola: el valor por defecto de todos sus juegos.

![Opciones de la consola](images/es/console-options.png)

- **Emulador**, **Aspecto**, **Suavizado** y **Rendimiento**: ◀ ▶ cambian el valor. Valen para todo juego de la consola que no tenga elección propia.
- **Borrar opciones de juegos**: borra las elecciones hechas juego a juego en esta consola (el número dice cuántos juegos tienen alguna).

El orden de quién vale es siempre: **el juego**, luego **la consola**, luego **el valor de Lume**.

Para cada consola, Lume elige un emulador que funciona bien en los dos equipos. Solo los arcades y la Nintendo 64 tienen alternativas, porque algunos juegos solo funcionan en uno de ellos.

## Consolas nuevas

> **En pruebas.** Estas consolas están en el sistema y todavía se están probando en los aparatos.

| Consola | Carpeta en `ROMS/roms/` | Archivos | BIOS |
|---|---|---|---|
| MSX | `msx` | `.rom` `.mx1` `.dsk` `.cas` `.m3u` `.zip` `.7z` | los cartuchos no la necesitan; disquete y cinta necesitan la original |
| MSX2 (y MSX2+) | `msx2` | `.rom` `.mx2` `.dsk` `.cas` `.m3u` `.zip` `.7z` | como en MSX |
| ColecoVision | `colecovision` | `.col` `.zip` `.7z` | **`coleco.rom`**, obligatoria |
| WonderSwan y WonderSwan Color | `wonderswan` | `.ws` `.wsc` `.zip` `.7z` | no hace falta |
| Neo Geo Pocket | `ngp` | `.ngp` `.zip` `.7z` | no hace falta |
| Neo Geo Pocket Color | `ngpc` | `.ngc` `.ngpc` `.npc` `.zip` `.7z` | no hace falta |
| Tamagotchi | `tamagotchi` | ver [Tamagotchi](es-Tamagotchi) | no hace falta |

Un juego comprimido funciona: un juego por paquete (un texto al lado no molesta). Un juego en varios disquetes necesita un `.m3u` que liste los discos.

### BIOS de MSX y de ColecoVision

Lume no trae las BIOS originales; los archivos los pones tú. Van sueltos en la carpeta `ROMS/bios/`, sin subcarpetas.

- **Un cartucho de MSX** se abre sin copiar nada, con la C-BIOS libre que viene en el sistema. Si la BIOS original está en `bios/`, se usa primero.
- **Disquete y cinta** necesitan la BIOS original. Basta uno de estos conjuntos completo:
  - MSX2+: `MSX2P.rom` y `MSX2PEXT.rom` (disquete: también `PANASONICDISK.rom`);
  - MSX2: `MSX2.rom` y `MSX2EXT.rom` (disquete: también `PHILIPSDISK.rom`);
  - MSX: `MSX.rom` (disquete: también `PHILIPSDISK.rom`); no sirve para la lista de MSX2.
- `MSX2PMUS.rom` es opcional (sonido FM).
- **ColecoVision** necesita `coleco.rom` en todos los juegos: no hay una libre.

**Con dos tarjetas**, la BIOS puede estar en la carpeta `bios/` de cualquiera de las dos y sirve para los juegos de ambas. Lume usa la de la tarjeta 1 y, si le falta lo que pide el juego, la de la tarjeta 2. Los archivos de un mismo conjunto tienen que estar todos en la misma tarjeta.

Si falta un archivo, aparece un aviso en lugar del juego, con los nombres que faltan; **OK** (A o B) vuelve a la lista. Con un disquete o una cinta dentro de un `.7z` el aviso no aparece.

![Faltan archivos del MSX](images/es/bios-missing.png)

En MSX, MSX2 y ColecoVision se puede elegir la tecla de cada botón, juego por juego: ver [Controles](es-Menu-Fn-durante-el-juego).

### WonderSwan: juegos horizontales y verticales

WonderSwan tiene juegos que se juegan con la consola en vertical. Lume **gira la imagen solo**; **Select** (al soltar) también la gira.

| Botón | Juego horizontal | Juego vertical |
|---|---|---|
| Cruceta | cruceta X | dirección en la imagen (Y) |
| Stick derecho | segunda cruceta (Y) | cruceta X |
| A, B | A, B | X3, X4 |
| Y, X | sin función | X1, X2 |
| L1, R1 | Y4, Y2 | A, B |
| L2, R2 | Y3, Y1 | sin función |
| Start | Start | Start |

### Neo Geo Pocket: los botones

La cruceta y el stick izquierdo mueven. **B** (el de abajo) es el A de la portátil, **A** (el de la derecha) es su B, y **Start** es Option. Los demás no hacen nada.

## PortMaster: juegos de PC en la consola

La lista **PortMaster** es para los ports, los juegos de PC adaptados a portátiles. El nombre dice el formato que deben seguir: el de [PortMaster](https://portmaster.games). Un juego de PC copiado tal cual no se abre.

Cada port tiene dos partes, una al lado de la otra en la carpeta `ROMS/roms/ports/`:

| Qué | Ejemplo | Para qué sirve |
|---|---|---|
| un archivo `.sh` | `Mi Juego.sh` | es lo que aparece en la lista y abre el juego |
| una carpeta | `mijuego/` | el programa, los datos y el `port.json`, que dice lo que el port necesita |

- El `.sh` va directamente en `ports/`: dentro de una subcarpeta no aparece.
- El port necesita una versión para el procesador de la consola: `aarch64` en la R36S, `armhf` en la GA36.
- Algunos ports piden los archivos del juego original, que copias a la carpeta del port; su página en el sitio de PortMaster dice cuáles.

Si el port no sirve para la consola o le falta una pieza, un aviso en la pantalla dice el motivo.

## Favoritos

En el [menú del juego](es-Menu-del-juego), **Añadir a favoritos** pone el juego en Favoritos del Dock; **Quitar de favoritos** lo quita.
