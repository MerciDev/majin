// Lo propio de macOS en la barra.
{
  const luces = document.createElement('nav');
  luces.className = 'luces';
  for (const op of ['salir', 'minimizar', 'maximizar']) luces.append(document.querySelector(`#ventana [data-op=${op}]`));
  document.querySelector('header > nav').prepend(luces);

  const tecla = t => t === 'F9' ? '⇧ ⌘ R' : t === 'F11' ? '⌃ ⌘ F' : /Tab/.test(t) ? t.replace('Ctrl', '⌃').replace('Mayús', '⇧') : t.replace('Ctrl', '⌘').replace('Mayús', '⇧');
  for (const k of principal.querySelectorAll('kbd')) k.textContent = tecla(k.textContent).replace('⇧+Q', 'Q').replaceAll('+', ' ');
  principal.querySelector('[data-orden=salir] kbd').textContent = '⌘ Q';
  // Como en Safari.
  principal.querySelector('[data-orden=ventana] kbd').textContent = '⌘ N';
  principal.querySelector('[data-orden=privada] kbd').textContent = '⌘ ⇧ N';
  principal.querySelector('[data-orden=historial] kbd').textContent = '⌘ Y';
  principal.querySelector('[data-orden=marcadores] kbd').textContent = '⌘ ⇧ O';
  principal.querySelector('[data-orden=tareas]').remove();
  const quitar = (l, f) => { const i = l.findIndex(f); if (i >= 0) l.splice(i, 1); };
  for (const n of ['Extensiones', 'Control por IA']) quitar(SECCIONES, s => s[0] === n);
  for (const c of ['modo_juego', 'reserva_mb', 'gpu']) quitar(SECCIONES[0][2].Rendimiento, f => f[1] === c);
  for (const [, , grupos] of SECCIONES) for (const l of Object.values(grupos)) for (const f of l) {
    if (f[0] === 'tecla') f[2] = f[1] === 'Salir' ? '⌘ Q' : f[1] === 'Nueva ventana' ? '⌘ N' : tecla(f[2]);
    if (f[1] === 'saltar_dormidas') f[2] = f[2].replace('Ctrl+Tab', '⌃ Tab');
  }
  $('abrir-sitio').ariaLabel = 'Esta web';

  // El menú de WebKit solo hace falta al escribir.
  // En macOS llega al pulsar y no al soltar: abierto ya, al soltar se cerraría.
  addEventListener('contextmenu', e => {
    if (!e.isTrusted || e.target.closest('input, textarea')) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const { target, clientX, clientY } = e;
    let hecho = false;
    const abrir = () => {
      if (hecho) return;
      hecho = true;
      setTimeout(() => target.isConnected && target.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX, clientY, button: 2 })));
    };
    addEventListener('pointerup', abrir, { capture: true, once: true });
  }, true);

  // Antes de Safari 26 los menús no saben colocarse junto a su botón.
  if (!CSS.supports('position-area', 'bottom')) {
    const junto = (m, b, margen, izquierda) => {
      const r = b.getBoundingClientRect(), t = m.getBoundingClientRect();
      const x = izquierda ? r.right - t.width : r.left + t.width > innerWidth - 8 ? r.right - t.width : r.left;
      const y = r.bottom + margen + t.height > innerHeight - 8 && r.top > t.height ? r.top - margen - t.height : r.bottom + margen;
      m.style.margin = 0;
      m.style.left = Math.max(8, x) + 'px';
      m.style.top = Math.max(8, y) + 'px';
    };
    let pulsado = null;
    addEventListener('pointerdown', e => { pulsado = e.target.closest?.('button') ?? pulsado; }, true);
    addEventListener('beforetoggle', e => {
      const m = e.target;
      if (e.newState !== 'open') return;
      const b = m.id === 'principal' ? $('puntos') : m.id === 'sitio' ? $('abrir-sitio') : m.matches('.opciones') ? pulsado : null;
      if (b) queueMicrotask(() => junto(m, b, m.id === 'sitio' ? 8 : m.id === 'principal' ? 6 : 4, m.matches('.opciones')));
    }, true);
  }
}
