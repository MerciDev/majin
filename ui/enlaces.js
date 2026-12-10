// Con el botón central o Ctrl, el enlace se abre sin dejar esta página.
(() => {
  const avisar = top === self ? window.ipc && window.ipc.postMessage.bind(window.ipc, 'fondo') : () => top.postMessage('majin:fondo', '*');
  if (!avisar) return;
  const mirar = e => { if (e.isTrusted && !e.shiftKey && (e.button === 1 || !e.button && e.ctrlKey)) avisar(); };
  // Desde un marco el aviso tarda más que el enlace: se adelanta al pulsar.
  for (const t of top === self ? ['auxclick', 'click'] : ['pointerdown', 'auxclick', 'click']) addEventListener(t, mirar, true);
  if (top === self) addEventListener('message', e => { if (e.data === 'majin:fondo') { e.stopImmediatePropagation(); avisar(); } }, true);
})();
