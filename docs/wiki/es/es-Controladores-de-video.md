# Controladores de video: lo mínimo para una consola nueva

El controlador de video (driver) es el programa que entrega los dibujos de los juegos a la GPU. Lume parte de Mesa y suma parches propios, la serie **`lume-gpu`** (`aports/mesa/`). Esta página lista lo que una consola nueva necesita para quedar **por lo menos** al nivel de la GA36 y la R36S, y cómo comprobar cada punto.

- **Los dos controladores de hoy:** `lima` en la GA36 (Mali-400, OpenGL ES 2) y `panfrost` en la R36S (Mali-G31, OpenGL ES 3.1). La R36S también tiene Vulkan, por PanVK.
- **(M)** quiere decir medido en la consola; **(L)**, solo leído en el código. Cada número vale para la consola en la que se midió. **En otra GPU no se promete ninguna ganancia: hay que medir.**
- **General** es lo que cualquier consola necesita; **de esta GPU** es lo que solo resultó útil en ese hardware.
- Las medidas completas están en `docs/tuning/ga36.md` y `docs/tuning/r36s.md` (en portugués).

## Las mecánicas

### Velocidad del controlador

| Mecánica | Por qué importa | GA36 (`lima`) | R36S (`panfrost`) | Cómo comprobarla en un controlador nuevo |
|---|---|---|---|---|
| **OpenGL en un segundo hilo** (general). El emulador solo anota los dibujos, y otro núcleo habla con el controlador | Sin él, un núcleo hace todo y los demás sobran. N64 pesado: 76 → 98% en la GA36 y 87 → 98% en la R36S (M). En la R36S, 98% es el máximo: la pantalla muestra 59 cuadros por segundo y el juego pide 60 | Parche `0005`, activado de fábrica solo en N64 (`parallel_n64`) | Parche `0006`, activado de fábrica también solo en N64 | El controlador tiene que declarar `map_unsynchronized_thread_safe`, y solo puede hacerlo después de revisar su mapeo de memoria. Pasa con: un hilo `:gl0` en el proceso, `glthread_race` y `glshare_race` sin celda equivocada, el detector de carreras sin aviso en el controlador e imagen idéntica |
| **La memoria guardada sigue mapeada** (general). El controlador reutiliza bloques sin volver a pedirlos al kernel | Sin esto, la R36S volvía a mapear bloques 535 veces por segundo en Saturn. Con la corrección: Saturn 60 → 78%, N64 67 → 74% (M) | Mesa ya lo hace (L) | Parche `0003`, de fábrica | `tests/device/drm_calls.py`: pocas llamadas para mapear y soltar bloques con el juego ya en marcha |
| **Límite de la memoria guardada** (general) | Sin límite, el controlador puede retener RAM que el juego necesita (L) | Sin límite propio; quedan unos 300 MB de RAM con un juego abierto (M) | 32 MB; Saturn usa de 3 a 18 MB (M) | `tests/device/gpu_memory.py` y `driver_soak.py`: la memoria deja de crecer |
| **Encontrar un bloque sin recorrer la lista** (de esta GPU; comprobar en las otras) | La búsqueda pesaba con muchos bloques. N64 pesado: 72,4 → 76,0% (M) | Parche `0004`, de fábrica | Sin parche: esa búsqueda no apareció como problema | `driver_ab.py --profile`: ninguna búsqueda en lista entre las funciones más caras |

### Pantalla y ritmo de los cuadros

| Mecánica | Por qué importa | GA36 | R36S | Cómo comprobarla en un controlador nuevo |
|---|---|---|---|---|
| **Vulkan encuentra la pantalla** (general, si hay Vulkan). En muchos chips, la pantalla y la GPU son dispositivos separados | Sin esto, un programa Vulkan a pantalla completa no abre | No se aplica: no hay Vulkan | Parche `0001`, de fábrica | PPSSPP abre con Vulkan |
| **Vulkan conserva los colores de la pantalla** (general, si hay Vulkan) | Mesa borra la gama y el color al tomar la pantalla, y el juego pierde el ajuste del jugador | No se aplica | Parche `0002`, de fábrica | Cambiar el color en Ajustes y abrir un juego en Vulkan: el ajuste sigue |
| **Un juego atrasado no espera a la pantalla** (general). Es de RetroArch, no del controlador | La espera quita más tiempo a un juego que ya va lento. Escena pesada en la R36S: 75 → 90% (M) | Parche `0036` de RetroArch, de fábrica | El mismo | `driver_ab.py` en una escena por debajo del 100%; un juego a la velocidad correcta mantiene el ritmo |
| **En SDL, quien espera a la pantalla es la CPU, no la GPU** (general, para un juego limitado por la GPU) | En el modo normal de SDL, la GPU espera el cambio de cuadro antes de empezar el siguiente. Saturn: 86 → 100% con `SDL_KMSDRM_ATOMIC=0` (M) | No medido: Saturn usa un core de RetroArch, sin SDL | Activado solo en Saturn; falta medir en un port pesado | Medir con y sin la variable, en un juego limitado por la GPU |
| **Cuadro 2D escrito directamente en la memoria de la GPU** (de esta GPU) | Evita una copia por cuadro. Mega Drive: reloj medio de 970 → 918 MHz (M) | De fábrica desde 2026-12-30. Saturn, escena pesada: 82 → 90% de la velocidad, junto con la imagen repetida que no se reenvía (M) | De fábrica (`LUME_FRAME_DMABUF=1`) | `tuning_ab.py` con un plan como `frame-upload-r36s` |

### Lo que SDL necesita del controlador

| Necesita | Por qué importa | Cómo comprobarlo |
|---|---|---|
| Pantalla por KMS/DRM, con GBM y EGL (general) | La consola no tiene servidor de ventanas: sin esto, ni el launcher abre | El launcher aparece y abre un juego |
| Los nombres `libEGL.so.1` y `libGLESv2.so.2` (general) | Algunos programas piden el nombre sin número, que Alpine no trae; Lume indica el correcto en una variable (`SDL_VIDEO_EGL_DRIVER`, `SDL_VIDEO_GL_DRIVER`) | El programa abre sin error de biblioteca |
| Los mismos parches en la base glibc de los ports (general) | Los ports usan otra copia del controlador, que no recibe los parches sola | La misma lista de parches que `aports/mesa`, y un port abierto en la consola |

### Shaders

| Mecánica | Por qué importa | GA36 y R36S | Cómo comprobarla en un controlador nuevo |
|---|---|---|---|
| **Caché guardada en la tarjeta**, con copia en RAM durante el juego (general) | Sin ella, los juegos compilan todo de nuevo cada vez que se enciende la consola. N64 en la GA36: 50% más trabajo de dibujo terminado en los primeros 10 s; el tiempo hasta el primer cuadro no cambió (M) | De fábrica en las dos, hasta 16 MB | `tests/device/shader_cache_ttff.py`; la segunda vez que se abre el juego, el archivo de la caché no crece |
| **Compilar antes de jugar** | Evitaría pausas en la primera partida | **Rechazada en las dos:** sin ganancia (M). En `panfrost`, parte de los shaders solo nace al momento de dibujar | `lume gpu precompile`; solo entra si la primera partida mejora |

### Reloj y lo que informa el kernel

| Mecánica | Por qué importa | GA36 | R36S | Cómo comprobarla en un controlador nuevo |
|---|---|---|---|---|
| **El reloj no cambia con la GPU apagada** (de esta GPU; probar en toda placa) | En la R36S, cambiar el reloj con la GPU dormida hizo fallar 36 de 36 reactivaciones, y el kernel se caía (M) | No probado | Parche de kernel `0038` | `tests/device/gpu_wake.py`. **Cuidado: en un kernel con el defecto, esta prueba tumba la consola.** Solo con alguien cerca y ningún juego abierto |
| **Sin piso de reloj en la GPU** (decisión del proyecto) | En la R36S, un piso de 480 MHz colgó la GPU dos veces (M). Ella llega sola al máximo | Sin piso | Sin piso; techo de 480 MHz, o 520 con overclock | 30 minutos de un juego pesado sin colgarse |
| **Uso de la GPU y memoria por programa** (general) | La barra de estado y nuestras medidas dependen de esto | Parche de kernel `0035` | El kernel ya lo informa | Las líneas `drm-engine-*` aparecen en el `fdinfo` del juego |
| **Conteo de los cuadros entregados** (general) | Mide cuadros por segundo en cualquier programa | Parche de kernel `0036` | El mismo | `drm-page-flips` sube durante el juego |

## Paso a paso para una consola nueva

1. **Medir sin ningún parche**, con el Mesa de Alpine estable y por lo menos cuatro juegos (liviano, pesado, 2D y 3D): velocidad, tiempo de cada hilo por cuadro, memoria, reloj y temperatura.
2. **Grabar la base de conformidad** antes de cambiar el controlador. La consola nueva tiene que entrar primero en `src/lume_tool/gpu_conformance.py`.

   ```sh
   uv run lume gpu conformance install --board <consola>
   uv run lume gpu conformance run --board <consola> --label base
   ```

3. **Comprobar cada fila de las tablas** y anotar: ya lo tiene, hay que portarlo, o no se aplica, con el motivo.
4. **Portar un parche por vez.** Primero el motivo medido, después el parche y la comparación alternada (actual, nuevo, nuevo, actual). El controlador de prueba se monta encima del instalado y sale al final.

   ```sh
   uv run python tests/device/driver_ab.py --console <consola> --tools <carpeta> --watch \
     --systems n64:3 --from-frame 1500 --to-frame 2100 --runs A,B,B,A \
     --lib A=image --lib B=<controlador nuevo> --env B:mesa_glthread=true --shots <carpeta>
   ```

   Los programas de `--tools` están en `tools/gpu-driver-ab/` y se compilan para la consola.
5. **Pasar por todos los controles:**
   - ganancia mayor que la diferencia entre dos rondas iguales, y ningún otro juego peor;
   - **imagen idéntica, punto por punto**, en el mismo cuadro. Si dos rondas del controlador actual ya salen distintas, usar otro cuadro u otro juego;
   - ningún retraso más en los controles (`--delay`);
   - conformidad: `uv run lume gpu conformance compare --board <consola> base <nuevo>`, sin ninguna prueba que pasaba y ahora falla;
   - 30 minutos seguidos con cinco juegos (`tests/device/driver_soak.py`): sin colgarse, sin avisos del kernel, con la memoria estable, el menú y los estados guardados funcionando.
6. **Registrar** en `docs/tuning/<consola>.md`, también lo rechazado, y recompilar la base glibc de los ports con la misma serie.

> **Lo que todavía falta en las consolas de hoy:** en la GA36, los parches `0004` y `0005` pasaron la comparación de conformidad el 2026-12-30: 17.160 pruebas de OpenGL ES 2.0, y ninguna empeoró. 505 fallan igual con y sin los parches, y Mesa ya conoce 504 de ellas: 458 son de sumar o restar en la máscara de stencil grabando solo parte de los bits, lo que puede afectar a algún juego de PSP. En la R36S, el `0003` y el `0006` pasaron el 2026-12-30: 24.787 pruebas de OpenGL ES de los grupos que tocan, sin ninguna diferencia. Quedaron fuera 2.764 pruebas de textura de GLES 3.0 (filtro, repetición y unidades), por tiempo, y 64 de búferes enormes, que no caben en la memoria de la consola. El Vulkan de la R36S solo tiene la base, con una prueba de cada cien.

## Lo que no funcionó

Para que nadie lo repita sin un motivo nuevo:

| Idea | Dónde | Resultado |
|---|---|---|
| Declarar seguro el segundo hilo sin cambiar el controlador | `panfrost`, en el PC | 24 avisos del detector de carreras: el mapeo tiene que cambiar junto |
| Cambiar una textura ocupada por otra, sin esperar a la GPU | GA36 | Sin ganancia: la espera no apareció en los juegos medidos |
| Preguntar menos al kernel si un bloque está libre | GA36 | Sin ganancia: casi toda la espera es por trabajo que la GPU todavía no terminó |
| Sacar el emulador del núcleo 0 | R36S | Sin ganancia |
| Funciones de memoria en NEON en lugar de las de musl | GA36 | Algunas mucho más rápidas por separado; ninguna ganancia en los juegos |
| Juntar varios dibujos en uno | GA36, PSP | No se hizo: solo el 2,6% de los dibujos seguidos llega sin cambios |
| Juntar la salida de vértices de varios dibujos | GA36, PSP | No se hizo: solo compensaría con unos 600 dibujos por cuadro o más (estimación) |
| N64 en Vulkan (parallel-RDP) | R36S | 368 fallos de la GPU y 9,6 cuadros por segundo |
| Apagar la compresión de imagen de la GPU (AFBC) en el cuadro 2D | R36S | Peor que el cuadro escrito directamente |

## Regla de los parches

Los parches `lume-gpu` escritos por IA llevan `Generated-by: LLM` y quedan **solo en Lume**. Los autores de Panfrost piden que no haya código de IA en esa parte de Mesa: nunca enviarlos al proyecto original.

**Toda mejora nueva de controlador que entre en Lume recibe su fila en esta página, en el mismo commit.**

Volver a [Desarrollo](es-Desarrollo).
