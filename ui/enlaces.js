// Con el botón central o Ctrl, el enlace se abre sin dejar esta página.
(() => {
  const avisar = top === self ? window.ipc && window.ipc.postMessage.bind(window.ipc, 'fondo') : () => top.postMessage('majin:fondo', '*');
  if (!avisar) return;
  const mirar = e => { if (e.isTrusted && !e.shiftKey && (e.button === 1 || !e.button && e.ctrlKey)) avisar(); };
  // Desde un marco el aviso tarda más que el enlace: se adelanta al pulsar.
  for (const t of top === self ? ['auxclick', 'click'] : ['pointerdown', 'auxclick', 'click']) addEventListener(t, mirar, true);
  if (top === self) addEventListener('message', e => { if (e.data === 'majin:fondo') { e.stopImmediatePropagation(); avisar(); } }, true);
})();

// Las ventanas que una web abre para imprimir (en blanco, un blob o un PDF) tienen que seguir unidas a ella.
// Con tamaño, Majin las abre encima de la pestaña con su ventana de verdad, y la web puede escribir en ella e imprimirla.
(() => {
  const abrir = window.open;
  if (typeof abrir !== 'function') return;
  const imprimible = u => {
    const t = String(u ?? '').trim();
    return !t || /^(about:|blob:|data:|javascript:)/i.test(t) || /\.pdf(?:[?#]|$)|print|imprim/i.test(t);
  };
  window.open = function (url, nombre, rasgos) {
    let r = rasgos == null ? '' : String(rasgos);
    if (imprimible(url) && !/\b(width|height)\s*=/i.test(r)) r = (r ? r + ',' : '') + 'width=900,height=700';
    return abrir.call(this, url, nombre, r);
  };
})();
