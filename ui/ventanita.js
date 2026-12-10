// Las extensiones preguntan por la pestaña activa y el motor les daría su propia ventana.
(() => {
  if (window !== top || !window.ipc) return;
  const avisar = t => window.ipc.postMessage(t), activa = "ACTIVA", api = window.chrome && chrome.tabs;
  const entregar = (r, fin) => { if (typeof fin !== 'function') return r; r.then(fin); };
  if (api) {
    const buscar = api.query.bind(api), propia = t => (t.url || '').startsWith('chrome-extension://' + chrome.runtime.id);
    const sin = u => (u || '').split('#')[0];
    const actual = l => {
      const otras = l.filter(t => !propia(t));
      return otras.find(t => sin(t.url) === sin(activa)) || otras.filter(t => t.title !== 'Barra').sort((a, b) => (b.lastAccessed || 0) - (a.lastAccessed || 0))[0];
    };
    api.query = (q, fin) => entregar(q && q.active ? buscar({}).then(l => [actual(l)].filter(Boolean)) : buscar(q || {}), fin);
    api.create = (o, fin) => {
      const url = new URL((o && o.url) || 'about:blank', location.href).href;
      avisar('abrir:' + url);
      return entregar(Promise.resolve({ id: -1, url }), fin);
    };
  }
  if (window.chrome && chrome.runtime && chrome.runtime.openOptionsPage) {
    chrome.runtime.openOptionsPage = fin => {
      const m = chrome.runtime.getManifest(), p = (m.options_ui && m.options_ui.page) || m.options_page;
      if (p) avisar('abrir:' + chrome.runtime.getURL(p));
      return entregar(Promise.resolve(), fin);
    };
  }
  window.close = () => avisar('cerrar');
  addEventListener('keydown', e => { if (e.key === 'Escape' && !e.defaultPrevented) avisar('cerrar'); });

  // Tamaño justo del contenido, como en Chrome.
  let antes = '', pedido = 0;
  const medir = () => {
    pedido = 0;
    const h = document.documentElement, b = document.body;
    if (!b) return;
    const s = h.style, [w0, h0] = [s.width, s.height];
    s.width = 'min-content';
    const w = Math.min(800, Math.ceil(Math.max(h.offsetWidth, b.scrollWidth)));
    s.width = w + 'px';
    s.height = 'min-content';
    const c = getComputedStyle(b), alto = Math.min(600, Math.ceil(Math.max(h.offsetHeight, b.offsetHeight + parseFloat(c.marginTop) + parseFloat(c.marginBottom))));
    s.width = w0;
    s.height = h0;
    const t = `talla:${w}:${alto}`;
    if (w >= 60 && alto >= 40 && t !== antes) avisar(antes = t);
  };
  const pronto = () => { pedido ||= requestAnimationFrame(medir); };
  addEventListener('DOMContentLoaded', () => {
    new MutationObserver(pronto).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
    new ResizeObserver(pronto).observe(document.body);
    pronto();
  });
  addEventListener('load', pronto);
})();
