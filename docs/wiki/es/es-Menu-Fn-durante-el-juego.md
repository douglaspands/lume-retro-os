# Menú Fn durante el juego

## El menú de Lume (tocar Fn)

Con un juego abierto, **tocar Fn** pausa el juego y abre el menú de Lume encima. Otro toque en Fn (o B) lo cierra y el juego sigue. Con el menú abierto, los botones no llegan al juego.

![Menú de Lume sobre el juego](images/es/ingame-menu.png)

| Línea | Qué hace |
|---|---|
| **Salir del juego** | cierra el juego y vuelve al launcher (pide confirmación) |
| **Reiniciar** | reinicia el juego desde el principio (pide confirmación) |
| **Llamar a otra consola** / **Buscar otra consola** | solo en los juegos que se conectan con otra consola; ver [Jugar con otra consola](es-Jugar-con-otra-consola) |
| **Guardar estado** | cierra el menú y guarda el estado en el slot actual |
| **Cargar estado** | cierra el menú y carga el estado del slot actual |
| **◀ Slot N ▶** | el slot actual, con su fecha y hora a la derecha (o "Vacío"); ◀ ▶ cambian el slot |

En el título están el nombre del juego y la hora. El menú recuerda la última línea usada mientras el juego está abierto.

![El slot actual](images/es/ingame-menu-slot.png)

Las confirmaciones siguen la regla de siempre: **Sí** arriba, **No** abajo con el foco.

![Confirmación de salir](images/es/ingame-end-confirm.png)

Si el emulador se cuelga, el toque en Fn muestra **Forzar cierre**. En un Port o un juego LÖVE el menú solo tiene **Salir del juego**.

## Los atajos (mantener Fn)

Mantener Fn muestra, encima del juego, la lista de los atajos que valen en él, con el slot actual. Al soltar se oculta. El juego no se pausa.

![Atajos de Fn](images/es/ingame-fn-hint.png)

| Atajo | Qué hace |
|---|---|
| Fn + B | menú de RetroArch (abre y cierra) |
| Fn + R1 | guarda el estado en el slot actual |
| Fn + L1 | carga el estado del slot actual |
| Fn + ◀ ▶ | cambia el slot actual |
| Fn + Y | foto de la pantalla del juego |
| Fn + X | barra de estado |
| Fn + Start | sale del juego al instante |
| Fn + Volumen | brillo |

## Avisos en pantalla

Después de guardar, cargar o cambiar de slot, un aviso aparece en la esquina de abajo, encima del juego, que sigue corriendo:

| Aviso | Cuándo |
|---|---|
| **Estado guardado** · Slot N · hora, con la imagen nueva | guardó |
| **Estado cargado** · Slot N · fecha | cargó |
| **◀ Slot N ▶** · fecha o "Vacío" | cambió de slot |
| **Nada que cargar** | el slot está vacío |
| **No se pudo guardar** · error en la tarjeta | el archivo no cambió |

![Estado guardado](images/es/ingame-state-saved.png)

![Slot cambiado](images/es/ingame-slot.png)

![Nada que cargar](images/es/ingame-nothing-to-load.png)

## Barra de estado (Fn + X)

Una franja arriba con los números del juego: cuadros por segundo, uso y reloj de la CPU, uso de la GPU, memoria, temperatura y batería (nivel, consumo y tiempo restante; cargando, el tiempo hasta llenarse). Queda activada en los juegos siguientes hasta otro Fn + X.

![Barra de estado](images/es/ingame-status-bar.png)

## Brillo y volumen en el juego

Volumen + / − y Fn + Volumen muestran la línea del volumen (derecha) o del brillo (izquierda), como en el launcher.

![Brillo en el juego](images/es/ingame-brightness.png)

## El menú de RetroArch (Fn + B)

Fn + B abre el menú del propio RetroArch, limitado al **Menú rápido**. Para el menú completo de RetroArch, activa **Ajustes → Games → Menú completo**.
