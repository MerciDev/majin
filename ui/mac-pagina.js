// Lo que WebKit no cuenta a Majin: el icono de la web y, en YouTube, la pantalla completa dentro de la ventana.
(() => {
  if (top !== self || !window.ipc) return;
  const decir = window.ipc.postMessage.bind(window.ipc);
  let antes = '';
  const medida = l => /svg/.test(l.type) || l.sizes?.value === 'any' ? 64 : parseInt(l.sizes?.value) || 16;
  const icono = () => {
    if (!/^https?:/.test(location.protocol)) return;
    const l = [...document.querySelectorAll('link[rel~=icon i][href]')].sort((a, b) => Math.abs(64 - medida(a)) - Math.abs(64 - medida(b)))[0];
    const u = l ? l.href : location.origin + '/favicon.ico';
    if (u !== antes) decir('icono:' + (antes = u));
  };
  addEventListener('DOMContentLoaded', () => {
    icono();
    if (document.head) new MutationObserver(icono).observe(document.head, { childList: true, subtree: true, attributes: true, attributeFilter: ['href'] });
  });

  if (!/(^|\.)youtube\.com$/.test(location.hostname)) return;
  let completo = null, previo = '';
  const cambia = () => {
    decir('completa:' + +!!completo);
    for (const t of ['fullscreenchange', 'webkitfullscreenchange']) document.dispatchEvent(new Event(t, { bubbles: true }));
  };
  const salir = () => {
    if (!completo) return Promise.resolve();
    completo.style.cssText = previo;
    completo = null;
    cambia();
    return Promise.resolve();
  };
  const entrar = function () {
    if (completo) completo.style.cssText = previo;
    completo = this;
    previo = this.style.cssText;
    if (this !== document.documentElement && this !== document.body) this.style.cssText += ';position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;max-width:none!important;max-height:none!important;margin:0!important;z-index:2147483647!important;background:#000';
    cambia();
    return Promise.resolve();
  };
  const actual = { configurable: true, get: () => completo }, puede = { configurable: true, get: () => true };
  for (const n of ['requestFullscreen', 'webkitRequestFullscreen', 'webkitRequestFullScreen']) Element.prototype[n] = entrar;
  for (const n of ['exitFullscreen', 'webkitExitFullscreen', 'webkitCancelFullScreen']) Document.prototype[n] = salir;
  for (const n of ['fullscreenElement', 'webkitFullscreenElement', 'webkitCurrentFullScreenElement']) Object.defineProperty(Document.prototype, n, actual);
  for (const n of ['fullscreenEnabled', 'webkitFullscreenEnabled']) Object.defineProperty(Document.prototype, n, puede);
  Object.defineProperty(Document.prototype, 'webkitIsFullScreen', { configurable: true, get: () => !!completo });
})();
