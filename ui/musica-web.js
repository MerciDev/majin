// Música: cuenta a Majin qué suena (con carátula y tiempo) y, en Spotify, quita los anuncios.
(() => {
  const SITIOS = ['open.spotify.com', 'music.youtube.com', 'music.apple.com', 'www.deezer.com', 'soundcloud.com', 'listen.tidal.com'];
  if (top !== self || !window.ipc || !SITIOS.includes(location.hostname)) return;
  const SIN_ANUNCIOS = "SIN_ANUNCIOS" === true, spotify = location.hostname === 'open.spotify.com';
  const base = window.MediaSession && MediaSession.prototype, ordenes = {};
  let medio = null, posicion = null, antes = '', caratula = { url: '', datos: '' };
  // Hojas adoptadas: la web no las ve en su DOM ni las borra al montarse.
  const poner = css => { try { const h = new CSSStyleSheet(); h.replaceSync(css); document.adoptedStyleSheets = [...document.adoptedStyleSheets, h]; } catch {} };

  // --- Anuncios de Spotify: sin pedirlos, sin verlos y, si alguno llega, sin oírlo.
  if (spotify && SIN_ANUNCIOS) {
    const ANUNCIO = /\/ad-logic\/|\/ads\/|\/ad-tracking|doubleclick\.net|googlesyndication|adeventtracker|\/gabo-receiver-service\/[^?]*ad/i;
    const vacio = () => new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } });
    const pedir = window.fetch;
    window.fetch = function (r, ...m) {
      const u = typeof r === 'string' ? r : r?.url ?? '';
      return ANUNCIO.test(u) ? Promise.resolve(vacio()) : pedir.call(this, r, ...m);
    };
    const abrir = XMLHttpRequest.prototype.open, mandar = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function (m, u, ...r) { this.majinAnuncio = ANUNCIO.test(String(u)); return abrir.call(this, m, u, ...r); };
    XMLHttpRequest.prototype.send = function (...r) {
      if (!this.majinAnuncio) return mandar.apply(this, r);
      Object.defineProperties(this, { readyState: { value: 4 }, status: { value: 200 }, responseText: { value: '{}' }, response: { value: '{}' } });
      setTimeout(() => { this.onreadystatechange?.(); this.onload?.(); this.dispatchEvent(new Event('load')); this.dispatchEvent(new Event('loadend')); });
    };
    const estilo = document.createElement('style');
    estilo.textContent = `[data-testid="billboard-ad"], [data-testid="embedded-ad"],
      [data-testid="leaderboard-ad-element"], [data-testid="hpto-ad"], [aria-label="Advertisement" i], [aria-label="Anuncio" i], .ad-container, iframe[src*="doubleclick"] { display: none !important; }`;
    poner(estilo.textContent);
  }

  // Spotify pide 800 px: en un panel estrecho se queda solo con lo principal.
  if (spotify) {
    const estrecho = document.createElement('style');
    estrecho.textContent = `@media (max-width: 560px) {
      html, body { min-width: 0 !important; }
      #Desktop_LeftSidebar_Id, #Desktop_PanelContainer_Id { display: none !important; }
      [style*="--left-sidebar-width"] { --left-sidebar-width: 0 !important; --panel-width: 0 !important; }
      div:has(> #main-view) { grid-template-columns: 0 minmax(0, 1fr) 0 !important; }
      div:has(> #main-view) > :not(#main-view, #global-nav-bar, [id*="Sidebar"]) { min-width: 0 !important; max-width: 100% !important; }
      footer, aside, [data-testid="now-playing-bar"] { min-width: 0 !important; } }`;
    poner(estrecho.textContent);
  }

  // Un anuncio que se cuela: callado y saltado hasta el final.
  const esAnuncio = () => {
    if (!spotify) return false;
    const t = navigator.mediaSession?.metadata?.title || '';
    const ancla = document.querySelector('[data-testid="context-item-info-title"] a, [data-testid="context-item-link"]');
    return /^(advertisement|anuncio|publicidad|spotify)$/i.test(t.trim()) || /\/ad\/|adclick|ads\./.test(ancla?.href || '')
      || !!document.querySelector('[data-testid="context-item-info-ad-subtitle"], [data-testid="ad-link"]');
  };
  let callando = false;
  const vigilarAnuncio = () => {
    if (!SIN_ANUNCIOS || !medio) return;
    const ahora = esAnuncio();
    if (ahora) {
      medio.muted = true;
      if (medio.duration > 0 && isFinite(medio.duration)) try { medio.currentTime = Math.max(0, medio.duration - .1); } catch {}
      document.querySelector('[data-testid="control-button-skip-forward"]:not([disabled])')?.click();
    } else if (callando) medio.muted = false;
    callando = ahora;
  };

  // --- Lo que suena.
  const leerCaratula = async url => {
    if (!url || url === caratula.url) return;
    caratula = { url, datos: '' };
    try {
      const b = await (await fetch(url, { credentials: 'omit' })).blob();
      if (b.size > 200_000 || !b.type.startsWith('image/')) return;
      const r = new FileReader();
      r.onload = () => { if (caratula.url === url) { caratula.datos = r.result; contar(true); } };
      r.readAsDataURL(b);
    } catch {}
  };
  const contar = (forzar = false) => {
    vigilarAnuncio();
    const m = navigator.mediaSession?.metadata;
    const arte = [...(m?.artwork ?? [])].sort((a, b) => parseInt(a.sizes) - parseInt(b.sizes));
    leerCaratula((arte.find(a => parseInt(a.sizes) >= 200) ?? arte.at(-1))?.src);
    const dur = posicion?.duration ?? medio?.duration, pos = posicion ? posicion.position + (posicion.rate || 1) * (posicion.suena ? (performance.now() - posicion.cuando) / 1000 : 0) : medio?.currentTime;
    const e = {
      titulo: callando ? '' : m?.title ?? '', artista: callando ? '' : m?.artist ?? '', album: m?.album ?? '', caratula: callando ? '' : caratula.datos,
      suena: !!medio && !medio.paused, antes: !!ordenes.previoustrack, sigue: !!ordenes.nexttrack, anuncio: callando,
      duracion: isFinite(dur) && dur > 0 ? Math.round(dur * 10) / 10 : 0, posicion: isFinite(pos) ? Math.round(Math.min(pos, dur || pos) * 10) / 10 : 0,
    };
    const t = JSON.stringify(e);
    // La posición avanza sola en la barra: se repite cada pocos segundos por si se desvía.
    const clave = JSON.stringify({ ...e, posicion: 0 });
    if (forzar || clave !== antes || performance.now() - (contar.cuando ?? 0) > 5000) {
      antes = clave;
      contar.cuando = performance.now();
      window.ipc.postMessage('musica:' + t);
    }
  };
  if (base) {
    const ponerPos = base.setPositionState;
    if (ponerPos) base.setPositionState = function (s) {
      posicion = s ? { ...s, cuando: performance.now(), suena: !!medio && !medio.paused } : null;
      try { return ponerPos.call(this, s); } finally { contar(); }
    };
    const poner = base.setActionHandler;
    base.setActionHandler = function (que, f) { ordenes[que] = f; return poner.call(this, que, f); };
  }
  const oir = e => {
    if (!(e.target instanceof HTMLMediaElement)) return;
    if (e.type === 'playing' || !medio) medio = e.target;
    if (posicion) posicion = { ...posicion, position: e.target.currentTime, cuando: performance.now(), suena: !e.target.paused };
    if (e.target === medio) contar();
  };
  const TIPOS = ['playing', 'pause', 'ended', 'durationchange', 'seeked', 'loadedmetadata'];
  for (const t of TIPOS) document.addEventListener(t, oir, true);
  const tocar = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    if (!this.majinMusica) { this.majinMusica = true; for (const t of TIPOS) this.addEventListener(t, oir); }
    return tocar.call(this);
  };
  setInterval(() => { if (medio && !medio.paused) contar(); else vigilarAnuncio(); }, 1000);

  // Saltar a un punto desde la barra.
  document.addEventListener('majin-medio', e => {
    const s = e.detail?.saltar;
    if (typeof s !== 'number' || !(s >= 0 && s <= 1)) return;
    const dur = posicion?.duration ?? medio?.duration;
    if (!(dur > 0)) return;
    if (ordenes.seekto) ordenes.seekto({ action: 'seekto', seekTime: s * dur });
    else if (medio) medio.currentTime = s * dur;
    setTimeout(() => contar(true), 300);
  });
})();
