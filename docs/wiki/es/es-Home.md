# Lume Retro OS: manual de instrucciones

> **Por qué existe Lume**
>
> - **Un sistema para todas las R36S.** La R36S tiene muchas variantes de hardware (otras pantallas, otras placas, clones como la GA36). Lume quiere ser un único sistema para todas ellas, con **una tarjeta que arranca en las dos consolas** (GA36 y R36S) sin volver a grabarla.
> - **Hecho para jugar, para que todo niño pueda jugar.** Un sistema ligero y optimizado de verdad para juegos, que saca lo máximo de una consola barata y gasta poca batería.
>
> Lume Retro OS fue creado por inteligencia artificial (Claude, de Anthropic) bajo la supervisión del desarrollador Douglas Panhota. Cada parte fue pedida, revisada y probada en las consolas por él.

Lume Retro OS es el sistema de las consolas portátiles R36S y GA36. Arranca directo en la lista de consolas, abre cada juego en el emulador correcto y vuelve al mismo lugar cuando el juego termina.

![La lista de consolas](images/es/dock.png)

Las imágenes de este manual salen del prototipo de las pantallas, a 640x480, con juegos de ejemplo. En la consola, los detalles (números, nombres, colores del tema) pueden ser un poco distintos.

## Qué es Lume

Lume Retro OS es un sistema operativo libre para consolas portátiles retro baratas de la familia R36S. Reemplaza el sistema de fábrica de la tarjeta: arranca rápido, muestra tus juegos por consola, elige solo el mejor emulador para cada sistema y deja el aparato listo para jugar, sin menús técnicos. Por debajo es un Linux ligero (Alpine estable) con RetroArch y emuladores ajustados al procesador de cada consola.

**Lo que trae:**

- una lista de consolas y juegos con carátulas, búsqueda, favoritos y recientes;
- un emulador por sistema, elegido y ajustado para tu consola (el arcade tiene alternativas, porque algunas placas solo funcionan en uno de ellos);
- estados guardados, copias de la partida, fotos (Fn+Y) y el menú Fn durante el juego;
- energía pensada para la batería, con modo rendimiento para los juegos pesados (PSP y N64 ya vienen con él);
- jugar con otra consola por un cable USB-C: el cable link de GB, GBC y GBA, y partidas de dos jugadores en los demás sistemas;
- actualización por el cable del PC sin sacar la tarjeta, y mantenimiento de la tarjeta en la propia consola.

**Consolas compatibles:**

| Consola | Procesador | Estado |
|---|---|---|
| R36S "V5" | Rockchip RK3326 | compatible, probada en el aparato |
| GA36 (placa GA36-MB V1.2, clon de la R36S) | Allwinner A33 | compatible, probada en el aparato (las dos variantes de pantalla) |
| Otras variantes de la R36S (otros paneles y placas con RK3326) | Rockchip RK3326 | en prueba: el sistema trae los ajustes de pantalla de fábrica de esas variantes y elige solo el que funciona (ver "Arranque y elección de la pantalla", abajo) |

La **misma tarjeta** arranca en cualquiera de ellas: puedes pasar la tarjeta de una consola a la otra.

## Para quien juega

1. [Primeros pasos y botones](es-Primeros-pasos-y-botones): encender, apagar, suspender, los botones y los atajos de Fn.
2. [Arranque y elección de la pantalla (DTB)](es-Arranque-y-eleccion-de-la-pantalla-DTB): lo que aparece al encender y cómo elegir la pantalla de tu modelo.
3. [Lista de consolas y juegos](es-Lista-de-consolas-y-juegos): el Dock, la cuadrícula de juegos, la búsqueda y los favoritos.
4. [Tamagotchi](es-Tamagotchi): cuidar la mascota, la hora de la consola y el Paradise.
5. [Menú del juego](es-Menu-del-juego): iniciar, estados guardados, emulador, aspecto, suavizado y rendimiento de cada juego.
6. [Menú Fn durante el juego](es-Menu-Fn-durante-el-juego): salir, reiniciar, guardar y cargar estado, controles, barra de estado.
7. [Efectos que usaban los juegos](es-Efectos-que-usaban-los-juegos): transparencias y pantallas lentas, y cómo desactivarlas.
8. [Estados guardados y copias de la partida](es-Estados-guardados-y-copias-de-la-partida): los slots y las copias guardadas antes de cada partida.
9. [Fotos](es-Fotos): las fotos tomadas con Fn+Y.
10. [Almacenamiento](es-Almacenamiento): copiar, mover y borrar juegos, partidas y estados guardados.
11. [Ajustes](es-Ajustes): cada opción, de Wi-Fi a Games.
12. [Jugar con otra consola](es-Jugar-con-otra-consola): dos consolas en un cable USB-C.
13. [Jugar con otra consola por el PC](es-Jugar-con-otra-consola-por-el-PC): las dos consolas en los cables de un PC.
14. [Actualizar por el cable del PC](es-Actualizar-por-el-cable-del-PC): una versión nueva sin sacar la tarjeta.
15. [Changelog](Changelog) (en inglés): lo que ya se hizo, mes a mes.

## Para quien desarrolla

16. [Desarrollo](es-Desarrollo): cómo generar la imagen, qué contiene y todos los comandos `lume`.
17. [Controladores de video](es-Controladores-de-video): lo que necesita el controlador de una consola nueva, y cómo comprobarlo.

Otros idiomas: [Português](pt-Home) · [English](en-Home)
