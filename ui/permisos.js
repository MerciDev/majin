// Permisos que piden las webs y sus avisos, sobre la página.
const PERMISO = {
  microfono: ['Micrófono', 'M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3'],
  camara: ['Cámara', 'M3 7h12v10H3zM15 11l6-3v8l-6-3'],
  ubicacion: ['Ubicación', 'M12 21c-4-5-7-8-7-11a7 7 0 0 1 14 0c0 3-3 6-7 11zM12 7.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z'],
  avisos: ['Notificaciones', 'M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4'],
  portapapeles: ['Portapapeles', 'M7 5h10v16H7zM10 3h4v4h-4z'],
  sensores: ['Sensores', 'M4 12h4l2-6 4 12 2-6h4'], descargas: ['Varias descargas', 'M12 4v11M7 11l5 5 5-5M5 20h14'], archivos: ['Editar archivos', 'M6 3h8l4 4v14H6z'],
  autoplay: ['Reproducción automática', 'M8 5.5v13l10-6.5z'], fuentes: ['Fuentes', 'M6 19L12 5l6 14M8 14h8'], midi: ['MIDI', 'M4 6h16v12H4zM9 6v7M15 6v7'], ventanas: ['Ventanas', 'M4 5h11v9H4zM9 14v5h11v-9h-5'],
};
const CRUZ = 'M7 7l10 10M17 7L7 17', permiso = $('permiso'), aviso = $('aviso'), enCola = [];
const nombrePermiso = q => PERMISO[q] ?? [q, PERMISO.sensores[1]];
let pidiendoPermiso = '', avisoActual = null, relojAviso;

// Hay un solo hueco en la página: primero los menús, luego los permisos y al final los avisos.
const libre = () => !document.querySelector(':is(.menu, .flotante:not(#permiso, #aviso, #salida)):popover-open');
function pintarFlotantes() {
  const p = modo.permiso, clave = p ? JSON.stringify(p) : '';
  if (clave !== pidiendoPermiso) {
    pidiendoPermiso = clave;
    if (permiso.matches(':popover-open')) permiso.hidePopover();
    if (p) {
      const dar = como => () => enviar('permiso', { que: 'responder', n: p.n, como }), boton = (t, como, clase = '') => { const b = el('button', { className: clase }, t); b.onclick = dar(como); return b; };
      permiso.replaceChildren(
        el('div', { className: 'quien' }, el('b', {}, p.sitio), botonIcono('', 'Cerrar', CRUZ, dar(''))),
        el('ul', {}, ...[...new Set(p.que)].map(q => { const [n, d] = nombrePermiso(q); return el('li', {}, dibujo(d), n); })),
        el('div', { className: 'respuestas' }, boton('Bloquear', 'no'), boton('Solo esta vez', 'una'), boton('Permitir', 'si', 'si')));
    }
  }
  if (!libre()) { for (const m of [permiso, aviso]) if (m.matches(':popover-open')) m.hidePopover(); return; }
  if (p) {
    if (aviso.matches(':popover-open')) aviso.hidePopover();
    if (!permiso.matches(':popover-open')) permiso.showPopover();
    return;
  }
  if (!avisoActual && enCola.length) {
    const a = avisoActual = enCola.shift();
    aviso.replaceChildren(el('div', { className: 'quien' }, el('b', {}, a.titulo), botonIcono('', 'Cerrar', CRUZ, e => { e.stopPropagation(); acabarAviso(false); })), ...a.texto ? [el('p', {}, a.texto)] : [], ...a.sitio ? [el('small', {}, a.sitio)] : []);
    relojAviso = setTimeout(acabarAviso, a.corto ? 3500 : 8000, false);
  }
  if (avisoActual && !aviso.matches(':popover-open')) aviso.showPopover();
}
function acabarAviso(pulsado) {
  clearTimeout(relojAviso);
  const a = avisoActual;
  avisoActual = null;
  if (aviso.matches(':popover-open')) aviso.hidePopover();
  if (a) enviar('aviso', { n: a.n, id: a.id, pulsado });
}
aviso.onclick = () => acabarAviso(true);
window.avisoLlega = a => { if (enCola.length < 20) enCola.push(a); pintarFlotantes(); };
// Al cerrarse un menú, o al cambiar de tamaño, vuelven a su sitio.
document.addEventListener('toggle', e => { if (e.target.popover) setTimeout(pintarFlotantes, 60); }, true);
addEventListener('resize', () => setTimeout(pintarFlotantes, 200));

let hojaPermisos = null;
window.permisosLlegan = l => {
  if (!hojaPermisos?.isConnected) return;
  const cambiar = (x, valor) => enviar('permiso', { que: 'cambiar', origen: x.origen, permiso: x.que, valor });
  hojaPermisos.replaceChildren(...l.map(x => {
    const llave = el('button', { role: 'switch', className: 'llave', ariaLabel: nombrePermiso(x.que)[0], ariaChecked: x.si }, el('i'));
    llave.onclick = () => cambiar(x, !x.si);
    return el('div', { className: 'ajuste permiso-web' }, el('span', { className: 'nombre' }, x.sitio ?? x.origen), el('span', { className: 'que' }, nombrePermiso(x.que)[0]), llave, botonIcono('', 'Quitar', PAPELERA, () => cambiar(x, null)));
  }), ...l.length ? [] : [el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, 'Ninguna web'))]);
};
function seccionPermisos() {
  hojaPermisos = el('div');
  setTimeout(() => enviar('permiso', { que: 'ver' }));
  return hojaPermisos;
}
