// Gestor de descargas. El botón solo está mientras baja algo o hay algo terminado sin ver.
const bajadas = $('bajadas'), verBajadas = $('ver-bajadas'), filasBajada = new Map();
const VIVAS = ['baja', 'pausa'], FALLOS = { pausa: 'En pausa', fallo: 'Interrumpida', cancelada: 'Cancelada', bloqueada: 'Bloqueada por seguridad' };
const I = { archivo: 'M6 3h8l4 4v14H6zM14 3v4h4', pausa: 'M9 6v12M15 6v12', seguir: 'M8 5l11 7-11 7z', otra: 'M19 12a7 7 0 1 1-2-5M19 4v4h-4' };
// En el menú solo las recientes; todas, en la página de descargas.
const RECIENTES = 8;
let listaBajadas = [], sinVer = false;

const cifra = (n, d) => n.toLocaleString('es', { maximumFractionDigits: d });
const peso = b => { if (b < 1000) return b + ' B'; const i = b < 1e6 ? 0 : b < 1e9 ? 1 : 2, n = b / [1e3, 1e6, 1e9][i]; return cifra(n, i && n < 100 ? 1 : 0) + ' ' + ['KB', 'MB', 'GB'][i]; };
const plazo = s => s < 60 ? Math.max(1, Math.round(s)) + ' s' : s < 3600 ? Math.round(s / 60) + ' min' : cifra(s / 3600, 1) + ' h';
const detalle = d => {
  const van = d.total ? `${peso(d.hechos)} de ${peso(d.total)}` : peso(d.hechos);
  if (d.estado === 'baja') return [van, d.ritmo && peso(d.ritmo) + '/s', d.ritmo && d.total && plazo((d.total - d.hechos) / d.ritmo)].filter(Boolean).join(' · ');
  if (d.estado === 'pausa') return `${d.cola ? 'En cola' : 'En pausa'} · ${van}`;
  return [d.falta ? 'Eliminado' : FALLOS[d.estado] ?? peso(d.total), d.sitio].filter(Boolean).join(' · ');
};

function filaBajada(d) {
  const orden = que => () => enviar('bajada', { que, n: d.n }), viva = VIVAS.includes(d.estado), esta = d.estado === 'lista' && !d.falta;
  const abre = el('button', { className: 'que', disabled: !esta }, dibujo(I.archivo), el('span', {}, el('b', {}, d.nombre), el('small')));
  abre.onclick = orden('abrir');
  const f = el('div', { className: 'bajada ' + d.estado }, abre,
    d.estado === 'baja' ? botonIcono('', 'Pausar', I.pausa, orden('pausar')) : '',
    d.estado === 'pausa' ? botonIcono('', 'Seguir', I.seguir, orden('seguir')) : '',
    esta ? botonIcono('', 'Ver en la carpeta', D.carpeta, orden('carpeta')) : '',
    !viva && !esta && d.repetible && d.estado !== 'bloqueada' ? botonIcono('', 'Reintentar', I.otra, orden('seguir')) : '',
    botonIcono('', viva ? 'Cancelar' : 'Quitar de la lista', P.cerrar[1], orden(viva ? 'cancelar' : 'quitar')),
    viva ? el('div', { className: 'avance' }, el('i')) : '');
  f.classList.toggle('falta', d.falta);
  f.oncontextmenu = e => { e.preventDefault(); e.stopPropagation(); abrirMenuBajada(d.n, e.clientX, e.clientY); };
  return f;
}

function pintarDescargas(l) {
  const antes = new Map(listaBajadas.map(d => [d.n, d.estado])), abierto = bajadas.matches(':popover-open');
  if (!abierto && l.some(d => VIVAS.includes(antes.get(d.n)) && ['lista', 'fallo', 'bloqueada'].includes(d.estado))) sinVer = true;
  const nueva = l.some(d => !antes.has(d.n) && d.estado === 'baja');
  listaBajadas = l;
  window.descargasLlegan?.();
  const recientes = new Set(l.filter(d => !VIVAS.includes(d.estado)).slice(0, RECIENTES).map(d => d.n));
  const vistas = l.filter(d => VIVAS.includes(d.estado) || recientes.has(d.n));
  let cambia = filasBajada.size !== vistas.length;
  for (const n of filasBajada.keys()) if (!vistas.some(d => d.n === n)) { filasBajada.delete(n); cambia = true; }
  for (const d of vistas) {
    const firma = [d.estado, d.falta, d.nombre, d.cola].join();
    let f = filasBajada.get(d.n);
    if (f?.firma !== firma) { f = { firma, nodo: filaBajada(d) }; filasBajada.set(d.n, f); cambia = true; }
    f.nodo.querySelector('small').textContent = detalle(d);
    const a = f.nodo.querySelector('.avance');
    if (a) { a.classList.toggle('sin-total', !d.total); a.firstChild.style.width = d.total ? d.hechos / d.total * 100 + '%' : ''; }
  }
  if (cambia) {
    $('lista-bajadas').replaceChildren(...vistas.length ? vistas.map(d => filasBajada.get(d.n).nodo) : [el('p', {}, 'Sin descargas')]);
    $('limpiar-bajadas').hidden = l.every(d => VIVAS.includes(d.estado));
    if (abierto) { abrirHueco(bajadas); recortarDebajo(bajadas, 0); }
  }
  pintarAnillo();
  if (nueva) avisarBajada();
}

// Al empezar una descarga: el botón salta y la lista se asoma unos segundos.
let cierreBajadas = 0, asomada = false;
function avisarBajada() {
  verBajadas.classList.remove('llega');
  void verBajadas.offsetWidth;
  verBajadas.classList.add('llega');
  if (modo.cfg?.bajadas_asomar === false || document.querySelector(':popover-open')) return;
  asomada = true;
  bajadas.showPopover();
  const esperar = () => { cierreBajadas = setTimeout(() => bajadas.matches(':hover') ? esperar() : bajadas.hidePopover(), 3500); };
  esperar();
}
verBajadas.addEventListener('animationend', e => { if (e.target === verBajadas) verBajadas.classList.remove('llega'); });
bajadas.addEventListener('pointerdown', () => { clearTimeout(cierreBajadas); asomada = false; });

function pintarAnillo() {
  const vivas = listaBajadas.filter(d => VIVAS.includes(d.estado)), sabe = vivas.length && vivas.every(d => d.total);
  const parte = sabe ? vivas.reduce((s, d) => s + d.hechos, 0) / vivas.reduce((s, d) => s + d.total, 0) : .25;
  verBajadas.classList.add('a-la-vista');
  verBajadas.classList.toggle('girando', !sabe && vivas.some(d => d.estado === 'baja'));
  verBajadas.classList.toggle('hecha', !vivas.length && sinVer);
  verBajadas.classList.toggle('sin-anillo', !vivas.length);
  verBajadas.querySelector('circle:last-child').style.strokeDashoffset = vivas.length ? 100 - parte * 100 : 100;
}

// Crece hacia arriba desde el botón, o desde la esquina si la barra no está.
bajadas.addEventListener('beforetoggle', e => {
  if (e.newState !== 'open') return;
  const r = verBajadas.getBoundingClientRect(), seVe = modo.visible && r.width;
  bajadas.style.bottom = (seVe ? innerHeight - r.top + 6 : 10) + 'px';
  bajadas.style[modo.derecha ? 'right' : 'left'] = '10px';
  bajadas.style[modo.derecha ? 'left' : 'right'] = 'auto';
  bajadas.style.maxHeight = Math.min(460, (seVe ? r.top - 6 : innerHeight - 10) - 8) + 'px';
});
bajadas.addEventListener('toggle', e => {
  // Asomarse sola no cuenta como haberla visto.
  if (!asomada) sinVer = false;
  if (e.newState === 'closed') { clearTimeout(cierreBajadas); asomada = false; }
  if (e.newState === 'open') enviar('bajada', { que: 'ver' });
  pintarAnillo();
});
$('limpiar-bajadas').onclick = () => enviar('bajada', { que: 'limpiar' });
$('todas-bajadas').onclick = () => { bajadas.hidePopover(); enviar('bajada', { que: 'todas' }); };
$('pack-pagina').onclick = () => { bajadas.hidePopover(); enviar('pack', { que: 'pagina' }); };

// Clic derecho en una descarga, en el menú o en su página. Va aparte para no cerrar el menú de descargas.
const menuBajada = el('div', { id: 'menu-bajada', className: 'flotante', role: 'menu', popover: 'manual' });
document.body.append(menuBajada);
const QUITAR_BAJADA = 'M7 7l10 10M17 7L7 17', WEB_BAJADA = 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18';
const ENLACE_BAJADA = 'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1';

function accionesBajada(d) {
  const orden = que => () => enviar('bajada', { que, n: d.n }), viva = VIVAS.includes(d.estado), esta = d.estado === 'lista' && !d.falta;
  return [
    esta && ['Abrir', I.archivo, orden('abrir')],
    esta && ['Mostrar en la carpeta', D.carpeta, orden('carpeta')],
    d.estado === 'baja' && !d.cola && ['Pausar', I.pausa, orden('pausar')],
    (d.estado === 'pausa' || d.cola) && [d.cola ? 'Empezar ya' : 'Seguir', I.seguir, orden('seguir')],
    viva && ['Cancelar', P.cerrar[1], orden('cancelar')],
    !viva && !esta && d.repetible && d.estado !== 'bloqueada' && ['Reintentar', I.otra, orden('seguir')],
    null,
    !viva && d.repetible && ['Descargar de nuevo', D.bajar, orden('repetir')],
    d.url && ['Copiar enlace', ENLACE_BAJADA, orden('copiar')],
    d.pagina && ['Ir a la página', WEB_BAJADA, orden('pagina')],
    esta && ['Mover a…', D.mover, orden('mover')],
    null,
    esta && ['Eliminar archivo', PAPELERA, orden('borrar'), true],
    !viva && ['Quitar de la lista', QUITAR_BAJADA, orden('quitar')],
  ].filter(f => f !== false && f !== undefined && f !== '');
}

function abrirMenuBajada(n, x, y) {
  const d = listaBajadas.find(d => d.n === n);
  if (!d) return;
  const filas = accionesBajada(d).filter((f, i, l) => f || (i && l[i - 1] && l.slice(i + 1).some(Boolean)));
  menuBajada.replaceChildren(...filas.map(f => {
    if (!f) return el('hr');
    const [nombre, icono, accion, confirmar] = f, b = el('button', { role: 'menuitem' }, ...dibujo(icono).childNodes, el('span', {}, nombre));
    b.onclick = () => {
      if (confirmar && !b.classList.contains('peligro')) { b.classList.add('peligro'); b.lastChild.textContent = 'Pulsa otra vez para eliminar'; return; }
      cerrarMenuBajada();
      accion();
    };
    return b;
  }));
  if (!menuBajada.matches(':popover-open')) menuBajada.showPopover();
  // Dentro del menú de descargas si está abierto: el hueco de la página es uno solo.
  const caja = bajadas.matches(':popover-open') ? bajadas.getBoundingClientRect() : null, w = menuBajada.offsetWidth, h = menuBajada.offsetHeight;
  const [x0, x1] = caja ? [caja.left, caja.right] : [8, innerWidth - 8];
  menuBajada.style.left = Math.max(x0, Math.min(x, x1 - w)) + 'px';
  menuBajada.style.top = Math.max(8, Math.min(y, innerHeight - h - 8)) + 'px';
  if (caja) {
    const m = menuBajada.getBoundingClientRect(), arriba = Math.min(caja.top, m.top), abajo = Math.max(caja.bottom, m.bottom);
    enviar('hueco', { x: caja.left, y: arriba, ancho: caja.width, alto: abajo - arriba });
  }
  menuBajada.querySelector('button')?.focus();
}

function cerrarMenuBajada() {
  if (!menuBajada.matches(':popover-open')) return;
  menuBajada.hidePopover();
  if (bajadas.matches(':popover-open')) abrirHueco(bajadas);
}
addEventListener('pointerdown', e => { if (!menuBajada.contains(e.target)) cerrarMenuBajada(); }, true);
addEventListener('keydown', e => { if (e.key === 'Escape') cerrarMenuBajada(); }, true);
bajadas.addEventListener('beforetoggle', e => { if (e.newState === 'closed') cerrarMenuBajada(); });
menuBajada.onkeydown = e => {
  const paso = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (!paso) return;
  e.preventDefault();
  const l = [...menuBajada.querySelectorAll('button')], i = l.indexOf(document.activeElement);
  l[(i + paso + l.length) % l.length].focus();
};
function abrirDescargas() { bajadas.togglePopover(); }
