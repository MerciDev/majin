// YouTube sin anuncios: se quitan de los datos del vídeo antes de que los lea el reproductor,
// y el vídeo se pide de forma que el servidor no los meta dentro de la propia imagen.
(() => {
  if (!/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) return;
  // Con el bloqueador quitado en esta web desde el panel de arriba, tampoco se tocan sus anuncios.
  try { if (localStorage.getItem('majin-anuncios') === '0') return; } catch {}
  const { parse, stringify } = JSON, { json, text } = Response.prototype;

  // 1. Los anuncios que vienen en los datos del vídeo.
  const CLAVES = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const quitar = r => {
    if (!r || typeof r !== 'object') return;
    for (const k of CLAVES) if (k in r) delete r[k];
    // El aviso de «quita el bloqueador» viene con los datos del vídeo.
    const m = r.auxiliaryUi?.messageRenderers;
    if (m && 'enforcementMessageViewModel' in m) delete m.enforcementMessageViewModel;
  };
  const limpiar = o => {
    if (!o || typeof o !== 'object') return o;
    for (const r of Array.isArray(o) ? o.slice(0, 10) : [o]) {
      quitar(r);
      quitar(r?.playerResponse);
      quitar(r?.endpoint?.watchEndpoint?.unserializedPrefetchData?.playerResponse);
      if (Array.isArray(r?.entries)) r.entries = r.entries.filter(e => !e?.command?.reelWatchEndpoint?.adClientParams?.isAd);
    }
    return o;
  };
  // Los datos del primer vídeo vienen dentro de la página, pedidos de la forma normal: si traían anuncios,
  // el vídeo se vuelve a pedir una vez de la forma que no los tiene (ver más abajo).
  let inicial, repedir = null;
  const traeAnuncios = r => !!r && typeof r === 'object' && CLAVES.some(k => k in r);
  Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => inicial, set: v => {
    if (traeAnuncios(v) && v.videoDetails?.videoId) repedir = v.videoDetails.videoId;
    inicial = limpiar(v);
  } });
  JSON.parse = function (...a) { return limpiar(parse.apply(this, a)); };
  Response.prototype.json = function () { return json.call(this).then(limpiar); };

  // Lo que se lee como texto se limpia antes de que lo interprete nadie: las claves cambian de nombre y el reproductor no las ve.
  const DATOS = /\/youtubei\/v1\/(player|get_watch|reel\/reel_item_watch)|\/watch\?|\/playlist\?/;
  const sinClaves = t => t.replace(/"(adPlacements|adSlots|playerAds)"/g, '"no_ads"');
  Response.prototype.text = function () { const url = this.url; return text.call(this).then(t => DATOS.test(url) ? sinClaves(t) : t); };
  const leidas = new WeakMap();
  for (const k of ['response', 'responseText']) {
    const d = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, k);
    if (!d?.get) continue;
    Object.defineProperty(XMLHttpRequest.prototype, k, { ...d, get() {
      const v = d.get.call(this);
      if (typeof v !== 'string' || this.readyState !== 4 || !DATOS.test(this.responseURL)) return v;
      let l = leidas.get(this);
      if (l?.[0] !== v) leidas.set(this, l = [v, sinClaves(v)]);
      return l[1];
    } });
  }

  // YouTube saca de un marco en blanco sus propios fetch y JSON, sin tocar, para saltarse esto: se le dan los de aquí.
  const proteger = n => {
    if (n?.nodeName !== 'IFRAME') return;
    let w;
    try { w = n.contentWindow; if (!w || !w.document) return; } catch { return; }
    try {
      w.fetch = function (...a) { return fetch.apply(window, a); };
      w.Request = Request;
      w.Response = Response;
      w.XMLHttpRequest = XMLHttpRequest;
      w.JSON.parse = JSON.parse;
      w.JSON.stringify = JSON.stringify;
    } catch {}
  };
  const vigilar = (proto, nombre) => {
    const f = proto[nombre];
    if (typeof f !== 'function') return;
    proto[nombre] = function (...a) {
      const r = f.apply(this, a);
      for (const n of a) if (n?.nodeName === 'IFRAME') proteger(n); else if (n?.nodeType === 11) n.childNodes.forEach(proteger);
      return r;
    };
  };
  vigilar(Node.prototype, 'appendChild');
  vigilar(Node.prototype, 'insertBefore');
  vigilar(Element.prototype, 'append');
  vigilar(Element.prototype, 'prepend');

  // 2. Los anuncios metidos dentro del vídeo, que no se pueden quitar de los datos: se pide el vídeo como lo pide
  // la página de un canal, y ahí el servidor no los pone. Si con una forma el vídeo no se deja ver, se prueba la siguiente
  // y, al final, la normal.
  const premium = () => window.ytInitialData?.topbar?.desktopTopbarRenderer?.logo?.topbarLogoRenderer?.iconImage?.iconType === 'YOUTUBE_PREMIUM_LOGO'
    || document.getElementById('masthead')?.getAttribute('logo-type') === 'YOUTUBE_PREMIUM_LOGO';
  // Probado en diciembre de 2026: «eafg» llega sin anuncios y con la misma calidad y subtítulos (pierde las tarjetas
  // del final); como canal, a veces el servidor no lo da; «oaeb» aún los trae, pero queda por si los otros fallan.
  const incrustado = location.pathname.startsWith('/embed/');
  const FORMAS = incrustado ? ['eafg', 'canal'] : ['eafg', 'canal', 'oaeb'];
  let forma = location.hostname === 'www.youtube.com' && !location.href.startsWith('https://www.youtube.com/tv') ? 0 : FORMAS.length;
  // Se cambia una copia: el contexto es el mismo objeto para todas las peticiones de la página.
  const retocar = o => {
    const c = o.context?.client;
    if (!c || forma >= FORMAS.length || !o.playbackContext?.contentPlaybackContext || premium()) return o;
    const propia = incrustado ? c.clientName === 'WEB_EMBEDDED_PLAYER' && 'serializedThirdPartyEmbedConfig' in o : c.clientName === 'WEB' && 'attestationRequest' in o;
    if (!propia) return o;
    const f = FORMAS[forma];
    if (f === 'canal') return { ...o, context: { ...o.context, client: { ...c, clientScreen: 'CHANNEL' } } };
    return { ...o, params: f === 'oaeb' ? 'oAEBogYBLg' : 'eAFgAQ' };
  };
  JSON.stringify = function (v, ...r) {
    if (v && typeof v === 'object' && !Array.isArray(v)) try { v = retocar(v); } catch {}
    return stringify.call(this, v, ...r);
  };

  const jugador = () => document.getElementById('movie_player');
  const enVideo = () => location.pathname === '/watch' || incrustado;
  let atascado = 0, lista = null;
  // Cada vídeo nuevo empieza por la primera forma.
  document.addEventListener('yt-navigate-start', () => { if (forma < FORMAS.length) forma = 0; atascado = 0; repedir = null; });
  // Volver a pedir el vídeo donde iba. Una lista de reproducción se queda sin su panel: se guarda para devolvérselo.
  const volverAPedir = (p, r) => {
    const id = r?.videoDetails?.videoId;
    if (!id) return;
    if (location.search.includes('list=')) lista = document.querySelector('yt-playlist-manager')?.getPlaylistData?.() || null;
    const desde = p.getCurrentTime?.() || r.playerConfig?.playbackStartConfig?.startSeconds || parseInt(new URLSearchParams(location.search).get('t'), 10) || 0;
    // Si no estaba en marcha, se deja preparado sin arrancarlo.
    if ([1, 3].includes(p.getPlayerState?.())) p.loadVideoById(id, desde); else p.cueVideoById(id, desde);
  };
  const revisar = () => {
    const p = jugador();
    if (!enVideo() || !p?.getPlayerResponse) return;
    const r = p.getPlayerResponse(), datos = p.getStatsForNerds?.(), avance = p.getProgressState?.();
    // Anuncio metido en el vídeo: se salta hasta su final, que no es el del vídeo.
    if (datos?.debug_info?.startsWith?.('SSAP, AD')) { if (avance?.duration > 0) p.seekTo?.(avance.duration); return; }
    if (lista && location.search.includes('list=') && p.getPlaylistId?.() == null) {
      const g = document.querySelector('yt-playlist-manager');
      g?.setPlaylistData?.(lista);
      g?.setPlayerPlaybackControlData?.({ playlistPanelRenderer: lista });
      lista = null;
    }
    if (forma >= FORMAS.length || !r) return;
    if (repedir) {
      if (r.videoDetails?.videoId === repedir && !premium()) volverAPedir(p, r);
      repedir = null;
      return;
    }
    // El servidor dice que el vídeo no se puede ver desde ahí.
    const e = r.playabilityStatus, pantalla = e?.errorScreen, motivo = stringify(pantalla?.playerErrorMessageRenderer?.subreason?.runs || pantalla?.playerInterstitialRenderer?.content?.interstitialViewModel?.description?.commandRuns || '');
    const negado = e?.status === 'UNPLAYABLE' && !pantalla?.playerErrorMessageRenderer?.playerCaptchaViewModel && motivo.includes('WEB_PAGE_TYPE_UNKNOWN') && motivo.includes('support.google.com/youtube/answer/3037019');
    // O lo da pero no llega nada que ver.
    // Solo cuenta si está intentando cargar: un vídeo que aún no se ha puesto en marcha no está atascado.
    const parado = datos?.buffer_health_seconds === '0.00 s' && datos?.resolution === '0x0' && p.getPlayerState?.() === 3;
    atascado = parado && !document.hidden ? atascado + 1 : 0;
    if (negado || atascado >= 10) {
      forma++;
      atascado = 0;
      volverAPedir(p, r);
    }
  };
  setInterval(revisar, 1000);

  // 3. Lo que aún se vea en la página.
  const hoja = new CSSStyleSheet();
  hoja.replaceSync(`ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-rich-item-renderer:has(> #content > ytd-ad-slot-renderer), ytd-promoted-sparkles-web-renderer, ytd-display-ad-renderer, ytd-statement-banner-renderer, ytd-companion-slot-renderer,
    ytd-engagement-panel-section-list-renderer[target-id=engagement-panel-ads], ytm-promoted-sparkles-web-renderer, ytmusic-mealbar-promo-renderer, #masthead-ad, #player-ads, .ytp-ad-overlay-container, .ytp-suggested-action,
    ytd-enforcement-message-view-model, tp-yt-paper-dialog:has(ytd-enforcement-message-view-model), body:has(ytd-enforcement-message-view-model) tp-yt-iron-overlay-backdrop { display: none !important; }`);
  document.adoptedStyleSheets.push(hoja);

  // Si aun así se cuela uno de los de siempre, se salta. Los metidos en el vídeo los salta `revisar`:
  // ahí el final del elemento es el del vídeo entero.
  const saltar = e => {
    const p = jugador(), v = e.target;
    if (!p || !p.contains(v) || !p.classList.contains('ad-showing') || p.getStatsForNerds?.()?.debug_info?.startsWith?.('SSAP')) return;
    if (v.duration > 0 && isFinite(v.duration) && v.currentTime < v.duration - .2) v.currentTime = v.duration;
    p.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button')?.click();
  };
  for (const t of ['playing', 'timeupdate', 'durationchange']) document.addEventListener(t, saltar, true);

  // Si aun así sale el aviso, se quita y el vídeo sigue donde estaba.
  // La lista está viva: mirarla no cuesta nada aunque YouTube cambie la página sin parar.
  const avisos = document.getElementsByTagName('ytd-enforcement-message-view-model');
  new MutationObserver(() => {
    const aviso = avisos[0];
    if (!aviso) return;
    const dialogo = aviso.closest('tp-yt-paper-dialog');
    (dialogo || aviso).remove();
    document.querySelector('tp-yt-iron-overlay-backdrop')?.remove();
    document.body?.style.removeProperty('overflow');
    const v = document.querySelector('#movie_player video');
    if (v?.paused && !v.ended) v.play().catch(() => {});
  }).observe(document.documentElement, { childList: true, subtree: true });
})();
