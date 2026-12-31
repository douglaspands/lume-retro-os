# Actualizar por el cable del PC

Una versión nueva de Lume llega a la consola por el cable USB, sin sacar la tarjeta. Juegos, partidas y ajustes se quedan.

## Lo que hace falta

- Un PC con Linux y el proyecto de Lume, con [`uv`](https://docs.astral.sh/uv/), y una versión generada (ver [Desarrollo](es-Desarrollo)).
- Un cable USB en el puerto **OTG** de la consola (no en el de carga), sin adaptador.
- Batería por encima del 20%.
- En **Ajustes → USB**, **Acceso por cable** activado (de fábrica).

## Los pasos

1. Enciende la consola y conecta el cable. En el PC aparece como "Lume GA36" o "Lume R36S".
2. En la carpeta del proyecto, ejecuta:

   ```sh
   uv run lume push
   ```

3. El comando lee la consola (versión, modelo, batería, espacio), muestra lo que va a cambiar y pide confirmación.
4. Envía solo los archivos que cambiaron, comprueba cada uno **en la consola** y, si alguno llega distinto, no cambia nada.
5. La consola muestra la pantalla de la actualización y se reinicia con la versión nueva. El comando espera a que la consola vuelva y comprueba el arranque.

![Recibiendo una actualización](images/es/task-update.png)

Si el cable se cae o se acaba la energía a mitad, el siguiente `lume push` lo envía todo otra vez, y la consola sigue arrancando con la versión anterior. Si nada más funciona, la tarjeta se vuelve a grabar desde el PC con `lume flash console /dev/sdX --update`, que conserva los juegos.

`lume push --build <versión>` envía una versión concreta; `lume push` solo vuelve a la más reciente.

## Archivos por el cable

Con el mismo cable, el PC también ve la partición de juegos de la consola:

- **En el gestor de archivos** (MTP): la consola aparece como un dispositivo, con `ROMS` (juegos, BIOS, partidas, fotos, logs). Copia los juegos a `roms/<sistema>/` y usa **Ajustes → Games → Actualizar listas**.
  Con la tarjeta 2 en la consola, aparece al lado como `ROMS SD2`, también cuando entra con el cable ya conectado. En la tarjeta 2 un archivo recibe su nombre solo después de copiado entero. Durante una copia, la extracción segura de la tarjeta se rechaza: espera a que termine la copia. Después de copiar, usa **Actualizar listas** o quita el cable.
- **Por la red del cable** (para quien usa la terminal): `sftp://root@<dirección>/storage` en el gestor de archivos, o `scp` y `rsync`. La dirección está en **Ajustes → USB**.
