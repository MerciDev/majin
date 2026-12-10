// YouTube: oculta lo que no hace falta, informa del segundo actual y ahorra cuando no se ve.
(() => {
  if (top !== self || location.hostname !== 'www.youtube.com') return;
  const cfg = "AJUSTES", raiz = () => document.documentElement;
  const jugador = () => document.getElementById('movie_player');
  const anuncio = p => p.classList.contains('ad-showing');
  const actual = () => new URLSearchParams(location.search).get('v') || '';

  // Si la gráfica no descodifica AV1 lo haría el procesador: se dice que no se admite y YouTube manda VP9 o H.264.
  const capaz = navigator.mediaCapabilities, AV1 = 'majin-sin-av1', esAv1 = t => /av01/i.test(t);
  if (capaz && window.MediaSource) {
    let sin = localStorage.getItem(AV1) === '1';
    const informe = capaz.decodingInfo.bind(capaz), admite = MediaSource.isTypeSupported.bind(MediaSource), puede = HTMLMediaElement.prototype.canPlayType;
    const prueba = contentType => informe({ type: 'media-source', video: { contentType, width: 1920, height: 1080, bitrate: 4e6, framerate: 60 } });
    // Solo si VP9 sí va por la gráfica: si no, AV1 no sale peor.
    Promise.all([prueba('video/mp4; codecs="av01.0.09M.08"'), prueba('video/webm; codecs="vp09.00.41.08"')]).then(([av1, vp9]) => {
      sin = !av1.powerEfficient && vp9.powerEfficient;
      localStorage.setItem(AV1, sin ? '1' : '0');
    }, () => {});
    MediaSource.isTypeSupported = t => !(sin && esAv1(t)) && admite(t);
    HTMLMediaElement.prototype.canPlayType = function (t) { return sin && esAv1(t) ? '' : puede.call(this, t); };
    capaz.decodingInfo = async c => {
      const r = await informe(c);
      return sin && esAv1(c?.video?.contentType) ? { ...r, supported: false, smooth: false, powerEfficient: false, configuration: c } : r;
    };
  }

  // Luz ambiental: el vídeo, diminuto y difuminado, detrás del reproductor.
  // Con menos desenfoque se prolonga en espejo por los lados y gana detalle.
  let luz = cfg.luz, blur = 1, k = 1, ajuste = '';
  const lienzo = document.createElement('canvas'), mini = document.createElement('canvas');
  const M = 16, A = 64, H = 36;
  lienzo.id = 'majin-luz';
  const brillo = lienzo.getContext('2d'), copia = mini.getContext('2d', { alpha: false });
  const estilo = new CSSStyleSheet();
  estilo.replaceSync(`
    html[majin-luz] ytd-watch-flexy { position: relative; isolation: isolate; overflow-x: clip; }
    html[majin-luz] ytd-watch-flexy :is(#cinematics, #cinematics-container) { display: none !important; }
    html:not([majin-luz]) #majin-luz { display: none; }
    #majin-luz { position: absolute; z-index: -1; pointer-events: none; filter: saturate(1.5); }`);
  document.adoptedStyleSheets.push(estilo);
  let video = null, turno = 0, hora = 0;
  const situar = () => {
    const p = jugador(), f = p && p.closest('ytd-watch-flexy');
    if (!luz || !f || document.fullscreenElement) return false;
    if (lienzo.parentElement !== f) f.prepend(lienzo);
    const r = p.getBoundingClientRect(), o = f.getBoundingClientRect(), x = r.width / A, y = r.height / H;
    Object.assign(lienzo.style, { left: r.x - o.x - M * x + 'px', top: r.y - o.y - M * y + 'px', width: (A + 2 * M) * x + 'px', height: (H + 2 * M) * y + 'px' });
    return true;
  };
  const medir = () => {
    k = 1 + Math.round(6 * (1 - blur));
    [mini.width, mini.height, lienzo.width, lienzo.height] = [A * k, H * k, (A + 2 * M) * k, (H + 2 * M) * k];
  };
  // Se apaga hacia fuera para que no se vea el borde.
  const apagar = (x, y, largo, margen) => {
    const g = brillo.createLinearGradient(0, 0, x, y), m = margen / largo;
    for (const [p, a] of [[0, blur], [m, 1], [1 - m, 1], [1, blur]]) g.addColorStop(p, `rgb(0 0 0 / ${a})`);
    brillo.fillStyle = g;
    brillo.fillRect(0, 0, lienzo.width, lienzo.height);
  };
  const alumbrar = (mezcla = 1 - .65 * blur) => {
    if (!video || video.readyState < 2 || !situar()) return;
    copia.globalAlpha = mezcla;
    copia.drawImage(video, 0, 0, mini.width, mini.height);
    brillo.clearRect(0, 0, lienzo.width, lienzo.height);
    brillo.filter = blur ? `blur(${6 * blur * k}px)` : 'none';
    const m = M * k, a = mini.width, h = mini.height, e = Math.round(m * (1 - blur));
    // Todo en una capa: difuminar cada trozo por separado dejaría costuras.
    brillo.drawImage(e ? espejar(a, h, e) : mini, m - e, m - e);
    if (!e) return;
    brillo.filter = 'none';
    brillo.globalCompositeOperation = 'destination-in';
    apagar(lienzo.width, 0, lienzo.width, m);
    apagar(0, lienzo.height, lienzo.height, m);
    brillo.globalCompositeOperation = 'source-over';
  };
  const marco = document.createElement('canvas'), reflejo = marco.getContext('2d');
  const espejar = (a, h, e) => {
    if (marco.width !== a + 2 * e || marco.height !== h + 2 * e) [marco.width, marco.height] = [a + 2 * e, h + 2 * e];
    for (const x of [-1, 0, 1]) for (const y of [-1, 0, 1]) {
      reflejo.setTransform(x ? -1 : 1, 0, 0, y ? -1 : 1, e + (x < 0 ? 0 : x ? 2 * a : 0), e + (y < 0 ? 0 : y ? 2 * h : 0));
      reflejo.drawImage(mini, 0, 0);
    }
    return marco;
  };
  const seguir = () => {
    const yo = ++turno;
    const paso = t => {
      if (yo !== turno || !luz) return;
      if (t - hora > 28 + 32 * blur) { hora = t; alumbrar(); }
      video.requestVideoFrameCallback(paso);
    };
    if (video && luz) video.requestVideoFrameCallback(paso);
  };
  const encender = (si, fuerza, difuso) => {
    ajuste = [si, fuerza, difuso].join();
    luz = si;
    blur = difuso / 100;
    medir();
    lienzo.style.opacity = fuerza / 100;
    if (raiz()) raiz().toggleAttribute('majin-luz', si);
    const b = document.querySelector('#majin-partes [data-luz]');
    if (b) b.ariaPressed = si;
    alumbrar(1);
    seguir();
  };
  encender(luz, cfg.fuerza, cfg.blur);
  document.addEventListener('majin-luz', ({ detail: d }) => { if ([d.si, d.fuerza, d.blur].join() !== ajuste) encender(d.si, d.fuerza, d.blur); });
  document.addEventListener('DOMContentLoaded', () => raiz().toggleAttribute('majin-luz', luz));
  document.addEventListener('playing', e => { const p = jugador(); if (p && p.contains(e.target)) { video = e.target; seguir(); } }, true);
  addEventListener('resize', () => setTimeout(situar, 100));

  // Reserva de vídeo, en el menú del clic derecho: cada pulsación pasa al tamaño siguiente.
  const TAMANOS = [40, 80, 150, 300];
  let reserva = null, usada = null;
  const opcion = document.createElement('div'), valor = document.createElement('div');
  {
    const icono = document.createElement('div'), nombre = document.createElement('div');
    [opcion.className, icono.className, nombre.className, valor.className] = ['ytp-menuitem', 'ytp-menuitem-icon', 'ytp-menuitem-label', 'ytp-menuitem-content'];
    opcion.role = 'menuitem';
    opcion.tabIndex = 0;
    nombre.textContent = 'Reserva de vídeo';
    valor.style.whiteSpace = 'nowrap';
    opcion.append(icono, nombre, valor);
  }
  const escribir = () => { valor.textContent = `${reserva} MB${reserva === usada ? '' : ' · Al reiniciar'}`; };
  document.addEventListener('majin-luz', ({ detail: d }) => { [reserva, usada] = [d.reserva, d.usada]; escribir(); });
  opcion.addEventListener('click', e => {
    e.stopPropagation();
    if (e.isTrusted && window.ipc) window.ipc.postMessage('yt:reserva:' + (TAMANOS.find(t => t > reserva) || TAMANOS[0]));
  });
  document.addEventListener('contextmenu', e => {
    if (!reserva || window.webkit?.messageHandlers || !jugador()?.contains(e.target)) return;
    // YouTube monta y mide su menú en este mismo aviso.
    setTimeout(() => {
      const menu = document.querySelector('.ytp-contextmenu'), lista = menu?.querySelector('.ytp-panel-menu');
      if (!lista || !menu.offsetHeight) return;
      if (lista.lastElementChild !== opcion) lista.append(opcion);
      const panel = lista.parentElement, falta = panel.scrollHeight - panel.clientHeight;
      if (falta > 0) for (const c of [menu, panel]) c.style.height = c.clientHeight + falta + 'px';
      const sobra = menu.getBoundingClientRect().bottom - innerHeight;
      if (sobra > 0) menu.style.top = menu.offsetTop - sobra + 'px';
    });
  }, true);

  // A ventana completa no queda marco: se mueve arrastrando la parte de arriba.
  let agarre = null;
  addEventListener('pointerdown', e => { agarre = document.fullscreenElement && !e.button && e.clientY < 56 && !e.target.closest('a, button') ? [e.screenX, e.screenY] : null; }, true);
  addEventListener('pointermove', e => {
    if (!agarre || !(e.buttons & 1) || Math.hypot(e.screenX - agarre[0], e.screenY - agarre[1]) < 5) return;
    agarre = null;
    if (window.ipc) window.ipc.postMessage('yt:mover');
  }, true);

  // Vídeo grande: el modo cine, pero con el reproductor del tamaño justo del vídeo y el título por debajo.
  if (cfg.grande) {
    const hoja = new CSSStyleSheet(), cine = 'html ytd-watch-flexy[theater]:not([fullscreen])';
    hoja.replaceSync(`
      ${cine} #full-bleed-container { display: flex !important; justify-content: center; align-items: center; height: calc(100vh - 56px) !important; min-height: 0 !important; max-height: none !important; background: none !important; }
      ${cine} #player-full-bleed-container { flex: 0 1 auto !important; min-width: 0; width: calc((100vh - 56px) * var(--majin-forma, 1.7778)) !important; max-width: 100%; height: auto !important; aspect-ratio: var(--majin-forma, 1.7778); }
      ${cine} #panels-full-bleed-container { flex: none !important; }
      ${cine} #movie_player { background: none !important; }`);
    document.adoptedStyleSheets.push(hoja);
    const formar = e => {
      const v = e.target, p = jugador();
      if (!p || !p.contains(v) || !v.videoWidth) return;
      const forma = Math.min(2.4, Math.max(1.2, v.videoWidth / v.videoHeight)).toFixed(4);
      if (raiz().style.getPropertyValue('--majin-forma') === forma) return;
      raiz().style.setProperty('--majin-forma', forma);
      dispatchEvent(new Event('resize'));
    };
    for (const t of ['loadedmetadata', 'resize']) document.addEventListener(t, formar, true);
    // YouTube lo recuerda en esta cookie; si ya ha decidido, queda su botón. Después manda el usuario.
    document.cookie = 'wide=1; domain=.youtube.com; path=/; secure';
    let hecho = false;
    const agrandar = () => {
      const f = document.querySelector('ytd-watch-flexy[video-id]'), b = document.querySelector('#movie_player .ytp-size-button');
      if (hecho || !f || !b || !location.pathname.startsWith('/watch')) return;
      hecho = true;
      if (!f.hasAttribute('theater')) b.click();
      dispatchEvent(new Event('resize'));
    };
    for (const t of ['DOMContentLoaded', 'yt-navigate-finish', 'yt-page-data-updated']) document.addEventListener(t, agrandar);
    document.addEventListener('loadedmetadata', agrandar, true);
  }

  // Lo oculto no llega a pedirse: YouTube carga comentarios y miniaturas al verse.
  const PARTES = { descripcion: 'Descripción', comentarios: 'Comentarios', sugerencias: 'Sugerencias', chat: 'Chat en directo' };
  if (cfg.ligero) {
    const hoja = new CSSStyleSheet();
    hoja.replaceSync(`
      html:not([majin-descripcion]) ytd-watch-metadata #bottom-row,
      html:not([majin-comentarios]) ytd-watch-flexy ytd-comments,
      html:not([majin-sugerencias]) ytd-watch-flexy #related,
      html:not([majin-sugerencias]) #movie_player :is(.ytp-endscreen-content, .ytp-fullscreen-grid),
      html:not([majin-sugerencias], [majin-chat]) ytd-watch-flexy #secondary:not(:has(ytd-playlist-panel-renderer:not([hidden]), ytd-engagement-panel-section-list-renderer[visibility=ENGAGEMENT_PANEL_VISIBILITY_EXPANDED])),
      html[majin-chat]:not([majin-sugerencias]) ytd-watch-flexy #secondary:not(:has(ytd-live-chat-frame:not([hidden]), ytd-playlist-panel-renderer:not([hidden]), ytd-engagement-panel-section-list-renderer[visibility=ENGAGEMENT_PANEL_VISIBILITY_EXPANDED])) { display: none !important; }
      html:not([majin-chat]) ytd-watch-flexy :is(#chat-container, ytd-live-chat-frame, #panels-full-bleed-container:not(:has([visibility=ENGAGEMENT_PANEL_VISIBILITY_EXPANDED]))) { display: none !important; }
      ytd-watch-flexy:not(:has(ytd-live-chat-frame)) #majin-partes [data-parte=chat],
      ytd-watch-flexy:has(ytd-live-chat-frame ytd-message-renderer) #majin-partes [data-parte=chat] { display: none; }
      ytd-watch-flexy { overflow-x: clip; }
      #majin-partes { display: flex; flex-wrap: wrap; gap: 8px; margin: 12px 0 24px; }
      #majin-partes button { height: 36px; padding: 0 16px; border: 0; border-radius: 18px; font: 500 14px Roboto, Arial, sans-serif; cursor: pointer; color: #0f0f0f; background: rgb(0 0 0 / .05); }
      #majin-partes button:hover { background: rgb(0 0 0 / .1); }
      #majin-partes button[aria-pressed=true] { color: #fff; background: #0f0f0f; }
      html[dark] #majin-partes button { color: #f1f1f1; background: rgb(255 255 255 / .1); }
      html[dark] #majin-partes button:hover { background: rgb(255 255 255 / .2); }
      html[dark] #majin-partes button[aria-pressed=true] { color: #0f0f0f; background: #f1f1f1; }`);
    document.adoptedStyleSheets.push(hoja);
    const poner = (k, si) => {
      raiz().toggleAttribute('majin-' + k, si);
      const b = document.querySelector(`#majin-partes [data-parte=${k}]`);
      if (b) b.ariaPressed = si;
    };
    // El chat es otra página entera: oculto, se descarga.
    let charla = '';
    const charlar = m => {
      const si = raiz().hasAttribute('majin-chat'), w = m && m.contentWindow, u = w && w.location.href;
      if (!si && /\/live_chat/.test(u)) { charla = u; w.location.replace('about:blank'); }
      else if (si && charla && u === 'about:blank') { w.location.replace(charla); charla = ''; }
    };
    document.addEventListener('load', e => { if (e.target.id === 'chatframe') charlar(e.target); }, true);
    let visto = null;
    const preparar = () => {
      if (!raiz()) return;
      // Cada vídeo empieza con lo elegido en Ajustes.
      if (visto !== actual()) {
        visto = actual();
        charla = '';
        for (const k in PARTES) poner(k, cfg[k]);
      }
      const ficha = document.querySelector('ytd-watch-flexy #below ytd-watch-metadata');
      if (!ficha || document.getElementById('majin-partes')) return;
      const fila = document.createElement('div');
      fila.id = 'majin-partes';
      for (const k in PARTES) {
        const b = document.createElement('button');
        b.textContent = PARTES[k];
        b.dataset.parte = k;
        b.ariaPressed = raiz().hasAttribute('majin-' + k);
        b.onclick = () => { poner(k, b.ariaPressed !== 'true'); if (k === 'chat') charlar(document.getElementById('chatframe')); dispatchEvent(new Event('resize')); };
        fila.append(b);
      }
      const b = document.createElement('button');
      b.textContent = 'Luz ambiental';
      b.dataset.luz = '';
      b.ariaPressed = luz;
      b.onclick = () => window.ipc && window.ipc.postMessage('yt:luz:' + (luz ? 0 : 1));
      fila.append(b);
      ficha.after(fila);
    };
    preparar();
    for (const t of ['DOMContentLoaded', 'yt-navigate-finish', 'yt-page-data-updated']) document.addEventListener(t, preparar);
    let n = 0;
    const r = setInterval(() => { preparar(); if (++n > 40) clearInterval(r); }, 500);
  }

  // Una pestaña que se durmió en pausa vuelve en pausa.
  let quieto = cfg.quieto && cfg.quieto === actual() && performance.getEntriesByType('navigation')[0]?.type !== 'reload';
  // YouTube insiste varias veces al cargar, hasta que el usuario toca la página.
  const callar = e => {
    const p = jugador();
    if (!quieto || !p || !p.contains(e.target)) return;
    if (navigator.userActivation.hasBeenActive || performance.now() > 15000) quieto = false;
    else p.pauseVideo();
  };
  for (const t of ['play', 'playing']) document.addEventListener(t, callar, true);

  // Abierto en segundo plano no suena hasta verlo por primera vez.
  let fondo = cfg.fondo && !sessionStorage.getItem('majin-visto');
  if (fondo) {
    let parado = false;
    const esperar = e => { const p = jugador(); if (fondo && p && p.contains(e.target)) { parado = true; p.pauseVideo(); e.target.pause(); } };
    const ver = () => {
      if (document.hidden || !fondo) return;
      fondo = false;
      sessionStorage.setItem('majin-visto', 1);
      if (parado) jugador().playVideo();
    };
    for (const t of ['play', 'playing']) document.addEventListener(t, esperar, true);
    document.addEventListener('visibilitychange', ver);
  }

  // El motor no deja arrancar con sonido sin un gesto; Majin lo da al abrir un vídeo.
  let pedido = quieto;
  document.addEventListener('canplay', e => {
    const p = jugador();
    if (pedido || !window.ipc || !p || !p.contains(e.target)) return;
    pedido = true;
    const listo = () => { if (e.target.paused) window.ipc.postMessage('yt:listo'); };
    // Abierto en segundo plano, empieza al verlo.
    if (document.hidden) document.addEventListener('visibilitychange', () => setTimeout(listo, 300), { once: true }); else listo();
  }, true);

  let ultimo = 0;
  const informar = e => {
    const v = e.target, p = jugador();
    if (!window.ipc || !p || !p.contains(v) || !p.getVideoData || anuncio(p)) return;
    if (e.type === 'timeupdate' && (v.paused || Date.now() - ultimo < 2000)) return;
    ultimo = Date.now();
    const s = v.ended || !isFinite(v.duration) ? 0 : Math.floor(v.currentTime);
    window.ipc.postMessage(`yt:${e.type === 'timeupdate' ? 1 : 0}:${s}:${p.getVideoData().video_id}`);
  };
  for (const t of ['timeupdate', 'pause', 'ended']) document.addEventListener(t, informar, true);

  // De fondo solo importa el sonido: la imagen baja al mínimo y al volver recupera su calidad.
  if (!cfg.audio) return;
  const CLAVE = 'yt-player-quality';
  let antes = null, espera = 0;
  // El cambio es nuestro: la calidad que el usuario tiene guardada no se toca.
  const fijar = q => {
    const guardada = localStorage.getItem(CLAVE);
    jugador().setPlaybackQualityRange(q, q);
    if (guardada === null) localStorage.removeItem(CLAVE); else localStorage.setItem(CLAVE, guardada);
  };
  const bajar = () => {
    const p = jugador();
    if (!document.hidden || document.pictureInPictureElement || !p || !p.getPreferredQuality || p.getPlayerState() !== 1 || anuncio(p)) return;
    antes ||= { real: p.getPlaybackQuality(), elegida: p.getPreferredQuality() };
    if (p.getPlaybackQuality() !== 'tiny') fijar('tiny');
  };
  document.addEventListener('visibilitychange', () => {
    clearTimeout(espera);
    if (document.hidden) { espera = setTimeout(bajar, 3000); return; }
    if (!antes) return;
    const { real, elegida } = antes;
    antes = null;
    fijar(real);
    // Fijarla descarta lo ya cargado en baja; después vuelve a decidir YouTube.
    if (elegida !== real) espera = setTimeout(() => fijar(elegida), 8000);
  });
  // El siguiente vídeo de una lista también empieza de fondo.
  document.addEventListener('playing', () => { if (document.hidden) { clearTimeout(espera); espera = setTimeout(bajar, 3000); } }, true);
})();
