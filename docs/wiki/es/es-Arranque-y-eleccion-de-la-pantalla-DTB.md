# Arranque y elección de la pantalla (DTB)

## Qué pasa al encender

1. El cargador de arranque de fábrica de la consola carga Lume (la pantalla puede quedar negra uno o dos segundos).
2. Aparece el **logo de Lume con la barra de progreso**: iniciando el sistema, montando la tarjeta, iniciando los servicios, abriendo el launcher.
3. Se abre el Dock: en unos **8 segundos en la GA36 y 10 en la R36S**, contados desde el comienzo del sistema.

![Logo y barra de progreso](images/es/boot-splash.png)

- **R2 muestra el texto del arranque.** Debajo del logo está la ayuda "R2 consola": pulsar R2 en cualquier momento cambia el logo por el texto del sistema (el log), desde el principio. El siguiente arranque vuelve al logo.
- **Un fallo aparece solo.** Si un paso falla, el texto del arranque aparece sin R2, con la línea del error.

![El texto del arranque (R2)](images/es/boot-console.png)

- **Primer arranque y tareas largas.** A veces el arranque hace una tarea antes de abrir los juegos (verificar la tarjeta, optimizarla, actualizar las listas, recibir una actualización). Tiene su propia pantalla con el paso y la barra. No apagues la consola en ese momento.

![Tarea larga al arrancar](images/es/task-card-check.png)

## La elección de la pantalla (device tree, DTB)

El device tree (DTB) le dice al sistema cómo es el hardware de tu equipo: pantalla, botones, sonido y batería. Hay muchas variantes de la R36S y de sus clones, y cada una puede necesitar un DTB distinto.

**Normalmente no hace falta hacer nada.** Lume comprueba la pantalla al encender y:

- usa el DTB que reconoce el panel (la R36S "V5" se reconoce así);
- usa lo que ya aprendió en este equipo;
- si la pantalla no responde (pantalla negra), prueba los otros DTB de la consola, uno por arranque, y aprende el primero que funciona.

La GA36 tiene dos pantallas (panel 1, el de fábrica, y panel 2), y nada las distingue solo: si la imagen de tu GA36 sale mal, elige el otro panel en la lista.

### Elegir en la lista, con los botones

1. Con la consola apagada, **mantén Vol −** y enciéndela.
2. **Sigue manteniendo Vol −** hasta que aparezca la lista (unos 3 segundos después de encender; si sueltas antes, la lista no se abre).
3. La lista muestra los DTB de la consola, los convertidos de otros modelos (marcados "converted") y **Automatic**. Las marcas significan: `(auto)` sería el elegido solo, `(ok)` ya funcionó en este equipo, `(forced)` está forzado desde el PC.
4. **▲ ▼** (o Vol + / Vol −) mueven; en la R36S, **◀ / L1** y **▶ / R1** saltan una página.
5. **A** elige.

La elección queda guardada en la tarjeta, por equipo, y vale en los arranques siguientes. Sin ninguna tecla en 60 s, el arranque sigue con la elección automática.

> **GA36: no la enciendas manteniendo Vol +.** Eso pone la GA36 en un modo USB de fábrica, sin pantalla, hasta apagarla.

### La pregunta "If you can read this, press A to keep it."

En el primer arranque con un DTB nuevo para el equipo, la pantalla pregunta, en inglés, si puedes leer el texto, con una cuenta atrás de 15 s:

- **A**: mantiene el DTB, que pasa a ser el de este equipo.
- **Sin respuesta** (pantalla negra o nadie delante): la consola vuelve sola al DTB anterior y ya no usa ese en este equipo.

La R36S cambia de DTB reiniciando el sistema por dentro, unos segundos más. La GA36 graba la imagen de arranque con el panel elegido y se reinicia una vez.

### Deshacer la elección

- **En la lista:** elige **Automatic** (la última línea). La elección guardada se borra y vuelve la automática.
- **Desde el PC:** en la carpeta `ROMS/system/etc/` de la tarjeta, borra el archivo `dtb-<soc>-<número>.conf` de tu equipo (`dtb-rk3326-…` en la R36S, `dtb-a33…` en la GA36). Para olvidar también lo aprendido, borra `dtb-<soc>-learned.conf`.

### Pantalla negra: forzar el DTB desde el PC

Si la pantalla queda negra y sabes qué DTB sirve:

1. Pon la tarjeta en el PC.
2. En la partición **BOOT**, en la carpeta `dtbs`, crea el archivo de texto `force` con el nombre del DTB en una línea: por ejemplo `ga36-panel2` (GA36 con el panel 2) o `r36s-v5` (R36S V5). Los nombres son los de los archivos de `BOOT/dtbs/a33/` (GA36) y `BOOT/dtbs/rk3326/` (R36S, y los convertidos en `BOOT/dtbs/rk3326/vendor/`), sin el `.dtb`.
3. Devuelve la tarjeta y enciende.

`force` vale mientras el archivo exista. **Borra `BOOT/dtbs/force`** para volver a la elección automática. Un nombre que no existe se ignora. Si el DTB forzado se cuelga antes de la pregunta, apaga y enciende: el siguiente arranque vuelve al último que funcionó.

Los DTB convertidos de otros modelos son **compatibles por conversión, sin garantía**: solo la R36S V5 está probada.

## Dónde están los logs

En la partición `ROMS` de la tarjeta (se abre en cualquier PC, o por el cable del PC):

- `ROMS/logs/boot/boot-<n>.log`: el log de cada arranque. Las líneas `lume-bootsel:` dicen qué DTB se usó y por qué (`selected <nombre> (reason: …)`).
- `ROMS/logs/events.log`: un resumen, con la línea `boot OK device tree selected …`.

Los logs están siempre en inglés.
