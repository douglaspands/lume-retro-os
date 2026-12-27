# Estados guardados y copias de la partida

Hay dos tipos de guardado:

- **La partida del juego** es lo que el propio juego guarda (la pila del cartucho, la tarjeta de memoria). Lume la escribe en la tarjeta al cerrar el juego y también durante el juego, unos segundos después de que cambie, para que la batería que se acaba no se lleve el progreso (en pruebas). Pasa de una consola a la otra.
- **El estado guardado** (save state) es una foto del momento del juego, que el emulador guarda y carga en cualquier momento, en un **slot**. Un estado solo funciona en el emulador que lo guardó y puede no pasar entre la GA36 y la R36S.

## La lista de estados guardados

En el [menú del juego](es-Menu-del-juego), **Iniciar desde save state** abre la lista de los slots del juego, con la imagen de cada uno y la imagen grande del slot con el foco.

![Estados guardados](images/es/savestates.png)

- **Slot nuevo**: empieza el juego desde el principio, guardando en el siguiente slot libre (Fn + R1 guarda en él).
- **Auto**: el estado guardado solo al salir del juego.
- **Slot 1, Slot 2…**: los estados que guardaste, con fecha y hora.
- **A** abre el juego en el estado con el foco, **X** borra el slot, **B** vuelve.

![Empezar en un slot nuevo](images/es/savestates-new.png)

Borrar pide confirmación ("Borrar" arriba, **No** con el foco). El estado y su imagen salen de la tarjeta.

![Borrar un slot](images/es/savestates-delete.png)

## El slot actual en el juego

Con el juego abierto, el **slot actual** es el que usan Fn + R1 (guardar), Fn + L1 (cargar) y las líneas del [menú Fn](es-Menu-Fn-durante-el-juego). El juego abre en el slot desde el que se inició, o en el Slot 1. **Fn + ◀ ▶** (o ◀ ▶ en la línea "◀ Slot N ▶" del menú) cambian el slot: hasta un slot vacío después del último usado, y de vuelta al Slot 1.

## Copias de la partida (antes de jugar con otra consola)

Antes de cada partida con otra consola, Lume guarda una **copia de la partida guardada** del juego (las 5 últimas). Si la partida estropea tu progreso, puedes volver atrás.

1. En el menú del juego, abre **Iniciar desde save state**; la última línea es **Copias guardadas**, con la fecha de la más nueva.
2. **A** abre la lista, la más nueva arriba.

![Copias de la partida](images/es/link-copies.png)

3. **A** en una copia pregunta **¿Volver a esta copia?** (la acción arriba, **No** con el foco). Al confirmar, la partida actual se cambia por la de la copia, y la actual pasa a ser una copia nueva: el cambio se puede deshacer.

![Volver a una copia](images/es/link-restore.png)

## Dónde están en la tarjeta

- Partidas de los juegos: `ROMS/saves/`
- Estados guardados y sus imágenes: `ROMS/states/`
- Copias de la partida: `ROMS/saves/.link-copies/`

Para guardarlo todo en el PC, copia esas carpetas.
