/* lume-launcher · módulo de idiomas: inglês, espanhol e português do Brasil.
   Regras: os 3 dicionários têm EXATAMENTE as mesmas chaves (tools/check-i18n.js confere), e os textos são curtos,
   porque a tela de 3,5" tem pouca largura (o espanhol e o inglês costumam ser mais longos que o português).
   No app real: um arquivo de texto por idioma (ex.: i18n/pt-BR.toml), carregado na hora. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const dict = {
    'pt-BR': {
      /* launcher-adjustments 5.1: loading screens (carregamento.html) */
      ld_b1: 'Iniciando o sistema', ld_b2: 'Montando o cartão', ld_b3: 'Iniciando os serviços', ld_b4: 'Abrindo o launcher',
      ld_l1: 'Abrindo o emulador', ld_l2: 'Carregando o jogo', ld_l3: 'Iniciando o jogo', ld_lread: 'Lendo o jogo',
      ld_e1: 'Salvando o jogo', ld_e2: 'Gravando no cartão', ld_e3: 'Voltando ao launcher',
      ld_p1: 'Fechando os apps', ld_p3: 'Desmontando o cartão',
      ld_tfsck: 'Verificando o cartão', ld_ttrim: 'Otimizando o cartão', ld_tindex: 'Atualizando as listas', ld_tpush: 'Recebendo uma atualização', ld_tmigrate: 'Atualizando as configurações',
      ld_pu1: 'Recebendo os arquivos', ld_pu2: 'Conferindo os arquivos', ld_pu3: 'Instalando',
      ld_part: 'Partição', ld_folder: 'Pasta', ld_step: 'Etapa', ld_of: 'de', ld_wait: 'Aguarde…', ld_keepon: 'Não desligue o aparelho.',
      ld_game: 'Jogo de exemplo', ld_sys: 'Console de exemplo',
      /* launcher-adjustments 11.1: boot splash hint and the launcher placeholder (carregamento.html) */
      ld_r2: 'console', ld_dock: 'Launcher (Dock)',
      fav:'Favoritos', set: 'Configurações', setsub: 'Ajustes do aparelho', games: 'jogos', game: 'jogo', files: 'Arquivos', shots: 'Capturas', imgs: 'imagens',
      sel: 'Selecionar', back: 'Voltar', move: 'Navegar', view: 'Ver', openf: 'Abrir', up: 'Subir', adj: '◀ ▶ para ajustar', open: 'A para abrir',
      play: 'Iniciar', state: 'Iniciar de um save state', nosave: 'sem saves', favAdd: 'Incluir em favoritos', favDel: 'Remover dos favoritos',
      emu: 'Emulador', aspect: 'Aspecto', coreAspect: 'Do core', shader: 'Shader',
      search: 'Buscar', noresults: 'Nenhum jogo encontrado.', keySpace: 'Espaço', keyClear: 'Limpar',
      console: 'Console', consoleOpts: 'Opções do console', clearGames: 'Limpar opções dos jogos', cleared: 'Opções dos jogos limpas', inherit: 'Padrão', otherCore: 'em outro core',
      sh_none: 'Nenhum', sh_scanlines: 'Scanlines', sh_crt: 'CRT', sh_lcd: 'LCD', sh_sharp: 'Pixel nítido',
      lowbatt: 'Bateria fraca',
      added: 'Adicionado aos favoritos', removed: 'Removido dos favoritos', nofavs: 'Nenhum favorito ainda.\nUse “Incluir em favoritos” no menu de um jogo.',
      slot: 'Slot', auto: 'Auto', launching: 'Iniciando', launchNote: '(simulado) runner → emulador → volta ao launcher ao fechar',
      noshots: 'Nenhuma captura ainda.', emptyDir: 'Pasta vazia', items: 'itens', unsup: 'Só abre imagens e arquivos .txt',
      badimg: 'Não foi possível abrir esta imagem', toobig: 'Arquivo grande demais para abrir (acima de 256 KB).',
      lite: 'Tela', liteMode: 'Modo leve', on: 'Ligado', off: 'Desligado', liteNote: 'Sem animações nem transparência, para aparelhos fracos.',
      wifi: 'Wi-Fi', bt: 'Bluetooth', lang: 'Idioma', theme: 'Tema', vol: 'Volume', bri: 'Brilho', system: 'Sistema', power: 'Desligar o aparelho',
      'th_material-escuro': 'Escuro', 'th_material-claro': 'Claro', 'th_lume-marcas': 'Lume Marcas',
      connected: 'Conectado', disconnected: 'Desconectado', adapter: 'Adaptador USB', conn: 'Conectado a', disc: 'Desconectado de', netq: 'Redes próximas', devq: 'Dispositivos',
      model: 'Modelo', cpu: 'CPU', mem: 'Memória', lmem: 'Launcher (RSS)', storage: 'Cartão SD', simNote: 'Valores simulados.',
      powerAsk: 'O aparelho será desligado.', yes: 'Desligar', no: 'Cancelar', off1: 'Desligando…', off2: '(simulado) pressione qualquer tecla para ligar',
      card: 'Cartão', sleep: 'Suspender', sysMenu: 'Menu do sistema', reboot: 'Reiniciar', rebootTitle: 'Reiniciar o aparelho', rebootAsk: 'O aparelho será reiniciado.', reboot1: 'Reiniciando…', menuHint: 'Menu', hintTap: '(toque): Menu do sistema', hintBri: ': Brilho', gamesRow: 'Games', refresh: 'Atualizar listas', refreshed: 'Listas atualizadas', sleep1: 'Suspenso', sleep2: '(simulado) pressione qualquer tecla para acordar',
      free: 'Espaço livre', lastTrim: 'Última otimização', lastCheck: 'Última verificação', bootN: 'boot', never: 'nunca',
      trimNow: 'Otimizar agora', freed: 'liberados', trimFail: 'Cartão sem suporte',
      optimizeAsk: 'O console reinicia e otimiza o cartão antes de abrir os jogos.', optimizeYes: 'Reiniciar e otimizar',
      spare: 'Sem uso no fim do cartão', spareNote: 'Para os jogos usarem esse espaço: no PC, copie a pasta ROMS, regrave o cartão com o Lume e devolva a pasta.',
      reported: 'Falha registrada',
      resetLearn: 'Recomeçar o aprendizado', resetAsk: 'O limite deste aparelho será apagado.', yesNo: 'Sim', resetDone: 'Aprendizado recomeçado',
      clock: 'Mostrar relógio', settime: 'Acertar a hora', clockNever: 'A hora ainda não foi acertada: o relógio só aparece depois de acertar.',
      fDate: 'Data', fTime: 'Hora', fY: 'Ano', fMo: 'Mês', fD: 'Dia', fH: 'Hora', fMi: 'Min', timeNote: '▲▼ mudam o valor, ◀▶ trocam de campo, L1/R1 saltam.', chg: 'Alterar', fld: 'Campo', apply: 'Acertar', timeDone: 'Hora acertada',
      adv: 'Modo avançado', advOffNote: 'Durante o jogo, o menu do RetroArch fica no Menu rápido.', advOnNote: 'Menu completo do RetroArch durante o jogo.', advAsk: 'Ligar o modo avançado?', advW1: 'Menu completo do RetroArch durante o jogo, não só o Menu rápido.', advW2: 'Uma mudança errada no RetroArch afeta todos os jogos.', advW3: 'Vale a partir do próximo jogo.', advMore: 'Também libera (a decidir):', advX_ra: 'RetroArch nas Configurações', advX_lang: 'Idioma no RetroArch', advX_notif: 'Avisos do RetroArch', advX_ssh: 'SSH pela Wi-Fi', advX_power: 'CPU por jogo', advOnBtn: 'Ligar', advOffBtn: 'Desligar', advOffAsk: 'Desligar o modo avançado?', advOffW: 'O menu do RetroArch volta a ficar no Menu rápido.', advOnDone: 'Avançado: Ligado', advOffDone: 'Avançado: Desligado', energy: 'Energia', bprot: 'Proteção da bateria', blevel: 'Parar a carga em', bcrit: 'Desligar com bateria crítica', bprotNote: 'A carga para no nível escolhido com o console ligado, e o carregador para um pouco antes do cheio com ele desligado. Desligada, carrega até 100%.', bcritNote: 'Desligado: o console segue até a bateria cortar, e o aviso de bateria baixa continua.', oclock: 'Overclock', ocNote: 'Mais desempenho nos jogos, mais calor e menos bateria.', th_lume: 'Lume',
      wSaved: 'Redes salvas', wScan: 'Procurar redes', wScanning: 'Procurando…', wConnecting: 'Conectando…', wOffNote: 'O Wi-Fi está desligado.',
      wNoAd: 'Nenhum adaptador Wi-Fi', wNoAdNote: 'Conecte um adaptador USB de Wi-Fi: o painel aparece sozinho.', wOut: 'fora de alcance', wNone: 'Nenhuma rede encontrada.',
      wConnect: 'Conectar', wDisconnect: 'Desconectar', wForget: 'Esquecer', wForgetQ: 'Esquecer a rede', wForgetAsk: 'A senha salva será apagada.', wForgot: 'Rede esquecida',
      wWrong: 'Senha incorreta', wWrongAsk: 'Não foi possível conectar a', wRetry: 'Tentar de novo', wPass: 'Senha de', wMin: 'mín. 8',
      wType: 'Digitar', wDel: 'Apagar', wSavedTag: 'Rede salva', wOpenNet: 'aberta', wSecured: 'protegida'
    },
    'en': {
      /* launcher-adjustments 5.1: loading screens (carregamento.html) */
      ld_b1: 'Starting the system', ld_b2: 'Mounting the card', ld_b3: 'Starting services', ld_b4: 'Opening the launcher',
      ld_l1: 'Opening the emulator', ld_l2: 'Loading the game', ld_l3: 'Starting the game', ld_lread: 'Reading the game',
      ld_e1: 'Saving the game', ld_e2: 'Writing to the card', ld_e3: 'Back to the launcher',
      ld_p1: 'Closing apps', ld_p3: 'Unmounting the card',
      ld_tfsck: 'Checking the card', ld_ttrim: 'Optimizing the card', ld_tindex: 'Refreshing the lists', ld_tpush: 'Receiving an update', ld_tmigrate: 'Updating settings',
      ld_pu1: 'Receiving files', ld_pu2: 'Verifying files', ld_pu3: 'Installing',
      ld_part: 'Partition', ld_folder: 'Folder', ld_step: 'Step', ld_of: 'of', ld_wait: 'Please wait…', ld_keepon: 'Do not turn off the device.',
      ld_game: 'Sample game', ld_sys: 'Sample console',
      /* launcher-adjustments 11.1: boot splash hint and the launcher placeholder (carregamento.html) */
      ld_r2: 'console', ld_dock: 'Launcher (Dock)',
      fav:'Favorites', set: 'Settings', setsub: 'Device settings', games: 'games', game: 'game', files: 'Files', shots: 'Screenshots', imgs: 'images',
      sel: 'Select', back: 'Back', move: 'Move', view: 'View', openf: 'Open', up: 'Up', adj: '◀ ▶ to adjust', open: 'A to open',
      play: 'Start', state: 'Start from save state', nosave: 'no saves', favAdd: 'Add to favorites', favDel: 'Remove from favorites',
      emu: 'Emulator', aspect: 'Aspect', coreAspect: 'Core', shader: 'Shader',
      search: 'Search', noresults: 'No games found.', keySpace: 'Space', keyClear: 'Clear',
      console: 'Console', consoleOpts: 'Console options', clearGames: 'Clear game options', cleared: 'Game options cleared', inherit: 'Default', otherCore: 'in another core',
      sh_none: 'None', sh_scanlines: 'Scanlines', sh_crt: 'CRT', sh_lcd: 'LCD', sh_sharp: 'Sharp pixels',
      lowbatt: 'Low battery',
      added: 'Added to favorites', removed: 'Removed from favorites', nofavs: 'No favorites yet.\nUse “Add to favorites” in a game’s menu.',
      slot: 'Slot', auto: 'Auto', launching: 'Starting', launchNote: '(simulated) runner → emulator → back to launcher on exit',
      noshots: 'No screenshots yet.', emptyDir: 'Empty folder', items: 'items', unsup: 'Only images and .txt files open',
      badimg: 'This image could not be opened', toobig: 'File too large to open (over 256 KB).',
      lite: 'Display', liteMode: 'Light mode', on: 'On', off: 'Off', liteNote: 'No animations or transparency, for low-end devices.',
      wifi: 'Wi-Fi', bt: 'Bluetooth', lang: 'Language', theme: 'Theme', vol: 'Volume', bri: 'Brightness', system: 'System', power: 'Power off',
      'th_material-escuro': 'Dark', 'th_material-claro': 'Light', 'th_lume-marcas': 'Lume Brands',
      connected: 'Connected', disconnected: 'Disconnected', adapter: 'USB adapter', conn: 'Connected to', disc: 'Disconnected from', netq: 'Nearby networks', devq: 'Devices',
      model: 'Model', cpu: 'CPU', mem: 'Memory', lmem: 'Launcher (RSS)', storage: 'SD card', simNote: 'Simulated values.',
      powerAsk: 'The device will be turned off.', yes: 'Power off', no: 'Cancel', off1: 'Shutting down…', off2: '(simulated) press any key to power on',
      card: 'Card', sleep: 'Suspend', sysMenu: 'System menu', reboot: 'Restart', rebootTitle: 'Restart the device', rebootAsk: 'The device will restart.', reboot1: 'Restarting…', menuHint: 'Menu', hintTap: '(tap): System menu', hintBri: ': Brightness', gamesRow: 'Games', refresh: 'Refresh lists', refreshed: 'Lists refreshed', sleep1: 'Suspended', sleep2: '(simulated) press any key to wake',
      free: 'Free space', lastTrim: 'Last optimization', lastCheck: 'Last check', bootN: 'boot', never: 'never',
      trimNow: 'Optimize now', freed: 'freed', trimFail: 'Card not supported',
      optimizeAsk: 'The console restarts and optimizes the card before opening the games.', optimizeYes: 'Restart and optimize',
      spare: 'Unused at the end of the card', spareNote: 'For the games to use this space: on a PC, copy the ROMS folder, write the card again with Lume and copy the folder back.',
      reported: 'Failure logged',
      resetLearn: 'Restart learning', resetAsk: 'This device’s limit will be erased.', yesNo: 'Yes', resetDone: 'Learning restarted',
      clock: 'Show clock', settime: 'Set the time', clockNever: 'The time has not been set yet: the clock appears only after it is set.',
      fDate: 'Date', fTime: 'Time', fY: 'Year', fMo: 'Month', fD: 'Day', fH: 'Hour', fMi: 'Min', timeNote: '▲▼ change the value, ◀▶ switch field, L1/R1 jump.', chg: 'Change', fld: 'Field', apply: 'Set time', timeDone: 'Time set',
      adv: 'Advanced mode', advOffNote: 'During a game, the RetroArch menu stays on the Quick Menu.', advOnNote: 'Full RetroArch menu during a game.', advAsk: 'Turn on advanced mode?', advW1: 'Full RetroArch menu during a game, not only the Quick Menu.', advW2: 'A wrong change in RetroArch affects every game.', advW3: 'Takes effect from the next game.', advMore: 'Also unlocks (to be decided):', advX_ra: 'RetroArch in Settings', advX_lang: 'RetroArch language', advX_notif: 'RetroArch notifications', advX_ssh: 'SSH over Wi-Fi', advX_power: 'CPU per game', advOnBtn: 'Turn on', advOffBtn: 'Turn off', advOffAsk: 'Turn off advanced mode?', advOffW: 'The RetroArch menu goes back to the Quick Menu only.', advOnDone: 'Advanced: On', advOffDone: 'Advanced: Off', energy: 'Energy', bprot: 'Battery protection', blevel: 'Stop charging at', bcrit: 'Power off at critical battery', bprotNote: 'Charging stops at the chosen level while the console is on, and the charger stops a little before full when it is off. Off: charges to 100%.', bcritNote: 'Off: the console runs until the battery cuts it, and the low battery warning still shows.', oclock: 'Overclock', ocNote: 'More performance in games, more heat and less battery.',th_lume: 'Lume',
      wSaved: 'Saved networks', wScan: 'Scan for networks', wScanning: 'Scanning…', wConnecting: 'Connecting…', wOffNote: 'Wi-Fi is off.',
      wNoAd: 'No Wi-Fi adapter', wNoAdNote: 'Plug in a USB Wi-Fi adapter: the panel appears on its own.', wOut: 'out of range', wNone: 'No networks found.',
      wConnect: 'Connect', wDisconnect: 'Disconnect', wForget: 'Forget', wForgetQ: 'Forget network', wForgetAsk: 'The saved password will be erased.', wForgot: 'Network forgotten',
      wWrong: 'Wrong password', wWrongAsk: 'Could not connect to', wRetry: 'Try again', wPass: 'Password for', wMin: 'min. 8',
      wType: 'Type', wDel: 'Delete', wSavedTag: 'Saved network', wOpenNet: 'open', wSecured: 'secured'
    },
    'es': {
      /* launcher-adjustments 5.1: loading screens (carregamento.html) */
      ld_b1: 'Iniciando el sistema', ld_b2: 'Montando la tarjeta', ld_b3: 'Iniciando los servicios', ld_b4: 'Abriendo el launcher',
      ld_l1: 'Abriendo el emulador', ld_l2: 'Cargando el juego', ld_l3: 'Iniciando el juego', ld_lread: 'Leyendo el juego',
      ld_e1: 'Guardando el juego', ld_e2: 'Escribiendo en la tarjeta', ld_e3: 'Volviendo al launcher',
      ld_p1: 'Cerrando las apps', ld_p3: 'Desmontando la tarjeta',
      ld_tfsck: 'Verificando la tarjeta', ld_ttrim: 'Optimizando la tarjeta', ld_tindex: 'Actualizando las listas', ld_tpush: 'Recibiendo una actualización', ld_tmigrate: 'Actualizando los ajustes',
      ld_pu1: 'Recibiendo los archivos', ld_pu2: 'Comprobando los archivos', ld_pu3: 'Instalando',
      ld_part: 'Partición', ld_folder: 'Carpeta', ld_step: 'Paso', ld_of: 'de', ld_wait: 'Espera…', ld_keepon: 'No apagues el equipo.',
      ld_game: 'Juego de ejemplo', ld_sys: 'Consola de ejemplo',
      /* launcher-adjustments 11.1: boot splash hint and the launcher placeholder (carregamento.html) */
      ld_r2: 'consola', ld_dock: 'Launcher (Dock)',
      fav:'Favoritos', set: 'Ajustes', setsub: 'Ajustes del equipo', games: 'juegos', game: 'juego', files: 'Archivos', shots: 'Capturas', imgs: 'imágenes',
      sel: 'Seleccionar', back: 'Volver', move: 'Navegar', view: 'Ver', openf: 'Abrir', up: 'Subir', adj: '◀ ▶ para ajustar', open: 'A para abrir',
      play: 'Iniciar', state: 'Iniciar desde save state', nosave: 'sin saves', favAdd: 'Añadir a favoritos', favDel: 'Quitar de favoritos',
      emu: 'Emulador', aspect: 'Aspecto', coreAspect: 'Del core', shader: 'Shader',
      search: 'Buscar', noresults: 'Ningún juego encontrado.', keySpace: 'Espacio', keyClear: 'Borrar',
      console: 'Consola', consoleOpts: 'Opciones de la consola', clearGames: 'Borrar opciones de juegos', cleared: 'Opciones de juegos borradas', inherit: 'Predet.', otherCore: 'en otro core',
      sh_none: 'Ninguno', sh_scanlines: 'Scanlines', sh_crt: 'CRT', sh_lcd: 'LCD', sh_sharp: 'Píxel nítido',
      lowbatt: 'Batería baja',
      added: 'Añadido a favoritos', removed: 'Quitado de favoritos', nofavs: 'Aún no hay favoritos.\nUsa “Añadir a favoritos” en el menú de un juego.',
      slot: 'Slot', auto: 'Auto', launching: 'Iniciando', launchNote: '(simulado) runner → emulador → vuelve al launcher al cerrar',
      noshots: 'Aún no hay capturas.', emptyDir: 'Carpeta vacía', items: 'elementos', unsup: 'Solo abre imágenes y archivos .txt',
      badimg: 'No se pudo abrir esta imagen', toobig: 'Archivo demasiado grande para abrir (más de 256 KB).',
      lite: 'Pantalla', liteMode: 'Modo ligero', on: 'Activado', off: 'Desactivado', liteNote: 'Sin animaciones ni transparencia, para equipos lentos.',
      wifi: 'Wi-Fi', bt: 'Bluetooth', lang: 'Idioma', theme: 'Tema', vol: 'Volumen', bri: 'Brillo', system: 'Sistema', power: 'Apagar el equipo',
      'th_material-escuro': 'Oscuro', 'th_material-claro': 'Claro', 'th_lume-marcas': 'Lume Marcas',
      connected: 'Conectado', disconnected: 'Desconectado', adapter: 'Adaptador USB', conn: 'Conectado a', disc: 'Desconectado de', netq: 'Redes cercanas', devq: 'Dispositivos',
      model: 'Modelo', cpu: 'CPU', mem: 'Memoria', lmem: 'Launcher (RSS)', storage: 'Tarjeta SD', simNote: 'Valores simulados.',
      powerAsk: 'El equipo se apagará.', yes: 'Apagar', no: 'Cancelar', off1: 'Apagando…', off2: '(simulado) pulsa cualquier tecla para encender',
      card: 'Tarjeta', sleep: 'Suspender', sysMenu: 'Menú del sistema', reboot: 'Reiniciar', rebootTitle: 'Reiniciar el equipo', rebootAsk: 'El equipo se reiniciará.', reboot1: 'Reiniciando…', menuHint: 'Menú', hintTap: '(toque): Menú del sistema', hintBri: ': Brillo', gamesRow: 'Games', refresh: 'Actualizar listas', refreshed: 'Listas actualizadas', sleep1: 'Suspendido', sleep2: '(simulado) pulsa cualquier tecla para despertar',
      free: 'Espacio libre', lastTrim: 'Última optimización', lastCheck: 'Última verificación', bootN: 'arranque', never: 'nunca',
      trimNow: 'Optimizar ahora', freed: 'liberados', trimFail: 'Tarjeta no compatible',
      optimizeAsk: 'La consola se reinicia y optimiza la tarjeta antes de abrir los juegos.', optimizeYes: 'Reiniciar y optimizar',
      spare: 'Sin uso al final de la tarjeta', spareNote: 'Para que los juegos usen este espacio: en un PC, copia la carpeta ROMS, graba de nuevo la tarjeta con Lume y devuelve la carpeta.',
      reported: 'Fallo registrado',
      resetLearn: 'Reiniciar el aprendizaje', resetAsk: 'Se borrará el límite de este equipo.', yesNo: 'Sí', resetDone: 'Aprendizaje reiniciado',
      clock: 'Mostrar reloj', settime: 'Ajustar la hora', clockNever: 'La hora aún no se ha ajustado: el reloj solo aparece después de ajustarla.',
      fDate: 'Fecha', fTime: 'Hora', fY: 'Año', fMo: 'Mes', fD: 'Día', fH: 'Hora', fMi: 'Min', timeNote: '▲▼ cambian el valor, ◀▶ cambian de campo, L1/R1 saltan.', chg: 'Cambiar', fld: 'Campo', apply: 'Ajustar', timeDone: 'Hora ajustada',
      adv: 'Modo avanzado', advOffNote: 'Durante el juego, el menú de RetroArch se queda en el Menú rápido.', advOnNote: 'Menú completo de RetroArch durante el juego.', advAsk: '¿Activar el modo avanzado?', advW1: 'Menú completo de RetroArch durante el juego, no solo el Menú rápido.', advW2: 'Un cambio erróneo en RetroArch afecta a todos los juegos.', advW3: 'Se aplica desde el próximo juego.', advMore: 'También libera (por decidir):', advX_ra: 'RetroArch en Ajustes', advX_lang: 'Idioma de RetroArch', advX_notif: 'Avisos de RetroArch', advX_ssh: 'SSH por Wi-Fi', advX_power: 'CPU por juego', advOnBtn: 'Activar', advOffBtn: 'Desactivar', advOffAsk: '¿Desactivar el modo avanzado?', advOffW: 'El menú de RetroArch vuelve a quedarse en el Menú rápido.', advOnDone: 'Avanzado: Activado', advOffDone: 'Avanzado: Desactivado', energy: 'Energía', bprot: 'Protección de la batería', blevel: 'Detener la carga en', bcrit: 'Apagar con batería crítica', bprotNote: 'La carga se detiene en el nivel elegido con la consola encendida, y el cargador se detiene un poco antes de llenarse con ella apagada. Desactivada: carga hasta el 100%.', bcritNote: 'Desactivado: la consola sigue hasta que la batería la corta, y el aviso de batería baja se mantiene.', oclock: 'Overclock', ocNote: 'Más rendimiento en los juegos, más calor y menos batería.',th_lume: 'Lume',
      wSaved: 'Redes guardadas', wScan: 'Buscar redes', wScanning: 'Buscando…', wConnecting: 'Conectando…', wOffNote: 'El Wi-Fi está desactivado.',
      wNoAd: 'Ningún adaptador Wi-Fi', wNoAdNote: 'Conecta un adaptador USB de Wi-Fi: el panel aparece solo.', wOut: 'fuera de alcance', wNone: 'No se encontraron redes.',
      wConnect: 'Conectar', wDisconnect: 'Desconectar', wForget: 'Olvidar', wForgetQ: 'Olvidar la red', wForgetAsk: 'Se borrará la contraseña guardada.', wForgot: 'Red olvidada',
      wWrong: 'Contraseña incorrecta', wWrongAsk: 'No se pudo conectar a', wRetry: 'Reintentar', wPass: 'Contraseña de', wMin: 'mín. 8',
      wType: 'Escribir', wDel: 'Borrar', wSavedTag: 'Red guardada', wOpenNet: 'abierta', wSecured: 'protegida'
    }
  };
  /* launcher-adjustments 7.1 · Bluetooth panel (src/bluetooth.js); kept in one block so it merges cleanly */
  const BT = {
    'pt-BR': {
      bt_paired: 'Pareados', bt_found: 'Encontrados', bt_scan: 'Procurar aparelhos', bt_scanning: 'Procurando…', bt_wait: 'Aguardando aparelhos…', bt_none: 'Nenhum aparelho encontrado',
      bt_pairing: 'Pareando…', bt_connecting: 'Conectando…', bt_failed: 'Falhou', bt_noneConn: 'Nenhum',
      bt_audio: 'Fone de ouvido', bt_gamepad: 'Controle', bt_other: 'Outro aparelho',
      bt_connect: 'Conectar', bt_disconnect: 'Desconectar', bt_forget: 'Esquecer', bt_forgetAsk: 'Para usar de novo, será preciso parear.', bt_forgotten: 'Aparelho esquecido',
      bt_offNote: 'Ligue o Bluetooth para ver e parear aparelhos.', bt_scanNote: 'A busca dura 15 s; fones aparecem primeiro.', bt_stopNote: 'A para parar a busca.',
      bt_failNote: 'Não pareou. Deixe o aparelho em modo de pareamento e tente de novo.', bt_failToast: 'Não foi possível parear',
      bt_padNote: 'Um controle conectado vira o próximo jogador.', bt_padToast: 'Controle: próximo jogador', bt_audioNote: 'Conectado, o som vai para o fone.',
      bt_pairAudio: 'Parear fone', bt_pairPad: 'Parear controle',
      bt_pmStepAudio: 'Coloque o fone em modo de pareamento.', bt_pmStepPad: 'Coloque o controle em modo de pareamento.',
      bt_pmHowAudio: 'Em geral: segure o botão de ligar ou do Bluetooth até a luz piscar.', bt_pmHowPad: 'Em geral: segure o botão de parear até a luz piscar rápido.',
      bt_pmNone: 'Nada encontrado. Coloque em modo de pareamento e tente de novo.', bt_retry: 'Tentar de novo',
      bt_pairAudioNote: 'Pareia o primeiro fone em modo de pareamento, sem escolher na lista.', bt_pairPadNote: 'Pareia o primeiro controle em modo de pareamento, sem escolher na lista.',
      bt_reconnecting: 'Reconectando…', bt_onNote: 'Ao ligar, reconecta sozinho o último fone e os controles.',
      bt_reconnectNote: 'Reconectando sozinho. Os pareamentos ficam no cartão, mesmo depois de reiniciar.',
      bt_forgetAll: 'Esquecer todos os aparelhos', bt_forgetAllYes: 'Esquecer todos',
      bt_forgetAllAsk: 'Apaga os {n} pareamentos do console e do cartão; cada aparelho precisará ser pareado de novo.',
      bt_forgetAllNote: 'Os pareamentos ficam no cartão. Esquecer todos recomeça do zero.', bt_forgotAll: 'Todos os aparelhos esquecidos'
    },
    'en': {
      bt_paired: 'Paired', bt_found: 'Found', bt_scan: 'Search for devices', bt_scanning: 'Searching…', bt_wait: 'Waiting for devices…', bt_none: 'No devices found',
      bt_pairing: 'Pairing…', bt_connecting: 'Connecting…', bt_failed: 'Failed', bt_noneConn: 'None',
      bt_audio: 'Headphones', bt_gamepad: 'Controller', bt_other: 'Other device',
      bt_connect: 'Connect', bt_disconnect: 'Disconnect', bt_forget: 'Forget', bt_forgetAsk: 'You will need to pair it again to use it.', bt_forgotten: 'Device forgotten',
      bt_offNote: 'Turn Bluetooth on to see and pair devices.', bt_scanNote: 'The search lasts 15 s; headphones come first.', bt_stopNote: 'A to stop the search.',
      bt_failNote: 'Pairing failed. Put the device in pairing mode and try again.', bt_failToast: 'Could not pair',
      bt_padNote: 'A connected controller becomes the next player.', bt_padToast: 'Controller: next player', bt_audioNote: 'When connected, sound goes to the headphones.',
      bt_pairAudio: 'Pair headphones', bt_pairPad: 'Pair controller',
      bt_pmStepAudio: 'Put the headphones in pairing mode.', bt_pmStepPad: 'Put the controller in pairing mode.',
      bt_pmHowAudio: 'Usually: hold the power or Bluetooth button until the light blinks.', bt_pmHowPad: 'Usually: hold the pairing button until the light blinks fast.',
      bt_pmNone: 'Nothing found. Put it in pairing mode and try again.', bt_retry: 'Try again',
      bt_pairAudioNote: 'Pairs the first headphones in pairing mode, no list to pick from.', bt_pairPadNote: 'Pairs the first controller in pairing mode, no list to pick from.',
      bt_reconnecting: 'Reconnecting…', bt_onNote: 'When on, it reconnects the last headphones and the controllers.',
      bt_reconnectNote: 'Reconnecting by itself. Pairings stay on the card, even after a restart.',
      bt_forgetAll: 'Forget all devices', bt_forgetAllYes: 'Forget all',
      bt_forgetAllAsk: 'Erases the {n} pairings from the console and the card; each device will need to be paired again.',
      bt_forgetAllNote: 'Pairings stay on the card. Forget all to start over.', bt_forgotAll: 'All devices forgotten'
    },
    'es': {
      bt_paired: 'Vinculados', bt_found: 'Encontrados', bt_scan: 'Buscar dispositivos', bt_scanning: 'Buscando…', bt_wait: 'Esperando dispositivos…', bt_none: 'Ningún dispositivo encontrado',
      bt_pairing: 'Vinculando…', bt_connecting: 'Conectando…', bt_failed: 'Falló', bt_noneConn: 'Ninguno',
      bt_audio: 'Auriculares', bt_gamepad: 'Mando', bt_other: 'Otro dispositivo',
      bt_connect: 'Conectar', bt_disconnect: 'Desconectar', bt_forget: 'Olvidar', bt_forgetAsk: 'Para usarlo de nuevo habrá que vincularlo.', bt_forgotten: 'Dispositivo olvidado',
      bt_offNote: 'Activa el Bluetooth para ver y vincular dispositivos.', bt_scanNote: 'La búsqueda dura 15 s; los auriculares salen primero.', bt_stopNote: 'A para detener la búsqueda.',
      bt_failNote: 'No se vinculó. Pon el dispositivo en modo de vinculación e inténtalo de nuevo.', bt_failToast: 'No se pudo vincular',
      bt_padNote: 'Un mando conectado pasa a ser el siguiente jugador.', bt_padToast: 'Mando: siguiente jugador', bt_audioNote: 'Conectados, el sonido va a los auriculares.',
      bt_pairAudio: 'Vincular auriculares', bt_pairPad: 'Vincular mando',
      bt_pmStepAudio: 'Pon los auriculares en modo de vinculación.', bt_pmStepPad: 'Pon el mando en modo de vinculación.',
      bt_pmHowAudio: 'Normalmente: mantén el botón de encendido o de Bluetooth hasta que la luz parpadee.', bt_pmHowPad: 'Normalmente: mantén el botón de vincular hasta que la luz parpadee rápido.',
      bt_pmNone: 'No se encontró nada. Ponlo en modo de vinculación e inténtalo de nuevo.', bt_retry: 'Reintentar',
      bt_pairAudioNote: 'Vincula los primeros auriculares en modo de vinculación, sin elegir en la lista.', bt_pairPadNote: 'Vincula el primer mando en modo de vinculación, sin elegir en la lista.',
      bt_reconnecting: 'Reconectando…', bt_onNote: 'Al activarlo, reconecta solo los últimos auriculares y los mandos.',
      bt_reconnectNote: 'Reconectando solo. Los vínculos se guardan en la tarjeta, incluso al reiniciar.',
      bt_forgetAll: 'Olvidar todos los dispositivos', bt_forgetAllYes: 'Olvidar todos',
      bt_forgetAllAsk: 'Borra los {n} vínculos de la consola y de la tarjeta; habrá que vincular cada dispositivo de nuevo.',
      bt_forgetAllNote: 'Los vínculos se guardan en la tarjeta. Olvidar todos empieza de cero.', bt_forgotAll: 'Todos los dispositivos olvidados'
    }
  };
  for (const l in BT) Object.assign(dict[l], BT[l]);
  /* launcher-adjustments 12.1 · save state slots (src/slots.js) and the notices over the game (jogo.html); one block so it merges cleanly */
  const SS = {
    'pt-BR': {
      ss_title: 'Save states', ss_nav: 'Navegar', ss_start: 'Iniciar', ss_fresh: 'Começar aqui', ss_empty: 'Vazio', ss_new: 'Novo slot',
      ss_newNote: 'O jogo começa do início; Fn+R1 grava no {n}.', ss_freshNote: 'Do início, gravando no {n}',
      ss_saved: 'Estado gravado', ss_loaded: 'Estado carregado', ss_failEmpty: 'Nada para carregar', ss_failWrite: 'Não foi possível gravar',
      ss_writeErr: 'erro no cartão', ss_slotHint: 'Trocar de slot', ss_sample: 'Jogo de exemplo',
      ss_del: 'Apagar', ss_delAsk: 'Apagar o {n}?', ss_delNote: 'O estado e a imagem saem do cartão.', ss_deleted: '{n} apagado',
      ss_yes: 'Sim', ss_no: 'Não', ss_save: 'Gravar estado', ss_load: 'Carregar estado'
    },
    'en': {
      ss_title: 'Save states', ss_nav: 'Navigate', ss_start: 'Start', ss_fresh: 'Start here', ss_empty: 'Empty', ss_new: 'New slot',
      ss_newNote: 'The game starts from the beginning; Fn+R1 saves to {n}.', ss_freshNote: 'From the start, saving to {n}',
      ss_saved: 'State saved', ss_loaded: 'State loaded', ss_failEmpty: 'Nothing to load', ss_failWrite: 'Could not save',
      ss_writeErr: 'card error', ss_slotHint: 'Change slot', ss_sample: 'Sample game',
      ss_del: 'Delete', ss_delAsk: 'Delete {n}?', ss_delNote: 'The state and its picture leave the card.', ss_deleted: '{n} deleted',
      ss_yes: 'Yes', ss_no: 'No', ss_save: 'Save state', ss_load: 'Load state'
    },
    'es': {
      ss_title: 'Estados guardados', ss_nav: 'Navegar', ss_start: 'Iniciar', ss_fresh: 'Empezar aquí', ss_empty: 'Vacío', ss_new: 'Slot nuevo',
      ss_newNote: 'El juego empieza desde el principio; Fn+R1 guarda en el {n}.', ss_freshNote: 'Desde el principio, guardando en el {n}',
      ss_saved: 'Estado guardado', ss_loaded: 'Estado cargado', ss_failEmpty: 'Nada que cargar', ss_failWrite: 'No se pudo guardar',
      ss_writeErr: 'error en la tarjeta', ss_slotHint: 'Cambiar de slot', ss_sample: 'Juego de ejemplo',
      ss_del: 'Borrar', ss_delAsk: '¿Borrar el {n}?', ss_delNote: 'El estado y su imagen salen de la tarjeta.', ss_deleted: '{n} borrado',
      ss_yes: 'Sí', ss_no: 'No', ss_save: 'Guardar estado', ss_load: 'Cargar estado'
    }
  };
  for (const l in SS) Object.assign(dict[l], SS[l]);
  /* launcher-adjustments 6.1 revision (2026-12-01) · Wi-Fi: add from the card, WPS, forget all, keyboard note (src/wifi.js); one block so it merges cleanly */
  const WF = {
    'pt-BR': {
      wifi_add: 'Adicionar rede', wifi_wps: 'Botão WPS do roteador', wifi_card: 'Arquivo no cartão',
      wifi_forgetAll: 'Esquecer todas as redes', wifi_forgetAllQ: 'Esquecer todas as redes?', wifi_forgetAllAsk: 'Redes salvas: {n}. As senhas serão apagadas e o Wi-Fi desconecta.',
      wifi_forgetAllYes: 'Esquecer todas', wifi_forgotAll: 'Redes esquecidas',
      wifi_cardTitle: 'Adicionar pelo cartão', wifi_cardHow: 'No PC, crie um arquivo .txt nesta pasta do cartão:', wifi_cardLines: 'com estas duas linhas:',
      wifi_cardKName: 'rede', wifi_cardKPass: 'senha', wifi_cardVName: 'MinhaRede', wifi_cardVPass: 'minhasenha',
      wifi_cardNote: 'O Lume lê o arquivo ao abrir este painel e ao ligar o Wi-Fi: a rede fica salva, conecta sozinha e o arquivo sai do cartão.',
      wifi_cardRead: 'Ler o cartão agora', wifi_close: 'Fechar',
      wifi_cardAdded: 'Cartão: {s} salva', wifi_cardNone: 'Nenhuma rede nova no cartão', wifi_cardBad: 'Arquivo do cartão com erro',
      wifi_errName: 'o nome da rede falta ou passa de 32 caracteres.', wifi_errPass: 'a senha precisa ter de 8 a 63 caracteres comuns.',
      wifi_wpsTitle: 'Conectar pelo WPS', wifi_wpsHow: 'Aperte o botão WPS do roteador. O Lume espera até 2 min.', wifi_wpsWait: 'Esperando o roteador…',
      wifi_wpsFail: 'O WPS não conectou', wifi_wpsTimeout: 'O roteador não respondeu em 2 min. Aperte o botão WPS e tente de novo.',
      wifi_wpsRefused: 'O roteador recusou. Se o WPS estiver desligado nele, use a senha ou o arquivo no cartão.',
      wifi_kbNote: 'Um teclado USB ou Bluetooth também digita aqui.', wifi_hide: 'oculta a senha', wifi_show: 'mostra a senha'
    },
    'en': {
      wifi_add: 'Add a network', wifi_wps: 'Router WPS button', wifi_card: 'File on the card',
      wifi_forgetAll: 'Forget all networks', wifi_forgetAllQ: 'Forget all networks?', wifi_forgetAllAsk: 'Saved networks: {n}. Their passwords will be erased and Wi-Fi disconnects.',
      wifi_forgetAllYes: 'Forget all', wifi_forgotAll: 'All networks forgotten',
      wifi_cardTitle: 'Add from the card', wifi_cardHow: 'On a PC, create a .txt file in this folder of the card:', wifi_cardLines: 'with these two lines:',
      wifi_cardKName: 'name', wifi_cardKPass: 'password', wifi_cardVName: 'MyNetwork', wifi_cardVPass: 'mypassword',
      wifi_cardNote: 'Lume reads the file when this panel opens and when Wi-Fi turns on: the network is saved, connects by itself and the file leaves the card.',
      wifi_cardRead: 'Read the card now', wifi_close: 'Close',
      wifi_cardAdded: 'Card: {s} saved', wifi_cardNone: 'No new network on the card', wifi_cardBad: 'Card file with an error',
      wifi_errName: 'the network name is missing or longer than 32 characters.', wifi_errPass: 'the password needs 8 to 63 plain characters.',
      wifi_wpsTitle: 'Connect with WPS', wifi_wpsHow: 'Press the WPS button on the router. Lume waits up to 2 min.', wifi_wpsWait: 'Waiting for the router…',
      wifi_wpsFail: 'WPS did not connect', wifi_wpsTimeout: 'The router did not answer in 2 min. Press its WPS button and try again.',
      wifi_wpsRefused: 'The router refused. If WPS is off on it, use the password or the file on the card.',
      wifi_kbNote: 'A USB or Bluetooth keyboard also types here.', wifi_hide: 'hides the password', wifi_show: 'shows the password'
    },
    'es': {
      wifi_add: 'Añadir red', wifi_wps: 'Botón WPS del router', wifi_card: 'Archivo en la tarjeta',
      wifi_forgetAll: 'Olvidar todas las redes', wifi_forgetAllQ: '¿Olvidar todas las redes?', wifi_forgetAllAsk: 'Redes guardadas: {n}. Se borrarán las contraseñas y el Wi-Fi se desconecta.',
      wifi_forgetAllYes: 'Olvidar todas', wifi_forgotAll: 'Redes olvidadas',
      wifi_cardTitle: 'Añadir desde la tarjeta', wifi_cardHow: 'En el PC, crea un archivo .txt en esta carpeta de la tarjeta:', wifi_cardLines: 'con estas dos líneas:',
      wifi_cardKName: 'red', wifi_cardKPass: 'contraseña', wifi_cardVName: 'MiRed', wifi_cardVPass: 'miclave123',
      wifi_cardNote: 'Lume lee el archivo al abrir este panel y al activar el Wi-Fi: la red queda guardada, se conecta sola y el archivo sale de la tarjeta.',
      wifi_cardRead: 'Leer la tarjeta ahora', wifi_close: 'Cerrar',
      wifi_cardAdded: 'Tarjeta: {s} guardada', wifi_cardNone: 'Ninguna red nueva en la tarjeta', wifi_cardBad: 'Archivo de la tarjeta con error',
      wifi_errName: 'falta el nombre de la red o tiene más de 32 caracteres.', wifi_errPass: 'la contraseña necesita de 8 a 63 caracteres comunes.',
      wifi_wpsTitle: 'Conectar con WPS', wifi_wpsHow: 'Pulsa el botón WPS del router. Lume espera hasta 2 min.', wifi_wpsWait: 'Esperando al router…',
      wifi_wpsFail: 'El WPS no conectó', wifi_wpsTimeout: 'El router no respondió en 2 min. Pulsa su botón WPS e inténtalo de nuevo.',
      wifi_wpsRefused: 'El router lo rechazó. Si tiene el WPS desactivado, usa la contraseña o el archivo en la tarjeta.',
      wifi_kbNote: 'Un teclado USB o Bluetooth también escribe aquí.', wifi_hide: 'oculta la contraseña', wifi_show: 'muestra la contraseña'
    }
  };
  for (const l in WF) Object.assign(dict[l], WF[l]);
  Lume.i18n = {
    langs: [['pt-BR', 'Português (Brasil)'], ['en', 'English'], ['es', 'Español']],
    dict,
    t: (lang, key) => ((dict[lang] || dict['pt-BR'])[key]) || key
  };
})();
