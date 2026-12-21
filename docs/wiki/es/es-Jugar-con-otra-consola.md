# Jugar con otra consola

> **En pruebas.** El juego con otra consola está listo en el sistema y todavía se está probando en las consolas. Algunas pantallas y mensajes pueden cambiar.

Dos consolas con Lume, unidas por un **cable USB-C a USB-C** en el puerto OTG de cada una, juegan juntas. Para quien juega hay una sola manera, sea cual sea la consola emulada:

- **Game Boy, Game Boy Color y Game Boy Advance**: el cable hace de cable link de los de antes. Cada consola ejecuta **su** juego y **su** partida; pueden ser juegos distintos que se comunican (los intercambios entre versiones de una misma serie, por ejemplo). La conexión empieza cuando el juego entra en su modo de link.
- **Las demás (NES, Super Nintendo, Mega Drive, PC Engine, PlayStation, arcade, Nintendo 64...)**: las dos ejecutan el **mismo** juego; cada consola es un jugador (quien hospeda es el jugador 1). La partida de la segunda consola no cambia.

Las pantallas solo dicen "jugar con otra consola".

## Los pasos

1. **Conecta el cable USB-C** en los puertos OTG de las dos consolas. La R36S alimenta el cable; con dos R36S, la primera que busque. La GA36 no alimenta el cable.
2. **Abre el juego y llama a la otra consola**, de una de estas maneras:
   - en el launcher, en el [menú del juego](es-Menu-del-juego): **Jugar con otra consola** (aparece con el modelo de la otra consola a la derecha);
   - con el juego abierto, en el [menú Fn](es-Menu-Fn-durante-el-juego): **Llamar a otra consola** (o **Buscar otra consola**, si la otra todavía no se encontró en el cable).
3. **La otra consola recibe la invitación** y elige **Aceptar**. Si tiene más de un juego que se conecta, elige con cuál.
4. **Las dos guardan una copia de la partida** y empieza el juego. Durante la partida, las consolas están en modo rendimiento.
5. **Para terminar**, cierra el juego o quita el cable: cada una sigue sola, con un aviso.

En la Game Boy Advance, la conexión también empieza **sola**: con el juego abierto en las dos, basta con conectar el cable y entrar en el modo de link del juego.

## Desde el launcher

![Jugar con otra consola en el menú del juego](images/es/link-game-menu.png)

Quien invita ve **Invitación enviada**, con Cancelar:

![Invitación enviada](images/es/link-waiting.png)

La otra consola ve la invitación encima de cualquier pantalla, con el foco en **Rechazar** (B también rechaza):

![Invitación recibida](images/es/link-invite.png)

Con más de un juego que se conecta, elige:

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

## Durante la partida

- El menú Fn **no pausa** el juego (el otro jugador sigue) y no tiene Reiniciar ni Cargar estado. Guardar estado sigue valiendo.
- Cargar estado y el menú de RetroArch no valen en la partida: aparece el aviso "No vale en la partida".
- Si la otra consola sale o el cable se cae, un aviso lo dice y el juego sigue solo en tu consola.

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

## Lo que hace falta

- Las dos consolas con la misma versión de Lume.
- En los sistemas que no son Game Boy, el mismo juego en las dos, con el mismo emulador.
- Mega Drive, Master System, SG-1000 y Sega CD, por ahora, solo entre dos consolas del mismo modelo (dos GA36 o dos R36S).

Si tu progreso se estropea, recupera la partida desde las [copias de la partida](es-Estados-guardados-y-copias-de-la-partida).

Sin un cable entre las consolas, se puede jugar por los cables de un PC: ver [Jugar con otra consola por el PC](es-Jugar-con-otra-consola-por-el-PC).
