# Desarrollo

Esta parte es para quien quiere generar la imagen, cambiar el sistema o probar en las consolas. La documentación completa (en portugués) está en el repositorio: `README.md`, `docs/BUILD.md`, `docs/LAUNCHER.md`, `docs/LOGS.md`, `docs/LUME-LINK.md`, `docs/SERVICOS.md` y los cambios en `openspec/`.

> **Hecho por IA, con supervisión humana.** Lume Retro OS fue creado por inteligencia artificial (Claude, de Anthropic) bajo la supervisión del desarrollador Douglas Panhota. El código, los parches, las pruebas y esta documentación los escribió Claude; cada cambio fue pedido, decidido, revisado y probado en las consolas por el desarrollador, con un plan en `openspec/` para cada uno.

## Generar la imagen

Requisitos: Linux con `podman` (sin root), [`uv`](https://docs.astral.sh/uv/), `qemu-user` registrado en binfmt para armv7 y aarch64, y unos 17 GB libres para la caché (`.cache/`). Todo se compila en contenedores.

```sh
uv sync                                   # crea el .venv con el comando lume
uv run lume doctor                        # comprueba el PC y dice cómo corregir lo que falta
uv run lume build console                 # la tarjeta única de la GA36 y la R36S
uv run lume flash console /dev/sdX        # graba la tarjeta entera (pide confirmación)
```

- **La primera vez:** cada consola arranca con el cargador de su fabricante, que no está en el repositorio. Copia el inicio de la tarjeta original de cada una y apunta `LUME_GA36_FACTORY` y `LUME_R36S_FACTORY` a las copias (detalles en el `README.md`).
- **Todo de una vez:** `uv run lume release --flash /dev/sdX --roms var/roms_default` comprueba el PC, genera y graba, con los juegos libres de ejemplo.
- **Build por partes (fragmentos):** `uv run lume build lume-core` recompila solo ese paquete (y lo que depende de él) y archiva un build sin imagen, listo para `lume push`. `uv run lume build --console r36s kernel` rehace solo el kernel de una consola.
- **Un paquete:** `uv run lume pkg r36s retroarch` recompila un paquete de `aports/` para una capa (`ga36`, `r36s`, `vm`).
- **Enviar a la consola por el cable:** `uv run lume push` (ver [Actualizar por el cable del PC](es-Actualizar-por-el-cable-del-PC)); `lume push --hot lume-core` cambia un fragmento en la RAM, sin reiniciar.
- **La VM x86:** `uv run lume build vm`, `uv run lume vm` (ventana; `--ssh` para los comandos `lume dev`) y `uv run lume test-vm` (prueba de aceptación).
- **Experimentos:** `--experiment` archiva un build sin mover `latest`; `--variant NOMBRE` genera un kernel de experimento.
- El build usa la mitad de los núcleos, con prioridad baja, y salta las etapas cuyas entradas no cambiaron; `--clean` las fuerza todas y `--jobs N` cambia el paralelismo.

## Qué contiene la imagen

Una tarjeta, dos capas de hardware: cada consola arranca su propio sistema, y las dos usan la misma partición de juegos `ROMS` (exFAT, legible en cualquier PC).

| Pieza | Qué es |
|---|---|
| Base | **Alpine Linux estable** (la raíz es de solo lectura, en squashfs) |
| Kernel | Linux de la línea `linux-lts` de Alpine estable, compilado por el proyecto, con parches numerados por consola |
| Gráficos | el Mesa del proyecto: `lima` en la GA36 (Allwinner A33), `panfrost` y Vulkan (PanVK) en la R36S (Rockchip RK3326) |
| SDL | SDL3, con `sdl2-compat` para los programas de SDL2 |
| Emuladores | RetroArch con cores libretro: **un emulador por sistema**, elegido para funcionar bien en las dos consolas (los arcades mantienen alternativas, y la Nintendo 64 tiene dos); PPSSPP para la PSP; LÖVE |
| Ports | la base glibc de PortMaster, aislada del sistema |
| Cargadores de arranque | los de fábrica de cada consola, al principio de la tarjeta |

### Los servicios y paquetes `lume-*`

| Paquete | Qué hace |
|---|---|
| `lume-launcher` | el launcher: la interfaz (`lume-ui`, en Rust y SDL3), las listas de juegos y el supervisor que abre cada juego (`lume-run`) y dibuja el menú Fn (`lume-menu`); y `lume-ctl`, que muestra el estado de los servicios, sigue los eventos y envía pedidos, solo cuando se le llama |
| `lume-launcher-data` | traducciones, temas y la plantilla de tema |
| `lume-games` | el catálogo de juegos: sistemas, runners, listas y el servicio del índice del launcher (`lume-index`) |
| `lume-core` | los scripts y ajustes centrales: logs, sesión, servicio del frontend |
| `lume-input` | los controles de la consola: un mando virtual, Fn y los atajos, el volumen |
| `lume-audio` | el sonido: mezclador, salida de auriculares, prueba de audio |
| `lume-power` | energía y memoria: perfiles, suspensión, swap en ZRAM, brillo |
| `lume-powerctl` | los relojes de la CPU y la GPU según la carga y el cuello de botella del juego |
| `lume-saves` | la persistencia de partidas y ajustes, y las peticiones de mantenimiento de la tarjeta (`lume-card`) |
| `lume-usb` | el puerto OTG: archivos (MTP), red USB, el juego con otra consola (`lume-link`) |
| `lume-net` | Wi-Fi y Bluetooth (`lume-netd`, `lume-btd`) y SSH por Wi-Fi |
| `lume-retroarch-cfg` | los ajustes de RetroArch: por consola, de fábrica, y la autoconfiguración de mandos |
| `lume-bootsel` | el logo del arranque con la barra y la elección del device tree (DTB) en el initramfs |
| `lume-initramfs-static` | las herramientas de la tarjeta en el initramfs (particiones, exFAT, verificación, expansión) |
| `lume-logd` | la recogida de los logs de diagnóstico |
| `lume-diag` | la autoprueba, la información del hardware y su resumen |
| `lume-glibc` | ejecuta un port glibc de PortMaster en su propio espacio aislado |
| `lume-cardid` | la huella de la tarjeta (para saber si cambió de consola) |
| `lume-devmem` | lee o escribe un registro del hardware (diagnóstico) |

## Todos los comandos `lume`

Ejecuta con `uv run lume <comando>` (o `.venv/bin/lume`). Cada uno tiene `--help`.

### Build

| Comando | Qué hace |
|---|---|
| `lume doctor` | comprueba lo que un build necesita (podman, binfmt, uv, disco, áreas de arranque de fábrica, git) y cómo corregirlo |
| `lume build console\|vm` | genera la imagen; `--all` hace la vm, la prueba y después la consola; `--lang`, `--clean`, `--jobs`, `--experiment` |
| `lume build <fragmentos>` | recompila solo esos paquetes y los que dependen de ellos, para `lume push` (`--console` lo limita a una consola) |
| `lume build kernel --console <c>` | solo el kernel, los módulos y los DTB de una consola; `--variant NOMBRE` para un kernel de experimento |
| `lume release` | `doctor`, `build console` y, con `--flash`, graba la tarjeta; `--roms` copia una carpeta de juegos |
| `lume pkg <capa> <nombres>` | compila paquetes de `aports/` para `ga36`, `r36s` o `vm`; `--checksum` solo actualiza los sha512 |
| `lume cores-lume` | genera los APKBUILD de los cores `_lume` (compilados con las flags de la CPU) a partir de los del upstream |
| `lume build-glibc --arch armhf\|arm64` | genera la base glibc de los ports de PortMaster |
| `lume dtb-import` | convierte device trees de fábrica del RK3326 para el kernel del proyecto |
| `lume gpu corpus\|conformance\|shaderdb\|shaderdb-diff\|precompile` | trabajo en el driver gráfico: el corpus de shaders, la conformidad (dEQP, VK-CTS), las estadísticas del compilador, la precompilación |

### Instalar y actualizar

| Comando | Qué hace |
|---|---|
| `lume flash console\|vm <disco>` | graba la imagen en la tarjeta; `--full` (por defecto) con `ROMS`, `--update` solo el sistema, conservando los juegos; `--build`, `--eject` |
| `lume push` | actualiza la consola por el cable; `--build`, `--dry-run`, `--hot <fragmento>`, `--console`, `--own-only`, `--ga36-boot`, `--no-wait` |
| `lume eject <disco>` | vacía, desmonta y apaga la tarjeta con seguridad |
| `lume vm` | ejecuta la imagen de la vm en QEMU/KVM; `--headless`, `--gamepad`, `--share`, `--roms`, `--ssh` |
| `lume discs chd` | convierte imágenes de disco (ISO, CSO, CUE/BIN, GDI) a CHD con zstd, comprobando cada una |
| `lume profile-check` | lista las funciones que perdieron el perfil grabado (PGO) en un build, de un paquete o de `--log ARCHIVO` |

### Herramientas de la consola por el cable (`lume dev`)

Todos aceptan `--host` (la dirección de la consola; `127.0.0.1:PUERTO` para la vm) y la mayoría `--console ga36|r36s|vm` (se niega si la consola del cable es la otra).

| Comando | Qué hace |
|---|---|
| `lume dev wait` | espera a que la consola responda por el cable |
| `lume dev sh <comando>` | ejecuta un comando en la consola como root |
| `lume dev ctl <args>` | ejecuta el `lume-ctl` de la consola: `status` (el estado de cada servicio, o "not running"), `watch` (los cambios y eventos, al instante), `list` y `<servicio> <pedido>` (por ejemplo `power reload`); detalles en `docs/SERVICOS.md` |
| `lume dev shot [archivo]` | guarda un PNG de la pantalla; `--compare`/`--update` comparan con la referencia |
| `lume dev keys <secuencia>` | pulsa botones, por ejemplo `a,down*3,fn+start` |
| `lume dev log` | muestra el log del arranque actual |
| `lume dev check` | ejecuta la autoprueba de la consola |
| `lume dev replay record\|stop\|play` | graba y reproduce un replay de RetroArch |
| `lume dev record` / `lume dev play` | graba los botones pulsados en la consola y los reproduce, midiendo el retardo |
| `lume dev run <guion>` | ejecuta un guion de prueba (`tests/device/scripts/`) |
| `lume dev roms push <carpeta>` | copia a la tarjeta los juegos de prueba que faltan, comprobando el SHA256 |
| `lume dev watch <fragmento>` | en cada archivo guardado: build del fragmento y `push --hot` |

### Pruebas y mediciones

| Comando | Qué hace |
|---|---|
| `lume test-vm` | prueba de aceptación automática de la vm (`--keep` conserva el disco) |
| `lume power report` | resume las métricas de energía de la tarjeta por escenario y sistema (sin nombres de juegos) |
| `lume bench run\|report\|dynarec\|threads\|import` | las pruebas de rendimiento en las consolas y los informes en `docs/benchmark/` |
| `uv run pytest` | las pruebas del PC (`tests/unit` y otras) |

### Jugar con otra consola

| Comando | Qué hace |
|---|---|
| `lume link-proxy --center <consola>` | reenvía una partida entre consolas conectadas a los cables del PC; `--port`, `--delay`, `--loss`, `--cut-after` simulan fallos |
| `uv run python tests/device/link_match.py` | abre y comprueba una partida en las dos consolas por el PC |

### Limpieza

| Comando | Qué hace |
|---|---|
| `lume clean` | lista (y con `--yes` borra) los restos de build: imágenes antiguas, árboles de kernel viejos, borradores de `cache/tmp` |

## Los servicios de la consola y las pruebas automáticas

### `lume-ctl`: ver y tocar los servicios

`lume-ctl` (paquete `lume-launcher`) muestra el estado de los servicios de la consola, sigue los eventos y envía pedidos. **Nada lo inicia y nada de él se queda ejecutándose:** cada llamada lee los archivos de `/run/lume` y termina. Se ejecuta como root (por SSH, o desde el PC con `lume dev ctl`). La salida es en inglés y nunca trae el nombre de un juego ni el contenido de un pedido.

| En la consola | Qué hace |
|---|---|
| `lume-ctl status [<servicio>...]` | un bloque por servicio: su estado, o `not running` (parado), o `unavailable` (hay estado, pero de una versión que este build no lee) |
| `lume-ctl watch [<servicio>...]` | los bloques y, después, cada cambio y cada evento nuevo del `events.log`, al instante; Ctrl-C termina |
| `lume-ctl list` | los servicios y los pedidos que acepta cada uno |
| `lume-ctl <servicio>` | el bloque de un servicio y sus pedidos |
| `lume-ctl <servicio> <pedido...>` | envía el pedido (por ejemplo `power reload`) y dice dónde ver el resultado |

- **Servicios:** `power`, `sleep`, `link`, `bt`, `net`, `card`, `clock`, `audio` y `progress`.
- **Códigos de salida:** `0` hecho; `1` rechazado o servicio ocupado; `2` pedido que el servicio no acepta (no se envía nada); `3` servicio parado.
- **En el PC:** `uv run lume dev ctl status`, `uv run lume dev ctl --console r36s watch power`, `uv run lume dev ctl power reload`. Es el mismo programa, con su salida y su código de salida.

### El contrato de los servicios

Cada servicio vive en `/run/lume/<servicio>/` y tiene dos canales: el **`state`**, un archivo de líneas `clave valor` con la versión en la primera línea (`version 1`), reemplazado entero, que solo escribe el servicio; y el **`cmd`**, una FIFO donde cualquier cliente escribe un pedido por línea, sin esperar respuesta (el resultado aparece en el `state` o en el `events.log`). Quien lee comprueba la versión y trata una versión que no conoce como servicio no disponible; un `state` que dejó un servicio que murió (su `pid` ya no existe) cuenta como "no está en marcha". Los canales, quién escribe y quién lee cada uno, los formatos y las versiones están en el inventario de `docs/SERVICOS.md` (la sección 19 tiene el contrato y la 21 el `lume-ctl`).

### Pruebas de jugar con otra consola

- **En el PC, sin aparato:** `cargo test --manifest-path lume/Cargo.toml -p lume-link --test e2e` (unos 15 s; se ejecuta en cada merge). Dos consolas simuladas en loopback, cada una con el `lume-link` y el `lume-run` reales y un launcher, RetroArch, menú y servicio de energía falsos: invitación, la partida automática de la GBA, el cable de la GB, un solo cartucho con y sin BIOS, modo rendimiento, una caída y una versión distinta.
- **En las consolas, sin nadie en los mandos:** `tests/device/link_suite.py`, con las dos consolas en los cables del PC (la partida pasa por `lume link-proxy`). Una partida por sistema con modo de conexión en el catálogo; antes de cada una las dos vuelven a la pantalla de inicio, y las partidas guardadas y los ajustes se devuelven al final.

  ```sh
  uv run python tests/device/link_suite.py list --config <suite.toml>
  uv run python tests/device/link_suite.py run --config <suite.toml> [--only <sistema>]... [--report <archivo>]
  uv run python tests/device/link_suite.py record --config <suite.toml> --system <sistema> --console r36s|ga36
  ```

  `list` muestra los sistemas con modo de conexión y si la configuración tiene cada uno. `run` juega las partidas e imprime la tabla de comprobaciones (el juego abre, conexión, datos en los dos sentidos, desincronización, modo rendimiento en las dos, velocidad, el corte de la conexión con cada juego siguiendo solo a velocidad normal), sin nombres de juegos, y la guarda en `cache/tmp/link-suite/`; sale con 1 si algún sistema falla. `record` graba, con una persona en la consola, los botones hasta la sala de conexión de los juegos que solo usan el cable allí (GBA, GB/GBC y N64).
- **La configuración queda fuera de git** (en `cache/` o `var/`), porque dice qué juegos usar: un TOML con el centro, el tiempo de partida y, por sistema y consola, un trozo del nombre del archivo del juego. Nada de ella entra en el repositorio. Formato y comprobaciones: `docs/LUME-LINK.md`.

## Controladores de video: lo mínimo para una consola nueva

Para llevar Lume a otra consola, su controlador de video necesita por lo menos las mecánicas que ya existen en la GA36 y la R36S. La página [Controladores de video](es-Controladores-de-video) trae cada una, con lo que se midió, cómo comprobarla en un controlador nuevo, el paso a paso y lo que no funcionó.

## La carpeta `tools/`

| Carpeta | Qué es |
|---|---|
| `tools/link-proxy` | el reenvío de partidas por el PC (`lume link-proxy`), un proyecto independiente |
| `tools/gba-link-harness` | banco de pruebas del cable link de la GBA en el PC |
| `tools/n64-link-harness` | banco de pruebas del multijugador de la N64 en el PC |
| `tools/core-ab-harness` | compara dos builds de un core lado a lado |
| `tools/wiki-shots` | genera las imágenes de este manual a partir del prototipo de las pantallas |

## Cómo trabaja el proyecto

- Cada cambio es un change de OpenSpec (`openspec/changes/`), con propuesta, diseño, specs y tareas, y las pruebas en las consolas anotadas en `docs/BRINGUP-*.md`.
- El upstream (kernel, U-Boot, aports, RetroArch) queda intacto y fijado; los cambios son parches numerados.
- Siempre la versión estable: la base, el kernel, Mesa, SDL y RetroArch siguen a Alpine estable.
- Los pendientes que piden un cambio propio están en `docs/PENDENCIAS.md`.
