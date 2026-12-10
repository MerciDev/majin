// YouTube sin anuncios: se quitan de los datos del vídeo antes de que los lea el reproductor.
(() => {
  if (!/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) return;
  const CLAVES = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const quitar = r => { if (r && typeof r === 'object') for (const k of CLAVES) if (k in r) delete r[k]; };
  const limpiar = o => {
    if (!o || typeof o !== 'object') return o;
    for (const r of Array.isArray(o) ? o.slice(0, 10) : [o]) {
      quitar(r);
      quitar(r?.playerResponse);
      if (Array.isArray(r?.entries)) r.entries = r.entries.filter(e => !e?.command?.reelWatchEndpoint?.adClientParams?.isAd);
    }
    return o;
  };
  let inicial;
  Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => inicial, set: v => { inicial = limpiar(v); } });
  const { parse } = JSON, { json } = Response.prototype;
  JSON.parse = function (...a) { return limpiar(parse.apply(this, a)); };
  Response.prototype.json = function () { return json.call(this).then(limpiar); };

  const hoja = new CSSStyleSheet();
  hoja.replaceSync(`ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-rich-item-renderer:has(> #content > ytd-ad-slot-renderer), ytd-promoted-sparkles-web-renderer, ytd-display-ad-renderer, ytd-statement-banner-renderer, ytd-companion-slot-renderer,
    ytd-engagement-panel-section-list-renderer[target-id=engagement-panel-ads], ytm-promoted-sparkles-web-renderer, ytmusic-mealbar-promo-renderer, #masthead-ad, #player-ads, .ytp-ad-overlay-container, .ytp-suggested-action { display: none !important; }`);
  document.adoptedStyleSheets.push(hoja);

  // Si aun así se cuela alguno, se salta.
  const saltar = e => {
    const p = document.getElementById('movie_player'), v = e.target;
    if (!p || !p.contains(v) || !p.classList.contains('ad-showing')) return;
    if (v.duration > 0 && isFinite(v.duration) && v.currentTime < v.duration - .2) v.currentTime = v.duration;
    p.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button')?.click();
  };
  for (const t of ['playing', 'timeupdate', 'durationchange']) document.addEventListener(t, saltar, true);
})();
