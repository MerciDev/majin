// Gestor de descargas. El botón solo está mientras baja algo o hay algo terminado sin ver.
const bajadas = $('bajadas'), verBajadas = $('ver-bajadas'), filasBajada = new Map();
const VIVAS = ['baja', 'pausa'], FALLOS = { pausa: 'En pausa', fallo: 'Interrumpida', cancelada: 'Cancelada', bloqueada: 'Bloqueada por seguridad' };
const I = { archivo: 'M6 3h8l4 4v14H6zM14 3v4h4', pausa: 'M9 6v12M15 6v12', seguir: 'M8 5l11 7-11 7z', otra: 'M19 12a7 7 0 1 1-2-5M19 4v4h-4' };
let listaBajadas = [], sinVer = false;

const cifra = (n, d) => n.toLocaleString('es', { maximumFractionDigits: d });
const peso = b => { if (b < 1000) return b + ' B'; const i = b < 1e6 ? 0 : b < 1e9 ? 1 : 2, n = b / [1e3, 1e6, 1e9][i]; return cifra(n, i && n < 100 ? 1 : 0) + ' ' + ['KB', 'MB', 'GB'][i]; };
const plazo = s => s < 60 ? Math.max(1, Math.round(s)) + ' s' : s < 3600 ? Math.round(s / 60) + ' min' : cifra(s / 3600, 1) + ' h';
const detalle = d => {
  const van = d.total ? `${peso(d.hechos)} de ${peso(d.total)}` : peso(d.hechos);
  if (d.estado === 'baja') return [van, d.ritmo && peso(d.ritmo) + '/s', d.ritmo && d.total && plazo((d.total - d.hechos) / d.ritmo)].filter(Boolean).join(' · ');
  if (d.estado === 'pausa') return `En pausa · ${van}`;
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
  return f;
}

function pintarDescargas(l) {
  const antes = new Map(listaBajadas.map(d => [d.n, d.estado])), abierto = bajadas.matches(':popover-open');
  if (!abierto && l.some(d => VIVAS.includes(antes.get(d.n)) && ['lista', 'fallo', 'bloqueada'].includes(d.estado))) sinVer = true;
  listaBajadas = l;
  let cambia = filasBajada.size !== l.length;
  for (const n of filasBajada.keys()) if (!l.some(d => d.n === n)) { filasBajada.delete(n); cambia = true; }
  for (const d of l) {
    const firma = [d.estado, d.falta, d.nombre].join();
    let f = filasBajada.get(d.n);
    if (f?.firma !== firma) { f = { firma, nodo: filaBajada(d) }; filasBajada.set(d.n, f); cambia = true; }
    f.nodo.querySelector('small').textContent = detalle(d);
    const a = f.nodo.querySelector('.avance');
    if (a) { a.classList.toggle('sin-total', !d.total); a.firstChild.style.width = d.total ? d.hechos / d.total * 100 + '%' : ''; }
  }
  if (cambia) {
    $('lista-bajadas').replaceChildren(...l.length ? l.map(d => filasBajada.get(d.n).nodo) : [el('p', {}, 'Sin descargas')]);
    $('limpiar-bajadas').hidden = l.every(d => VIVAS.includes(d.estado));
    if (abierto) { abrirHueco(bajadas); recortarDebajo(bajadas, 0); }
  }
  pintarAnillo();
}

function pintarAnillo() {
  const vivas = listaBajadas.filter(d => VIVAS.includes(d.estado)), sabe = vivas.length && vivas.every(d => d.total);
  const parte = sabe ? vivas.reduce((s, d) => s + d.hechos, 0) / vivas.reduce((s, d) => s + d.total, 0) : .25;
  verBajadas.classList.toggle('a-la-vista', !!vivas.length || sinVer || bajadas.matches(':popover-open'));
  verBajadas.classList.toggle('girando', !sabe && vivas.some(d => d.estado === 'baja'));
  verBajadas.classList.toggle('hecha', !vivas.length && sinVer);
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
  sinVer = false;
  if (e.newState === 'open') enviar('bajada', { que: 'ver' });
  pintarAnillo();
});
$('limpiar-bajadas').onclick = () => enviar('bajada', { que: 'limpiar' });
function abrirDescargas() { bajadas.togglePopover(); }
