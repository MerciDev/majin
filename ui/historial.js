// Página de historial: lo visitado por días, con buscador y borrado.
const QUITAR_VISITA = 'M7 7l10 10M17 7L7 17';
const BORRAR_DESDE = [['Última hora', 3600], ['Hoy', -1], ['Últimos 7 días', 7 * 86400], ['Todo', 0]];
let hojaHistorial = null, buscaHistorial = '', cuantasHistorial = 300, relojBusca;

const pedirHistorial = () => enviar('historial', { que: 'ver', busca: buscaHistorial, n: cuantasHistorial });
const borrarHistorial = (como, mas) => enviar('historial', { que: 'borrar', como, busca: buscaHistorial, n: cuantasHistorial, ...mas });

function diaDe(s) {
  const d = new Date(s * 1000), hoy = new Date();
  const dias = Math.round((new Date(hoy.toDateString()) - new Date(d.toDateString())) / 864e5);
  if (dias === 0) return 'Hoy';
  if (dias === 1) return 'Ayer';
  const t = d.toLocaleDateString('es', { weekday: 'long', day: 'numeric', month: 'long', ...(d.getFullYear() !== hoy.getFullYear() ? { year: 'numeric' } : {}) });
  return t[0].toUpperCase() + t.slice(1);
}

function abrirHistorial() {
  [buscaHistorial, cuantasHistorial] = ['', 300];
  const busca = el('input', { type: 'search', placeholder: 'Buscar en el historial', ariaLabel: 'Buscar en el historial', spellcheck: false });
  busca.oninput = () => { clearTimeout(relojBusca); relojBusca = setTimeout(() => { buscaHistorial = busca.value; cuantasHistorial = 300; pedirHistorial(); }, 150); };
  const menuBorrar = el('div', { className: 'borrar-desde', hidden: true }, ...BORRAR_DESDE.map(([t, s]) => {
    const b = el('button', {}, t);
    b.onclick = () => {
      if (s === 0 && b.textContent === t) { b.textContent = 'Pulsa otra vez para borrar todo'; return; }
      const desde = s === -1 ? Math.ceil((Date.now() - new Date(new Date().toDateString())) / 1000) : s;
      menuBorrar.hidden = true;
      borrarHistorial('desde', { segundos: desde });
    };
    return b;
  }));
  const borrar = el('button', { className: 'caja elegir' }, dibujo(PAPELERA), 'Borrar');
  borrar.onclick = () => {
    menuBorrar.hidden = !menuBorrar.hidden;
    for (const [i, b] of [...menuBorrar.children].entries()) b.textContent = BORRAR_DESDE[i][0];
  };
  hojaHistorial = el('div', { className: 'lista-historial' }, el('p', { className: 'vacio' }, 'Cargando…'));
  $('contenido').replaceChildren(
    el('div', { className: 'titulo' }, el('h1', {}, 'Historial'), el('div', { className: 'borrar-historial' }, borrar, menuBorrar)),
    el('label', { className: 'caja busca-historial' }, dibujo('M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20'), busca),
    hojaHistorial);
  pedirHistorial();
  busca.focus();
}

function cerrarHistorial() { hojaHistorial = null; clearTimeout(relojBusca); }

window.historialLlega = ({ filas, iconos, mas }) => {
  if (!hojaHistorial?.isConnected) return;
  const arriba = $('contenido').scrollTop;
  if (!filas.length) return hojaHistorial.replaceChildren(el('p', { className: 'vacio' }, buscaHistorial ? 'Sin resultados' : 'Sin historial'));
  const grupos = new Map();
  for (const f of filas) {
    const d = diaDe(f.ultima);
    if (!grupos.has(d)) grupos.set(d, []);
    grupos.get(d).push(f);
  }
  const fila = f => {
    const cara = iconos[f.sitio] ? el('img', { src: 'data:image/png;base64,' + iconos[f.sitio], alt: '' }) : el('i', {}, (f.sitio || '?')[0].toUpperCase());
    const ir = el('button', { className: 'ir' }, cara, el('span', {}, f.titulo || f.url, el('small', {}, f.sitio || f.url)));
    ir.dataset.globo = f.url;
    ir.onclick = () => enviar('abrir', { texto: f.url });
    const hora = el('time', {}, new Date(f.ultima * 1000).toLocaleTimeString('es', { hour: '2-digit', minute: '2-digit' }));
    return el('div', { className: 'visita' }, hora, ir, el('div', { className: 'botones' },
      botonIcono('', 'Quitar todo de ' + (f.sitio || 'este sitio'), PAPELERA, () => borrarHistorial('sitio', { sitio: f.sitio })),
      botonIcono('', 'Quitar', QUITAR_VISITA, () => borrarHistorial('url', { url: f.url }))));
  };
  const secciones = [...grupos].map(([d, l]) => el('section', {}, el('h2', {}, d), el('div', { className: 'tarjeta' }, ...l.map(fila))));
  if (mas) {
    const b = el('button', { className: 'caja elegir mas-historial' }, 'Ver más');
    b.onclick = () => { cuantasHistorial += 300; pedirHistorial(); };
    secciones.push(b);
  }
  hojaHistorial.replaceChildren(...secciones);
  $('contenido').scrollTop = arriba;
};
