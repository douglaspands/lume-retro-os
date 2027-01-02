# Efectos que usaban los juegos

> **En pruebas.** Los efectos están en el sistema y todavía se están probando en las consolas (solo el de Game Boy Advance ya se usaba). Lo que resulte pesado o raro puede cambiar de valor de fábrica.

Muchos juegos contaban con la pantalla de su época para formar la imagen: la pantalla lenta de las portátiles, el fósforo del televisor de tubo, un punto sí y otro no que el cable del televisor unía, un sprite dibujado un fotograma sí y otro no para parecer transparente. En una pantalla moderna eso se ve como algo que parpadea o a rayas. Lume devuelve el efecto que el juego esperaba, **activado de fábrica**, y deja el resto de la imagen nítido. Las líneas de barrido, la rejilla de LCD y la pantalla curva no entran.

## Suavizado es otra cosa

La línea **Suavizado** del [menú del juego](es-Menu-del-juego) (Desactivado o Suave) solo cambia el aspecto de la imagen ampliada: es cuestión de gusto. Los efectos de esta página son parte del juego y siguen activados con cualquier valor de Suavizado.

## Qué tiene cada consola

| Consola | Qué devuelve el efecto | Opción del emulador | Para desactivarlo |
|---|---|---|---|
| NES | los sprites que se turnan o parpadean para parecer transparentes quedan firmes, sin estela | Steady Sprites | disabled |
| Mega Drive, Sega CD | sombras, agua y cristales dibujados con puntos alternos | Unir el tramado (transparencia de TV) | disabled |
| Sega 32X | lo mismo | Unir el tramado (transparencia de TV) | disabled |
| Game Gear | la pantalla lenta de la portátil | LCD Ghosting Filter | disabled |
| Game Boy, Game Boy Color | la pantalla lenta de la portátil | Interframe Blending | disabled |
| Game Boy Advance | la pantalla lenta de la portátil | Interframe Blending | disabled |
| Neo Geo Pocket, Neo Geo Pocket Color | la pantalla lenta de la portátil | Persistencia de la pantalla LCD | disabled |
| WonderSwan, WonderSwan Color | la pantalla lenta de la portátil | Persistencia de la pantalla LCD | disabled |
| MSX, MSX2, ColecoVision | el fósforo del televisor de tubo | Persistencia del televisor | disabled |
| Atari 2600 | objetos que el juego turna porque la consola no podía dibujarlos todos a la vez | Phosphor mode | off |
| Neo Geo, CPS-2 | sombras y carteles transparentes, dibujados un fotograma sí y otro no | Join what is drawn on every other frame… | disabled |

Los nombres de las opciones son los que trae el emulador; algunos solo existen en inglés.

Lo que un efecto no resuelve: en la NES, un objeto que cambia de dibujo mientras parpadea sigue parpadeando. Lo que parpadea despacio a propósito (un personaje golpeado, por ejemplo) en general sigue parpadeando.

## Desactivar un efecto

1. Con el juego abierto, pulsa **Fn + B** (menú de RetroArch).
2. En el Menú rápido, abre **Opciones del núcleo** (Core Options).
3. Cambia la opción de la tabla.

La elección es del emulador: vale para todos los juegos que abre.

## Game Boy y Game Boy Color: menos parpadeo

De fábrica, la opción **Interframe Blending** está en **LCD Ghosting (Accurate)**, que imita la pantalla de la portátil. Lo que el juego dibuja un fotograma sí y otro no, para parecer transparente, todavía parpadea un poco: cerca de un tercio de la fuerza. Para que ahí no parpadee nada, cambia la opción a **Simple**.

## Transparencia firme

En Game Gear, Neo Geo Pocket y WonderSwan, la opción viene en **steady** (Transparencia firme): une lo que el juego muestra un fotograma sí y otro no, y también lo que se ve dos fotogramas y desaparece otros dos. Dos cosas a saber: el personaje que parpadea después de un golpe también queda medio transparente, y una figura que cambia de pose cada dos fotogramas puede mostrar la pose anterior encima de la nueva.

La misma elección está en el launcher, en las opciones de la consola y del juego, en la línea **Pantalla**: **Mezcla firme**, **Menos rastro** (la mitad del fotograma anterior, el valor de fábrica hasta ahora) o **Más rastro** (el retardo de la Game Boy Color, donde lo dibujado un fotograma sí y otro no todavía parpadea un poco).

En MSX y ColecoVision, **steady** está para elegir y no viene activado.
