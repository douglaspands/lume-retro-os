# Lista de consolas y juegos

## El Dock

El Dock es la primera pantalla: una fila de iconos que gira con ◀ ▶. Debajo del icono con el foco aparecen el nombre y cuántos juegos tiene. **A** entra.

![El Dock](images/es/dock.png)

El orden es:

- **Favoritos** (la estrella), siempre primero;
- las **consolas que tienen juegos** en la tarjeta (una consola sin juegos no aparece). Cada consola tiene su color y su sigla; el tema "Lume Marcas" muestra el color de la marca y los logos que pongas en la tarjeta;
- **Capturas**, con las fotos tomadas en los juegos, solo cuando hay al menos una (ver [Fotos](es-Fotos));
- **Ajustes** (el engranaje), al final.

![Favoritos en el Dock](images/es/dock-favorites.png)

Arriba están el Wi-Fi y el Bluetooth (cuando están activados), el reloj y la batería. Abajo, las ayudas de los botones, con **Fn Menú** (un toque en Fn abre el menú del sistema).

## La cuadrícula de juegos

![La cuadrícula de juegos](images/es/games.png)

- La cruceta mueve el foco; **L1 / R1** saltan una parte de la lista (más lejos si repites rápido).
- Abajo aparecen el nombre del juego con el foco y la posición en la lista.
- **A** abre el [menú del juego](es-Menu-del-juego).
- **B** vuelve al Dock.
- Un juego con opción propia (emulador, aspecto o shader solo suyo) lleva un punto en la esquina de la carátula.

Las carátulas y los nombres vienen de las listas de EmulationStation (`gamelist.xml` y la carpeta de imágenes de cada consola), si las tienes en la tarjeta; sin ellas, Lume dibuja una carátula con el nombre del archivo.

## Búsqueda (X)

**X** en la cuadrícula abre el teclado en pantalla. Escribe parte del nombre: la búsqueda ignora mayúsculas y acentos y exige todas las palabras. **OK** o **B** cierra el teclado y deja la lista filtrada; **B** otra vez borra la búsqueda.

![Búsqueda](images/es/games-search.png)

## Opciones de la consola (Y)

**Y** en la cuadrícula abre las opciones de toda la consola: el valor por defecto de todos sus juegos.

![Opciones de la consola](images/es/console-options.png)

- **Emulador**, **Aspecto**, **Suavizado**, **Shader** y **Rendimiento**: ◀ ▶ cambian el valor. Valen para todo juego de la consola que no tenga elección propia.
- **Borrar opciones de juegos**: borra las elecciones hechas juego a juego en esta consola (el número dice cuántos juegos tienen alguna).

El orden de quién vale es siempre: **el juego**, luego **la consola**, luego **el valor de Lume**.

Para cada consola, Lume elige un emulador que funciona bien en los dos equipos. Solo los arcades y la Nintendo 64 tienen alternativas, porque algunos juegos solo funcionan en uno de ellos.

## Favoritos

En el [menú del juego](es-Menu-del-juego), **Añadir a favoritos** pone el juego en Favoritos del Dock; **Quitar de favoritos** lo quita.
