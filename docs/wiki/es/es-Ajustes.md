# Ajustes

Ábrelos desde el icono del engranaje al final del Dock, o desde el **menú del sistema** (tocar Fn → Ajustes).

La lista está a la izquierda; a la derecha, el panel del elemento con el foco muestra el valor o lo que hace. En la lista, ▲ ▼ eligen el elemento y **A** o ▶ entran en su panel; en el panel, ▲ ▼ cambian de línea, ◀ ▶ cambian el valor, **A** ejecuta y **B** vuelve a la lista. **B** en la lista vuelve a la pantalla desde donde se abrieron los Ajustes.

Apagar, Reiniciar y Suspender no están aquí: están en el [menú del sistema](es-Primeros-pasos-y-botones) y en el botón de encendido.

## Wi-Fi

El Wi-Fi necesita un adaptador USB de Wi-Fi en el puerto OTG; sin él, el panel dice "Ningún adaptador Wi-Fi" y aparece solo al conectar uno.

![Wi-Fi](images/es/settings-wifi.png)

- **Wi-Fi**: activa y desactiva.
- **Conectado**: la red actual, con la señal y la dirección.
- **Redes guardadas** y **Redes cercanas**: **A** en una red conecta (pide la contraseña en una red protegida), desconecta u olvida.
- **Añadir red**: con el **Botón WPS del router** (pulsa el botón del router; Lume espera hasta 2 min) o con un **Archivo en la tarjeta**.
- **Olvidar todas las redes**: borra las contraseñas guardadas.

La contraseña se escribe con el teclado en pantalla; un teclado USB o Bluetooth también escribe.

![Teclado de la contraseña](images/es/settings-wifi-keyboard.png)

**Desde la tarjeta, sin escribir:** en un PC, crea un archivo `.txt` en la carpeta `ROMS/system/network/` con dos líneas, `red = NombreDeLaRed` y `contraseña = laclave`. Lume lee el archivo al abrir el panel y al activar el Wi-Fi, guarda la red, se conecta y borra el archivo.

![Añadir desde la tarjeta](images/es/settings-wifi-card.png)

**SSH por la red** (para quien usa la terminal, desactivado de fábrica): en el panel del Wi-Fi; activado, muestra el comando y un código para entrar en la consola desde un PC en la misma red.

## Bluetooth

También necesita un adaptador USB. Pensado para auriculares y mandos.

![Bluetooth](images/es/settings-bluetooth.png)

- **Bluetooth**: activa y desactiva. Al activarlo, reconecta solo los últimos auriculares y los mandos.
- **Vincular auriculares** / **Vincular mando**: pon el dispositivo en modo de vinculación (normalmente, mantén su botón hasta que la luz parpadee) y Lume vincula el primero que encuentre, sin elegir en la lista.
- **Vinculados**: **A** conecta, desconecta u olvida.
- **Buscar dispositivos**: la búsqueda dura 15 s, con los auriculares primero; **A** en un dispositivo encontrado lo vincula.
- **Olvidar todos los dispositivos**: empieza de cero.

![Dispositivos encontrados](images/es/settings-bluetooth-found.png)

Con unos auriculares conectados, el sonido va a ellos. Un mando conectado pasa a ser el siguiente jugador. Los vínculos se guardan en la tarjeta.

## Idioma

Português (Brasil), English o Español. Vale para el launcher, para RetroArch y para los mensajes del sistema en pantalla.

![Idioma](images/es/settings-language.png)

## Tema

**Lume** (el predeterminado), **Lume Marcas** (cada consola en el color de su marca, con los logos que pongas en `ROMS/system/lume/themes/lume-marcas/icons/<sistema>.color.png`), **Oscuro** y **Claro**.

![Tema](images/es/settings-theme.png)

## Pantalla

- **Modo ligero**: sin animaciones ni transparencia.
- **Mostrar reloj**: muestra la hora arriba. El reloj solo aparece después de ajustar la hora.

![Pantalla](images/es/settings-display.png)

## Ajustar la hora

Ajusta aquí la fecha y la hora de la consola. Mientras la hora no esté ajustada, el reloj no aparece.

![Ajustar la hora](images/es/settings-time.png)

**A** abre los campos de fecha y hora: **▲ ▼** cambian el valor, **◀ ▶** cambian de campo, **L1 / R1** saltan. **A** pide confirmación ("Ajustar" arriba, Cancelar con el foco).

![Cambiando la hora](images/es/settings-time-set.png)

## Volumen

◀ ▶ ajustan. Los botones de volumen hacen lo mismo en cualquier pantalla.

![Volumen](images/es/settings-volume.png)

## Brillo

◀ ▶ ajustan (Fn + Volumen hace lo mismo en cualquier pantalla). **Reiniciar el aprendizaje** borra el límite de brillo que este equipo aprendió. En la GA36, la franja más alta aparece en ámbar: ahí el panel puede romper la imagen.

![Brillo](images/es/settings-brightness.png)

## Energía

![Energía](images/es/settings-energy.png)

| Línea | Qué hace |
|---|---|
| **Protección de la batería** | activada (de fábrica), la carga se detiene en el nivel elegido con la consola encendida, y un poco antes de llenarse con ella apagada; desactivada, carga hasta el 100% |
| **Detener la carga en** | el nivel en que se detiene la carga |
| **Apagar con batería crítica** | activado, se apaga sola con la batería casi agotada |
| **Overclock** | más rendimiento en los juegos (los relojes de fábrica), más calor y menos batería; desactivado de fábrica. Cada juego puede tener el suyo en el [menú del juego](es-Menu-del-juego) |
| **Modo rendimiento** | procesador siempre al máximo en los juegos: más calor y mucha menos batería |
| **Suspender sin uso** | se suspende sola con el launcher parado (nunca en un juego ni con el cable del PC) |
| **Suspender después de** | 5, 10, 15 o 30 min |

![Suspender sin uso](images/es/settings-energy-idle.png)

## Sistema

Modelo, CPU (reloj y temperatura), memoria, la memoria del propio launcher y el espacio de la tarjeta. Solo muestra valores.

![Sistema](images/es/settings-system.png)

## Acerca de

El sistema, la versión (el build), el modelo, el kernel, las versiones de las bibliotecas principales (SDL, Mesa, RetroArch, Alpine) y de la base de los ports. **Todos los paquetes** abre la lista de todos los paquetes instalados (▲ ▼, L1 / R1 de 10 en 10, B vuelve).

![Acerca de](images/es/settings-about.png)

![Todos los paquetes](images/es/settings-about-packages.png)

## Tarjeta

![Tarjeta](images/es/settings-card.png)

- **Espacio libre** en la partición de los juegos.
- **Última optimización** y **Última verificación**: el arranque en que ocurrieron y cuánto se liberó.
- **Optimizar ahora**: la consola se reinicia, optimiza la tarjeta y repara la partición del sistema antes de abrir los juegos. Pide confirmación.

![Optimizar ahora](images/es/settings-card-optimize.png)

- **Expandir hasta el final de la tarjeta**: aparece cuando sobra espacio sin uso después de la partición de los juegos (por ejemplo, al pasar Lume a una tarjeta más grande). La consola se reinicia y la partición de los juegos crece hasta el final; juegos y partidas siguen como están.

![Expandir](images/es/settings-card-expand.png)

![Confirmación de expandir](images/es/settings-card-expand-confirm.png)

### Tarjeta 2 (ranura 2)

Con una tarjeta exFAT o FAT32 en la **ranura 2**, los juegos de su `roms/<consola>/` entran en la misma lista, y el panel muestra la tarjeta 2:

- **Libre en la tarjeta 2**: su espacio libre.
- **Retirar la tarjeta 2 con seguridad**: escribe lo pendiente y libera la tarjeta. **Sácala solo cuando aparezca "Ya puedes sacar la tarjeta 2".** Con un juego abierto, una copia o el PC usando la tarjeta, sigue en uso y el aviso dice por qué. Si falló una escritura, el aviso pide **guardar de nuevo** en el juego antes de retirarla. Apagar la consola también la libera.
- **Usar otra vez la tarjeta 2**: para la que se liberó y no se sacó.
- Cuando la tarjeta no se puede usar, la línea "Tarjeta 2" dice el motivo ("Formato no admitido", "Tamaño incorrecto", "Dañada", "Identificador repetido", "Solo lectura", "Error de lectura", "Llena"...) y la nota del pie dice qué hacer. No se borra nada sin que lo pidas. En una tarjeta llena, libera al menos 100 MB en un PC.

**Avisos.** Al poner la tarjeta, la consola dice cuántos juegos entraron en la lista. Una tarjeta sacada sin retirarla se avisa; si había un juego suyo abierto, el juego se cierra y **vale la última partida guardada en la tarjeta**.

**Tarjeta con defecto.** Después de cada juego de la tarjeta 2, la consola comprueba que la tarjeta todavía graba y lee. Si no, sus juegos salen de la lista y el aviso dice que la **última partida guardada puede no haberse grabado**. Si la tarjeta falla solo un instante al guardar, el juego sigue y un aviso pide **guardar de nuevo**. Con una tarjeta que ya dio uno de estos avisos, copia las partidas a otro lugar y cambia la tarjeta.

**Reparación.** Una tarjeta sacada sin retirarla se comprueba al volver. Si la reparación quita o cambia archivos de partidas o estados, el aviso dice cuántos y dónde está la copia hecha antes, en la carpeta `recovery/` de la tarjeta 1, o que no hay copia. Esa copia solo la borras tú.

### Formatear la tarjeta 2

- **Formatear la tarjeta 2**: deja la tarjeta de la **ranura 2** vacía y lista para recibir juegos, en exFAT. Sirve también para una tarjeta que la consola no pudo leer. **Borra todo** en ella y no se puede recuperar. La pregunta dice cuántos juegos y partidas hay en la tarjeta ("Formatear y borrar todo" arriba, Cancelar con el foco). Al terminar, la tarjeta ya queda en uso, con las carpetas `roms/`, `bios/`, `saves/` y `states/`.
- Una tarjeta formateada así **no arranca la consola**: para eso, usa "Instalar en la tarjeta 2".
- Si el formateo se corta, la tarjeta puede no leerse hasta que se formatee de nuevo. No cambia nada en la tarjeta del sistema.

### Instalar en la tarjeta 2

- **Instalar en la tarjeta 2**: aparece con una tarjeta en la **ranura 2**, en uso o no (salvo con el identificador repetido). **Borra todo** en la tarjeta 2 e instala en ella Lume de las dos consolas, con una partición de juegos vacía hasta el final. Nada de los juegos, partidas o ajustes de la tarjeta del sistema va con ella. Pide confirmación ("Formatear e instalar" arriba, Cancelar con el foco) y muestra el progreso. Al terminar, la tarjeta 2 ya arranca en la ranura 1 de la GA36 y de la R36S.

![Instalar en la tarjeta 2](images/es/settings-card2.png)

![Confirmación de la tarjeta 2](images/es/settings-card2-confirm.png)

![Progreso](images/es/task-card2.png)

![Tarjeta 2 lista](images/es/settings-card2-ok.png)

Si algo sale mal ("Tarjeta 2 demasiado pequeña", "Tarjeta 2 en uso", "No se pudo escribir en la tarjeta 2"...), no cambia nada en la tarjeta del sistema.

## USB

- **Acceso por cable**: activado (de fábrica), un PC en el cable USB ve los archivos y entra en el sistema de esta consola. Desactivado, el cable solo sirve para jugar con otra consola. Cambia al instante, sin confirmación.
- **Dirección**: la dirección de la consola en la red del cable.

![USB](images/es/settings-usb.png)

Para volver a activarlo sin la pantalla: pon la tarjeta en un PC y borra la línea `usb_ssh = false` de `ROMS/system/lume/settings.toml`.

## Games

- **Actualizar listas**: vuelve a leer las carpetas de los juegos (por ejemplo, después de copiar juegos por el cable).
- **Menú completo**: desactivado, Fn + B abre solo el Menú rápido de RetroArch. Activarlo pide confirmación y avisa de que un cambio erróneo en RetroArch afecta a todos los juegos; vale desde el próximo juego y libera **Abrir RetroArch** (el menú de RetroArch sin juego) y los avisos de RetroArch.

![Games](images/es/settings-games.png)

![Activar el menú completo](images/es/settings-games-full-menu.png)

## Ajustes de fábrica

Para volver todo a los ajustes de fábrica, borra desde un PC la carpeta `ROMS/system/` de la tarjeta. Los juegos y las partidas se quedan.
