/* sdl3-runtime 7.1 (P-92, design D11; user, 2026-12-17: "inside the Settings"): the "Sobre" item, right after
   "Sistema". Selecting it previews the system: name, build and date, console, kernel and the main libraries (SDL3,
   sdl2-compat, Mesa, RetroArch, Alpine, the glibc base of the ports); A (or ▶) opens "Todos os pacotes", a scrollable
   list of every package of the image with its version. ▲▼ move one row, L1/R1 jump ten, B goes back.
   On the device everything is read when the screen opens, never at boot (os-release, BOOT/VERSION, uname, the apk
   database, the version file of the glibc slot). The values below are the real ones of the R36S build 20261218-100415
   (its manifest). Strings: the about* keys of src/i18n.js. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

  const INFO = { system: 'Lume Retro OS', build: '20261218-100415', date: '2026-12-18', console: 'R36S (clone)', kernel: '6.18.62-lume' };
  const LIBS = [
    ['SDL3', '3.4.10'], ['sdl2-compat', '2.32.68'], ['Mesa', '26.1.6'], ['RetroArch', '1.22.2'], ['Alpine', '3.24.4'],
    ['portsBase', 'Debian 13.8 · glibc 2.41'],
  ];
  const PKGS = `acl-libs 2.3.2-r1|alpine-base 3.24.4-r0|alpine-baselayout 3.7.2-r1|alpine-baselayout-data 3.7.2-r1|alpine-conf 3.22.0-r0|alpine-keys 2.6-r0|alpine-release 3.24.4-r0|alsa-lib 1.2.15.3-r0|alsa-ucm-conf 1.2.16.1-r0|alsa-utils 1.2.15.2-r1|alsa-utils-openrc 1.2.15.2-r1|alsa-utils-udev 1.2.15.2-r1|apk-tools 3.0.12-r0|bash 5.3.9-r1|bluez 5.86-r2|bluez-alsa 4.3.1-r0|bluez-alsa-openrc 4.3.1-r0|bluez-alsa-utils 4.3.1-r0|bluez-libs 5.86-r2|bluez-openrc 5.86-r2|bridge 1.5-r5|brotli-libs 1.2.1-r0|busybox 1.37.0-r32|busybox-binsh 1.37.0-r32|busybox-extras 1.37.0-r32|busybox-mdev-openrc 1.37.0-r32|busybox-openrc 1.37.0-r32|busybox-suid 1.37.0-r32|c-ares 1.34.9-r0|ca-certificates-bundle 20261020-r0|dbus 1.16.6-r0|dbus-daemon-launch-helper 1.16.6-r0|dbus-libs 1.16.6-r0|dbus-openrc 1.16.6-r0|dialog 1.3.20260107-r1|dropbear 2026.91-r0|dropbear-openrc 2026.91-r0|eudev 3.2.14-r6|eudev-libs 3.2.14-r6|eudev-openrc 3.2.14-r6|exfatprogs 1.4.1-r0|fdk-aac 2.0.2-r4|fftw-single-libs 3.3.11-r0|freetype 2.14.3-r0|gdbm 1.26-r0|glib 2.88.4-r0|graphite2 1.3.14-r6|harfbuzz 13.2.1-r0|hwdata-pci 0.408-r0|hwdata-usb 0.408-r0|i2c-tools 4.4-r3|ifupdown-ng 0.13.0-r0|ifupdown-ng-wifi 0.13.0-r0|jansson 2.15.0-r0|jq 1.8.2-r0|json-c 0.18-r1|kmod-libs 34.2-r1|libapk 3.0.12-r0|libblkid 2.42.3-r1|libbsd 0.12.2-r0|libbz2 1.0.8-r6|libcap2 2.78-r0|libcrypto3 3.5.10-r0|libcurl 8.23.0-r0|libdisplay-info 0.3.0-r0|libdrm 2.4.134-r0|libeconf 0.8.3-r0|libelogind 255.24-r0|libexpat 2.11.0-r0|libffi 3.8.3-r0|libformw 6.6_p20260516-r0|libfreeaptx 0.2.2-r0|libgcc 15.2.0-r5|libidn2 2.3.8-r0|libintl 1.0-r0|libjpeg-turbo 3.1.3-r0|liblc3 1.0.4-r0|libldac 2.0.2.3-r1|libmd 1.2.0-r0|libmenuw 6.6_p20260516-r0|libmm-glib 1.25.95_git20260527-r1|libmodplug 0.8.9.0-r3|libmount 2.42.3-r1|libncursesw 6.6_p20260516-r0|libndp 1.9-r1|libnl3 3.11.0-r0|libnm 1.52.2-r0|libogg 1.3.6-r0|libpanelw 6.6_p20260516-r0|libpciaccess 0.19-r0|libpng 1.6.59-r0|libpsl 0.21.5-r3|libretro-core-info 1.22.2-r0|libretro-fbalpha2012 0.2.97.29-r0|libretro-fbneo 0_git20261108-r0|libretro-fbneo-pgo-lume 0_git20261108-r0|libretro-fceumm 0_git20241123-r0|libretro-gambatte 0_git20250124-r0|libretro-genesis-plus-gx-lume 0_git20260403-r0|libretro-gpsp 0_git20250120-r0|libretro-gpsp-lume 0_git20250120-r0|libretro-mame2003-plus 0_git20261119-r2|libretro-mame2003-plus-pgo-lume 0_git20261119-r2|libretro-mednafen-pce-fast 0_git20261030-r0|libretro-mupen64plus-next-lume 0_git20261124-r0|libretro-nestopia 0_git20250119-r0|libretro-parallel-n64-lume 0_git20261202-r2|libretro-pcsx-rearmed-lume 0_git20261029-r0|libretro-picodrive 0_git20260926-r1|libretro-picodrive-lume 0_git20260926-r1|libretro-prboom-lto-lume 0_git20261213-r5|libretro-snes9x2005-plus-lume 0_git20260926-r0|libretro-stella 7.0c-r0|libretro-stella-lume 7.0c-r0|libsharpyuv 1.6.0-r0|libssl3 3.5.10-r0|libstdc++ 15.2.0-r5|libtheora 1.2.0-r1|libunistring 1.4.2-r0|libusb 1.0.30-r0|libvorbis 1.3.7-r2|libwebp 1.6.0-r0|libxxhash 0.8.3-r1|linux-firmware-ath9k_htc 20260519-r0|linux-firmware-rtl_bt 20260519-r0|linux-firmware-rtlwifi 20260519-r0|linux-firmware-rtw88 20260519-r0|love 11.5-r1|luajit 2.1_p20251030-r0|lume-audio 1.0-r0|lume-cardid 1.0-r0|lume-core 1.0-r42|lume-diag 1.0-r0|lume-games 1.0-r33|lume-glibc 1.0-r1|lume-input 1.0-r22|lume-launcher 0.1.0-r38|lume-launcher-data 1.0-r11|lume-logd 1.0-r2|lume-net 1.0-r0|lume-power 1.0-r29|lume-powerctl 1.2-r0|lume-retroarch-cfg 1.0-r27|lume-saves 1.0-r8|lume-usb 1.0-r6|lz4-libs 1.10.0-r1|mdev-conf 4.10-r1|mesa 26.1.6-r101|mesa-dri-gallium 26.1.6-r101|mesa-egl 26.1.6-r101|mesa-gbm 26.1.6-r101|mesa-gles 26.1.6-r101|mesa-vulkan-panfrost 26.1.6-r101|mpdecimal 4.0.1-r0|mpg123-libs 1.33.5-r0|musl 1.2.6-r3|musl-utils 1.2.6-r3|ncurses-terminfo-base 6.6_p20260516-r0|networkmanager 1.52.2-r0|networkmanager-bluetooth 1.52.2-r0|networkmanager-cli 1.52.2-r0|networkmanager-openrc 1.52.2-r0|networkmanager-wifi 1.52.2-r0|networkmanager-wwan 1.52.2-r0|nghttp2-libs 1.70.0-r0|nspr 4.38.2-r0|nss 3.133-r0|oniguruma 6.9.10-r0|openal-soft-libs 1.25.2-r0|openrc 0.63.2-r0|openrc-user 0.63.2-r0|openssh-sftp-server 10.3_p1-r2|opus 1.6.1-r0|pciutils 3.15.0-r0|pciutils-libs 3.15.0-r0|pcre2 10.49-r0|pcsc-lite-libs 2.4.0-r4|popt 1.19-r4|ppsspp-standalone 1.20.4-r5|pyc 3.14.11-r0|python3 3.14.11-r0|python3-ndbm 3.14.11-r0|python3-pyc 3.14.11-r0|python3-pycache-pyc0 3.14.11-r0|readline 8.3.3-r1|retroarch 1.22.2-r125|retroarch-assets 1.22.0-r0|retroarch-joypad-autoconfig 1.22.0-r0|rsync 3.5.2-r1|rsync-openrc 3.5.2-r1|sbc 2.1-r0|scanelf 1.3.9-r1|sdl2-compat 2.32.68-r0|sdl2_gfx 1.0.4-r1|sdl2_image 2.8.12-r0|sdl2_mixer 2.8.2-r0|sdl2_ttf 2.24.0-r0|sdl3 3.4.10-r0|seatd 0.9.3-r0|seatd-openrc 0.9.3-r0|skalibs-libs 2.15.0.0-r0|spandsp 0.0.6-r5|sqlite-libs 3.54.1-r0|ssl_client 1.37.0-r32|tiff 4.7.2-r0|tzdata 2026f-r0|udev-init-scripts 35-r1|udev-init-scripts-openrc 35-r1|umtprd 1.6.8-r4|umtprd-openrc 1.6.8-r4|usbutils 019-r0|utmps-libs 0.1.3.3-r0|vulkan-loader 1.4.347-r0|wpa_supplicant 2.11-r4|wpa_supplicant-openrc 2.11-r4|xz-libs 5.8.5-r0|zlib 1.4-r0|zstd-libs 1.6.0-r1`
    .split('|').map(l => l.split(' '));
  const ROWS = 13;                                   // rows of the list on the 640x480 panel (ruler)

  const row = (k, v, cls = '') => `<div class="row${cls}"><span class="muted">${k}</span><span>${esc(v)}</span></div>`;

  /* the panel shown when "Sobre" is selected; act = the "Todos os pacotes" row focused (inside the panel) */
  function preview(t, act) {
    return `<h3>${t('about')}</h3>` +
      row(t('aboutSys'), INFO.system) + row(t('aboutBuild'), INFO.build + ' · ' + INFO.date) +
      row(t('model'), INFO.console) + row(t('kernel'), INFO.kernel) +
      `<div class="row"><span class="muted">${t('libs')}</span><span></span></div>` +
      LIBS.map(([k, v]) => row(k === 'portsBase' ? t('portsBase') : k, v, ' sub')).join('') +
      `<div class="row act${act ? ' sel' : ''}"><span>${t('allPkgs')}</span><span class="st">${PKGS.length}</span></div>` +
      `<p class="note">${t('aboutNote')}</p>`;
  }

  /* "Todos os pacotes": s = { i: focused package, top: first row shown } */
  function list(t, s) {
    s.top = Math.min(Math.max(s.top || 0, s.i - ROWS + 1), s.i);
    const rows = PKGS.slice(s.top, s.top + ROWS).map(([n, v], j) =>
      `<div class="row${s.top + j === s.i ? ' sel' : ''}"><span>${esc(n)}</span><span class="muted">${esc(v)}</span></div>`).join('');
    return `<h3>${t('allPkgs')}</h3>` + rows +
      `<p class="note">${t('pkgPos').replace('{i}', s.i + 1).replace('{n}', PKGS.length)}</p>`;
  }

  /* keys inside the list; returns 'exit' on B */
  function key(s, k) {
    const n = PKGS.length;
    if (k === 'B') return 'exit';
    if (k === 'U') s.i = (s.i + n - 1) % n;          // wraps, like every list of the launcher
    else if (k === 'D') s.i = (s.i + 1) % n;
    else if (k === 'PL') s.i = Math.max(0, s.i - 10);
    else if (k === 'PR') s.i = Math.min(n - 1, s.i + 10);
    return '';
  }

  Lume.about = { preview, list, key, count: PKGS.length };
})();
