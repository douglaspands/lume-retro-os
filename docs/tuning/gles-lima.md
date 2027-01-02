# "OpenGL ES 2.5" no GA36: o que o driver lima já faz e o que falta

Estudo de 2026-12-31 (change `gpu-driver-tuning`), só no PC. Mesa 26.3.1, Mali-400. Do estudo saiu um patch,
`lume-gpu-0008` (item 1, aprovado pelo usuário em 2026-12-31): o lima deixa de anunciar a textura de sombra.

**Resposta curta: ele já existe quase todo.** O lima anuncia ES 2.0 mais 73 extensões, e entre elas está a maior parte do
que se queria do ES 3: mapear buffer por faixa, cercas, descarte, texture storage, envio parcial, multisample direto e
programas guardados. Nenhum item que falta tem ganho medido. Sobra um candidato, o 3, que pede uma contagem antes do código.

## Como a lista foi tirada

`tools/gpu-driver-ab/gl_features.c` imprime as extensões, os limites e os formatos, e testa shaders curtos. Rodou no PC
com o driver verdadeiro e a GPU simulada do Mesa, que não desenha: a lista vale, mas imagem e velocidade não. No GA36
falta confirmar. O programa já está compilado; é só RAM, sem tela e sem tocar em jogo:

```
scp cache/tmp/gpu-driver/es25/gl_features-armv7 root@10.55.8.213:/run/gl_features
ssh root@10.55.8.213 '/run/gl_features ; rm /run/gl_features'
```

## Tabela

Classes: **tem** = anunciado e feito de verdade; **driver** = a GPU faz, falta código; **barato** = dá para imitar sem
custo por ponto; **fora** = só com o processador, ou a GPU não faz.

| Recurso | Hoje no lima | Quem procura e o que faz sem ele | Classe |
|---|---|---|---|
| Mapear buffer por faixa, sem espera | anunciado; a opção "sem espera" funciona | PPSSPP, SDL e LÖVE usam `glBufferSubData`. Se a escrita é parcial e a GPU ainda usa o buffer, o driver envia o trabalho e **espera** (`lima_transfer_map`) | tem; a espera é **driver** |
| Buffer sempre mapeado (`EXT_buffer_storage`) | não; o Mesa só o anuncia com ES 3.1 | PPSSPP (`GLMemory.cpp`): segue no `glBufferSubData` | driver, sem uso |
| Cercas de sincronismo | sim, no EGL e no GL (`APPLE_sync`) | RetroArch (`gl_capabilities.c`) só as aceita com ES 3 | tem |
| Descartar o framebuffer | sim, e poupa a gravação do bloco (`lima_invalidate_resource`) | LÖVE chama; **o PPSSPP nunca chama**, só procura a função (`GLFeatures.cpp`) | tem |
| Texture storage, envio parcial de textura | sim; o envio parcial espera a GPU e arruma os blocos no processador | Glide64, SDL, LÖVE, RetroArch | tem |
| Multisample direto na textura | sim, 4 amostras, resolvido dentro do bloco | nenhum dos nossos usa de fábrica | tem |
| Programas compilados guardados | sim, 1 formato | cache do próprio Mesa | tem |
| Vertex array, mínimo e máximo na mistura, segunda cor de mistura | sim | PPSSPP usa os dois últimos | tem |
| **Ler o ponto já desenhado** (`framebuffer_fetch`) | não; a instrução existe (`codegen.h`, `fb_read`), o compilador nunca a gera | PPSSPP: copiaria o framebuffer a cada desenho com mistura que a GPU não tem (dobro do alfa); contado: **nunca** | driver, sem uso |
| **Textura de sombra** (`EXT_shadow_samplers`) | era anunciada e quebrada: o compilador recusa o shader ("unsupported texture source type") e nada é desenhado. **Desde o `lume-gpu-0008`, não é anunciada** | LÖVE (`isDepthCompareSampleSupported`): avisa o jogo que não há | **barato**, se um dia fizer falta |
| Escolher o nível da textura no shader | não no ES, embora o lima o aceite | PPSSPP só o usa com ES 3 | driver, sem uso |
| Instanciamento | não | PPSSPP: só para curvas na GPU, que pedem também textura no vértice; LÖVE: avisa o jogo que não há | barato na forma de vários desenhos; sem ganho |
| Desenhar em meio float | textura sim, alvo de desenho não | LÖVE, se o jogo pedir | driver, sem uso nosso |
| Textura float de 32 bits | não | RetroArch, para shaders de tela com alvo float; PPSSPP, para curvas | fora |
| S3TC e ASTC | anunciados, mas o processador abre para 32 bits no envio; o ETC1 é da GPU | LÖVE | fora |
| Copiar pixels por buffer (`pixel_buffer_object`) | anunciado; a memória é sem cache, então ler nela é lento | RetroArch, só ao gravar vídeo | tem, sem ganho |
| Contar pontos visíveis, medir tempo na GPU | não; o driver só devolve zero | PPSSPP, só no medidor dele | fora |
| Textura no vértice, várias cores de uma vez, inteiros no shader | não | PPSSPP desliga as curvas na GPU | fora |

- **N64 (Glide64):** procura derivadas, `EXT_frag_depth` e BGRA, e acha os três. Os vértices vão da memória do programa, sem buffer.
- **Yabause no GA36:** desenha no processador; o RetroArch só mostra o quadro.
- **SDL:** só não acha o controle de sRGB, que é do ES 3.
- **Ports:** usam o Mesa da base glibc, com o mesmo driver. O código de cada port não foi lido.

## O que vale a pena, em ordem

| # | Mudança | Ganho esperado | Risco para a imagem | Tamanho | Como medir |
|---|---|---|---|---|---|
| 1 | Não anunciar a textura de sombra | nenhum em velocidade; o jogo LÖVE recebe "não há" em vez de um desenho que some | nenhum: o que muda já não aparece | 10 linhas | **feito** (abaixo) |
| 2 | Ler o ponto já desenhado, no lima, e o PPSSPP usando em ES 2 | uma cópia de tela e uma quebra de passada a menos por desenho desse tipo; zero nos jogos que não usam a mistura | médio: ordem dos desenhos e arredondamento em 565 | 200 a 300 linhas no driver e poucas no PPSSPP (estimativa) | **não fazer**: a sessão do PSP contou zero cópias em 9.899 quadros, 6 cenas de 3 jogos (`codigo-emuladores.md`) |
| 3 | Escrita em buffer sem esperar quando a faixa nunca foi escrita, ou quando dá para trocar de bloco | espera a menos; pode ser zero, porque o PPSSPP e o SDL já alternam buffers | baixo | 30 a 80 linhas (estimativa) | **antes do código**, contar no GA36: `drm_calls.py` mostra as esperas do lima e o tempo delas ("wait, not a question") |

O 1 está feito e o 2 e o 3 estão fora: o 3 foi contado no GA36 em 2026-12-31 e não há tempo a ganhar (`ga36.md`, "Esperas reais do lima"). **No PPSSPP, fora do driver:** descartar a profundidade no fim da
passada não é seguro: só no quadro seguinte se sabe que ninguém a leu (sessão do PSP, 2026-12-31).

## `lume-gpu-0008`: a prova no PC

O pacote armv7 de verdade, com a GPU simulada, contra o driver da imagem de hoje:

- **OpenGL ES:** a lista difere só em `GL_EXT_shadow_samplers` (72 no lugar de 73), e o shader de sombra é recusado com erro.
- **OpenGL de mesa:** nada difere. Tirar o recurso inteiro baixaria a versão de 2.1 para 1.3; por isso só o nome do ES sai.
- **LÖVE da imagem:** o pedido de sombra responde "Depth comparison sampling in shaders is not supported on this system";
  o resto (formatos, limites, telas, shaders) é igual, sem erro novo.
- **RetroArch, PPSSPP e SDL:** nenhum decide nada por essa extensão. O nome só aparece neles em bibliotecas de tradução.
- **Só no armv7.** O R36S e a base glibc dos ports ficam como estavam. A base tem a mesma fonte e segue anunciando,
  por decisão da coordenadora (2026-12-31): nenhum port conhecido em glibc usa sombra. O LÖVE dos
  ports é o do sistema e recebe a correção.

## O perigo de anunciar uma extensão

- **ES 3 no lugar do 2:** RetroArch, PPSSPP, SDL e LÖVE trocam de shader e de caminho. A versão continua 2.0.
- **`framebuffer_fetch`:** anunciar sozinho não muda nada, porque o PPSSPP o ignora fora do ES 3 (`thin3d_gl.cpp`). O ganho
  do item 2 depende dos dois lados.
- **Instanciamento imitado:** um jogo LÖVE passaria a usá-lo achando que é barato, e ficaria mais lento.
- **Textura float:** os shaders de tela do RetroArch passariam a pedir alvo float, com mais memória por ponto.
- **`buffer_storage`:** o PPSSPP continuaria no caminho de hoje nesta GPU, e o LÖVE só o usa no OpenGL de mesa. Sem ganho.

## O que não foi provado

- Nada foi medido no GA36: os ganhos são leitura de código.
- A instrução que lê o ponto já desenhado vem da engenharia reversa do lima. A ARM escreveu em 2014 que
  [esperava levar a extensão à Mali-400](https://community.arm.com/groups/arm-mali-graphics/blog/2014/04/01/pixel-local-storage-on-arm-mali-gpus);
  não achei a lista de um driver dela que confirme. O primeiro passo do item 2 seria um shader de teste no console.

## A lista inteira

**GL (73 antes do `lume-gpu-0008`; ele tira `EXT_shadow_samplers`):** ANGLE_pack_reverse_row_order, ANGLE_texture_compression_dxt3, ANGLE_texture_compression_dxt5, APPLE_sync, APPLE_texture_max_level, EXT_blend_func_extended, EXT_blend_minmax, EXT_clip_control, EXT_compressed_ETC1_RGB8_sub_texture, EXT_debug_label, EXT_discard_framebuffer, EXT_draw_buffers, EXT_draw_elements_base_vertex, EXT_frag_depth, EXT_map_buffer_range, EXT_multi_draw_arrays, EXT_multisampled_render_to_texture, EXT_multisampled_render_to_texture2, EXT_read_format_bgra, EXT_sRGB, EXT_separate_shader_objects, EXT_shadow_samplers, EXT_texture_border_clamp, EXT_texture_compression_dxt1, EXT_texture_compression_s3tc, EXT_texture_compression_s3tc_srgb, EXT_texture_filter_anisotropic, EXT_texture_format_BGRA8888, EXT_texture_rg, EXT_texture_storage, EXT_unpack_subimage, KHR_context_flush_control, KHR_debug, KHR_no_error, KHR_parallel_shader_compile, KHR_texture_compression_astc_ldr, KHR_texture_compression_astc_sliced_3d, MESA_bgra, MESA_sampler_objects, NV_draw_buffers, NV_fbo_color_attachments, NV_generate_mipmap_sRGB, NV_pack_subimage, NV_pixel_buffer_object, NV_read_buffer, NV_read_depth, NV_read_depth_stencil, NV_read_stencil, NV_texture_barrier, OES_EGL_image, OES_EGL_image_external, OES_EGL_sync, OES_compressed_ETC1_RGB8_texture, OES_depth24, OES_depth_texture, OES_draw_elements_base_vertex, OES_element_index_uint, OES_fbo_render_mipmap, OES_get_program_binary, OES_mapbuffer, OES_packed_depth_stencil, OES_required_internalformat, OES_rgb8_rgba8, OES_standard_derivatives, OES_stencil8, OES_surfaceless_context, OES_texture_3D, OES_texture_border_clamp, OES_texture_half_float, OES_texture_half_float_linear, OES_texture_npot, OES_vertex_array_object, OES_vertex_half_float.

**EGL (29):** ANDROID_blob_cache, ANDROID_native_fence_sync, EXT_config_select_group, EXT_image_dma_buf_import, EXT_image_dma_buf_import_modifiers, EXT_pixel_format_float, EXT_surface_compression, KHR_cl_event2, KHR_config_attribs, KHR_context_flush_control, KHR_create_context, KHR_create_context_no_error, KHR_fence_sync, KHR_get_all_proc_addresses, KHR_gl_colorspace, KHR_gl_renderbuffer_image, KHR_gl_texture_2D_image, KHR_gl_texture_3D_image, KHR_gl_texture_cubemap_image, KHR_image_base, KHR_no_config_context, KHR_partial_update, KHR_reusable_sync, KHR_surfaceless_context, KHR_wait_sync, MESA_configless_context, MESA_gl_interop, MESA_query_driver, MESA_x11_native_visual_id.

**Limites:** textura de 4096; 16 texturas no ponto e nenhuma no vértice; 16 atributos; 8 variáveis entre vértice e ponto;
296 constantes no vértice e 2048 no ponto; 4 amostras; 1 cor por passada; 1 formato de programa guardado. Um contexto ES 3 é
recusado.

**Formatos que também servem de alvo de desenho:** 8888, BGRA 8888, 565, 5551, 4444 e um canal. Só como textura: luminância,
meio float, profundidade 16 e 24 com stencil. Recusados: BGRA 1555 e float de 32 bits.
