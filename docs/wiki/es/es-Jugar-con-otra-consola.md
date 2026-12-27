# Jugar con otra consola

> **En pruebas.** El juego con otra consola está listo en el sistema y todavía se está probando en las consolas. Algunas pantallas y mensajes pueden cambiar.

Dos consolas con Lume, unidas por un **cable USB-C a USB-C** en el puerto OTG de cada una, juegan juntas. Para quien juega hay una sola manera, sea cual sea la consola emulada:

- **Game Boy, Game Boy Color y Game Boy Advance**: el cable hace de cable link de los de antes. Cada consola ejecuta **su** juego y **su** partida; pueden ser juegos distintos que se comunican (los intercambios entre versiones de una misma serie, por ejemplo). La conexión empieza cuando el juego entra en su modo de link.
- **Las demás (NES, Super Nintendo, Mega Drive, PC Engine, arcade, Nintendo 64...)**: las dos ejecutan el **mismo** juego; cada consola es un jugador (quien hospeda es el jugador 1). La partida de la segunda consola no cambia. Super Nintendo también funciona entre una GA36 y una R36S.

Las pantallas solo dicen "jugar con otra consola".

## Los pasos

1. **Conecta el cable USB-C** en los puertos OTG de las dos consolas. La R36S alimenta el cable; con dos R36S, la primera que busque. La GA36 no alimenta el cable. La R36S además busca la otra consola sola, cada cierto tiempo (en pruebas).
2. **Abre el juego y llama a la otra consola**, de una de estas maneras:
   - en el launcher, en el [menú del juego](es-Menu-del-juego): **Jugar con otra consola** (aparece con el modelo de la otra consola a la derecha);
   - con el juego abierto, en el [menú Fn](es-Menu-Fn-durante-el-juego): **Llamar a otra consola** (o **Buscar otra consola**, si la otra todavía no se encontró en el cable).
3. **La otra consola recibe la invitación** y elige **Aceptar**. Si tiene más de un juego que se conecta, elige con cuál.
4. **Las dos guardan una copia de la partida** y empieza el juego. Toda partida se ejecuta en **modo rendimiento** en las dos consolas, y el modo vuelve a tu elección cuando termina.
5. **Para terminar**, cierra el juego o quita el cable: cada una sigue sola, con un aviso.

## Game Boy, Game Boy Color y Game Boy Advance: la conexión es automática

En estos sistemas no hace falta invitar a nadie: con el juego abierto en las dos consolas y el cable conectado, la partida **empieza sola** cuando **los dos juegos entran en el menú de link** (la sala de conexión del propio juego). No aparece ninguna pantalla y el juego no se reinicia; el aviso "Conectada" lo confirma.

- Algunos juegos piden elegir el modo de conexión. Elige el de varios cartuchos (en algunos juegos la opción se llama **Multipak link**); el modo de un solo cartucho está en la sección siguiente.
- Si la conexión tarda, la línea **Buscar otra consola** del [menú Fn](es-Menu-Fn-durante-el-juego) busca la otra consola en el cable al instante.
- Los sistemas que no son Game Boy usan la invitación de los pasos anteriores.

## Las consolas nuevas

> **En pruebas.**

| Consola | Cómo se conecta |
|---|---|
| Neo Geo Pocket y Neo Geo Pocket Color | por el cable link de la portátil: cada una con su juego, y la conexión empieza sola cuando el juego entra en su menú de link. Una en blanco y negro se conecta con una Color |
| WonderSwan y WonderSwan Color | lo mismo, por el cable de WonderSwan |
| MSX, MSX2 y ColecoVision | por invitación, las dos con el mismo juego; el juego se reabre para la partida y cada una juega con su mando (y su [mapa de botones](es-Menu-Fn-durante-el-juego)) |

En MSX y ColecoVision, las dos consolas necesitan además las mismas BIOS (o ninguna) y las mismas opciones del emulador; si no, aparece **BIOS diferentes** u **Opciones diferentes**. El Tamagotchi no se conecta con otra consola.

## Invitación con un juego abierto

La invitación llega aunque la otra consola esté en medio de un juego, sea cual sea. Su juego se pausa y la pregunta aparece encima:

![Invitación encima de un juego](images/es/ingame-link-invited.png)

**Rechazar** (con el foco; B también) sigue con el juego. **Aceptar** cierra ese juego, como desde el menú, y abre el juego de la invitación. Si no hay un juego que se conecte, aparece **Ningún juego para esta partida**.

## Desde el launcher

En el [menú del juego](es-Menu-del-juego), **Jugar con otra consola** aparece incluso antes de encontrar la otra: entonces Lume busca por el cable hasta 25 segundos e invita solo cuando la otra responde. En la GA36, busca también en la otra consola, porque la GA36 no alimenta el cable.

![Jugar con otra consola en el menú del juego](images/es/link-game-menu.png)

Quien invita ve **Invitación enviada**, con Cancelar:

![Invitación enviada](images/es/link-waiting.png)

La otra consola ve la invitación encima de cualquier pantalla, con el foco en **Rechazar** (B también rechaza):

![Invitación recibida](images/es/link-invite.png)

Si tiene un juego con el mismo nombre, **Aceptar** entra directo en él. Solo cuando no lo tiene, elige entre los juegos que se conectan:

![Con qué juego](images/es/link-pick.png)

Si la otra no acepta, **Invitar de nuevo** o **Volver**:

![Invitación no aceptada](images/es/link-refused.png)

## Con el juego abierto, desde el menú Fn

Con otra consola en el cable, el menú Fn tiene **Llamar a otra consola**, con su modelo:

![Llamar a otra consola](images/es/ingame-call.png)

![Esperando la respuesta](images/es/ingame-call-wait.png)

Sin otra consola encontrada, la línea es **Buscar otra consola**: la consola busca por el cable hasta 20 segundos.

![Buscar otra consola](images/es/ingame-find.png)

![Buscando por el cable](images/es/ingame-find-wait.png)

Aceptada, un aviso lo confirma y el juego sigue (en algunos sistemas el juego se reabre en el mismo punto):

![Conectada](images/es/ingame-link-on.png)

## Entrar sin el juego (Game Boy Advance, un solo cartucho)

Algunos juegos de Game Boy Advance tienen el modo de **un solo cartucho**: una consola tiene el juego y la otra recibe el programa por el cable, como una GBA sin cartucho. Aquí la segunda consola **no necesita tener el juego**.

1. En la consola que **tiene** el juego: menú del juego, **Jugar con otra consola** (o **Llamar a otra consola**, en el menú Fn).
2. En la otra consola: **Aceptar** y, en la pregunta, **Entrar sin el juego** (si tiene otros juegos de GBA, la opción está en la lista, antes de Rechazar).
3. En la consola que tiene el juego, cuando se abra, entra en el modo de un solo cartucho del juego e inicia el envío.
4. Espera: el juego llega por el cable en unos **2 minutos** y entonces juegan las dos.

![¿Entrar sin el juego?](images/es/link-no-game.png)

- La consola sin el juego necesita el archivo **`gba_bios.bin`** en la carpeta `bios` de su tarjeta (solo esa). Sin la BIOS no se abre nada: aparece el aviso **Falta la BIOS de GBA** y la consola que invitó ve el rechazo.
- Las dos consolas están en modo rendimiento desde que se abre el juego, porque el envío es largo.
- La consola sin el juego no guarda nada en su tarjeta: el programa que recibió desaparece al cerrar el juego.

![Falta la BIOS de GBA](images/es/link-no-bios.png)

## Durante la partida

- El menú Fn **no pausa** el juego (el otro jugador sigue) y no tiene Reiniciar ni Cargar estado. Guardar estado sigue valiendo.
- Cargar estado y el menú de RetroArch no valen en la partida: aparece el aviso "No vale en la partida".
- Si la otra consola sale o el cable se cae, un aviso lo dice y el juego sigue solo en tu consola, **a velocidad normal** (el modo rendimiento de la partida termina con ella).

![Menú en la partida](images/es/ingame-link-menu.png)

![La otra consola se desconectó](images/es/ingame-link-lost.png)

## Mensajes que pueden aparecer

| Mensaje | Qué hacer |
|---|---|
| **La … está en otro juego** | invita de nuevo cuando el otro jugador vuelva al menú |
| **Estos juegos no se conectan** | la otra consola no tiene un juego que se conecte con este |
| **Tarjeta llena** | libera espacio: la partida no se abre sin la copia de la partida guardada |
| **La … necesita actualizarse** | las dos consolas necesitan la misma versión de Lume |
| **El cable no tiene energía** | pasa el adaptador USB a la otra consola o conecta un hub con fuente |
| **Falta la BIOS de GBA** | copia `gba_bios.bin` en la carpeta `bios` de la tarjeta de la consola que entra sin el juego |

## Lo que hace falta

- Las dos consolas con la misma versión de Lume.
- En los sistemas que no son Game Boy, el mismo juego en las dos, con el mismo emulador.
- Sega CD y PlayStation tienen la partida **en pausa**: la consola que hospeda todavía no llega a la velocidad completa, así que la opción no aparece en esos juegos.
- Un juego LÖVE con partida en red usa la misma invitación.
- Si elegiste para un juego un emulador que no admite partidas, la partida usa el emulador del sistema; jugando solo, se mantiene tu elección.

Si tu progreso se estropea, recupera la partida desde las [copias de la partida](es-Estados-guardados-y-copias-de-la-partida).

Sin un cable entre las consolas, se puede jugar por los cables de un PC: ver [Jugar con otra consola por el PC](es-Jugar-con-otra-consola-por-el-PC).
