// Página de descargas: todas las guardadas por días, con buscador, filtros y lo que se sabe de cada una.
const ESTADOS_BAJADA = [['', 'Todas'], ['curso', 'En curso'], ['lista', 'Completadas'], ['fallo', 'Fallidas'], ['falta', 'Eliminadas']];
const TIPOS_BAJADA = {
  Documentos: 'M6 3h8l4 4v14H6zM14 3v4h4M9 13h6M9 17h4', 'Imágenes': 'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9v.01', 'Vídeos': 'M4 6h12v12H4zM16 10l4-2v8l-4-2',
  'Música': 'M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z', Comprimidos: 'M6 3h12v18H6zM11 3v2h2v2h-2v2h2v2h-2v3',
  Programas: 'M4 5h16v14H4zM4 9h16M8 13l2 2-2 2', Otros: I.archivo,
};
let hojaBajadas = null, buscaBajadas = '', estadoBajadas = '', tipoBajadas = '', sitioBajadas = '', filtrosBajadas = null;
const filasPagina = new Map();

const estadoDe = d => d.falta ? 'falta' : VIVAS.includes(d.estado) ? 'curso' : d.estado === 'lista' ? 'lista' : 'fallo';

function abrirPaginaDescargas() {
  [buscaBajadas, estadoBajadas, tipoBajadas, sitioBajadas] = ['', '', '', ''];
  filasPagina.clear();
  const busca = el('input', { type: 'search', placeholder: 'Buscar por nombre, web o dirección', ariaLabel: 'Buscar en las descargas', spellcheck: false });
  busca.oninput = () => { buscaBajadas = busca.value; pintarPaginaDescargas(); };
  const carpeta = el('button', { className: 'caja elegir' }, dibujo(D.carpeta), 'Abrir carpeta');
  carpeta.onclick = () => enviar('bajada', { que: 'carpeta_abrir' });
  const limpiar = el('button', { className: 'caja elegir' }, dibujo(PAPELERA), 'Limpiar lista');
  limpiar.onclick = () => {
    if (!limpiar.classList.contains('peligro')) { limpiar.classList.add('peligro'); limpiar.lastChild.textContent = 'Pulsa otra vez'; return; }
    limpiar.classList.remove('peligro');
    limpiar.lastChild.textContent = 'Limpiar lista';
    enviar('bajada', { que: 'limpiar' });
  };
  limpiar.onblur = () => { limpiar.classList.remove('peligro'); limpiar.lastChild.textContent = 'Limpiar lista'; };
  const enlaces = el('button', { className: 'caja elegir' }, dibujo(ENLACE_PACK), 'Añadir enlaces');
  enlaces.onclick = () => abrirPack();
  const ajustes = botonIcono('', 'Ajustes de descargas', 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4', () => {
    seccion = SECCIONES.findIndex(s => s[0] === 'Descargas');
    enviar('ajustes');
  });
  filtrosBajadas = el('div', { className: 'filtros-bajadas' });
  hojaBajadas = el('div', { className: 'lista-historial' });
  $('contenido').replaceChildren(
    el('div', { className: 'titulo' }, el('h1', {}, 'Descargas'), el('div', { className: 'botones-bajadas' }, enlaces, carpeta, limpiar, ajustes)),
    el('label', { className: 'caja busca-historial' }, dibujo('M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20'), busca),
    filtrosBajadas, hojaBajadas);
  enviar('bajada', { que: 'ver' });
  pintarPaginaDescargas();
  pack = null;
  if (packLista) abrirPack(); else busca.focus();
}

function cerrarPaginaDescargas() { hojaBajadas = filtrosBajadas = pack = null; filasPagina.clear(); }
window.descargasLlegan = () => pintarPaginaDescargas();

// Una fila de pastillas: pulsar la elegida la quita.
function pastillas(opciones, actual, poner) {
  return el('div', { className: 'pastillas' }, ...opciones.map(([v, nombre, icono]) => {
    const b = el('button', { ariaPressed: v === actual }, ...(icono ? [dibujo(icono)] : []), nombre);
    b.onclick = () => { poner(v === actual && v ? '' : v); pintarPaginaDescargas(); };
    return b;
  }));
}

function pintarFiltros() {
  const tipos = Object.keys(TIPOS_BAJADA).filter(t => listaBajadas.some(d => d.tipo === t));
  filtrosBajadas.replaceChildren(
    pastillas(ESTADOS_BAJADA, estadoBajadas, v => { estadoBajadas = v; }),
    tipos.length > 1 ? pastillas(tipos.map(t => [t, t, TIPOS_BAJADA[t]]), tipoBajadas, v => { tipoBajadas = v; }) : '',
    sitioBajadas ? pastillas([[sitioBajadas, sitioBajadas, QUITAR_BAJADA]], sitioBajadas, () => { sitioBajadas = ''; }) : '');
}

function filaPagina(d) {
  const orden = que => () => enviar('bajada', { que, n: d.n }), esta = d.estado === 'lista' && !d.falta, viva = VIVAS.includes(d.estado);
  const nombre = el('button', { className: 'ir', disabled: !esta }, el('span', { className: 'cara' }, dibujo(TIPOS_BAJADA[d.tipo] || I.archivo)),
    el('span', {}, el('b', {}, d.nombre), el('small', { className: 'estado' })));
  nombre.dataset.globo = d.ruta;
  nombre.onclick = orden('abrir');
  const sitio = d.sitio ? el('button', { className: 'sitio' }, d.sitio) : '';
  if (sitio) sitio.onclick = () => { sitioBajadas = d.sitio; pintarPaginaDescargas(); };
  const enlace = d.url ? el('small', { className: 'url' }, d.url) : '';
  if (enlace) enlace.dataset.globo = d.url;
  const mas = botonIcono('', 'Más', 'M5 12h.01M12 12h.01M19 12h.01', () => { const r = mas.getBoundingClientRect(); abrirMenuBajada(d.n, r.left, r.bottom + 4); });
  const f = el('div', { className: 'visita bajada-pagina ' + d.estado },
    el('time'), nombre,
    el('div', { className: 'origen' }, sitio, enlace),
    el('div', { className: 'botones' },
      viva && d.estado === 'baja' && !d.cola ? botonIcono('', 'Pausar', I.pausa, orden('pausar')) : '',
      viva && (d.estado === 'pausa' || d.cola) ? botonIcono('', 'Seguir', I.seguir, orden('seguir')) : '',
      esta ? botonIcono('', 'Mostrar en la carpeta', D.carpeta, orden('carpeta')) : '',
      d.url ? botonIcono('', 'Copiar enlace', ENLACE_BAJADA, orden('copiar')) : '',
      mas),
    viva ? el('div', { className: 'avance' }, el('i')) : '');
  f.classList.toggle('falta', d.falta);
  f.oncontextmenu = e => { e.preventDefault(); e.stopPropagation(); abrirMenuBajada(d.n, e.clientX, e.clientY); };
  return f;
}

function pintarPaginaDescargas() {
  if (!hojaBajadas?.isConnected) return;
  pintarFiltros();
  const t = buscaBajadas.trim().toLowerCase();
  const l = listaBajadas.filter(d => (!estadoBajadas || estadoDe(d) === estadoBajadas) && (!tipoBajadas || d.tipo === tipoBajadas) && (!sitioBajadas || d.sitio === sitioBajadas)
    && (!t || [d.nombre, d.sitio, d.url, d.pagina, d.ruta].join(' ').toLowerCase().includes(t)));
  for (const n of filasPagina.keys()) if (!listaBajadas.some(d => d.n === n)) filasPagina.delete(n);
  const grupos = new Map();
  for (const d of l) {
    const firma = [d.estado, d.falta, d.nombre, d.cola, d.ruta, d.url].join();
    let f = filasPagina.get(d.n);
    if (f?.firma !== firma) { f = { firma, nodo: filaPagina(d) }; filasPagina.set(d.n, f); }
    const n = f.nodo, cuando = (d.fin || d.n) / 1000;
    n.querySelector('time').textContent = new Date(cuando * 1000).toLocaleTimeString('es', { hour: '2-digit', minute: '2-digit' });
    n.querySelector('.estado').textContent = detalle(d).replace(' · ' + d.sitio, '');
    const a = n.querySelector('.avance');
    if (a) { a.classList.toggle('sin-total', !d.total); a.firstChild.style.width = d.total ? d.hechos / d.total * 100 + '%' : ''; }
    const dia = diaDe(cuando);
    if (!grupos.has(dia)) grupos.set(dia, []);
    grupos.get(dia).push(n);
  }
  const arriba = $('contenido').scrollTop;
  hojaBajadas.replaceChildren(...l.length
    ? [...grupos].map(([dia, filas]) => el('section', {}, el('h2', {}, dia), el('div', { className: 'tarjeta' }, ...filas)))
    : [el('p', { className: 'vacio' }, listaBajadas.length ? 'Sin resultados' : 'Sin descargas')]);
  $('contenido').scrollTop = arriba;
}

// Packs de enlaces: se pegan (o se sacan de la página), se elige qué bajar y entra poco a poco en la cola.
const ENLACE_PACK = 'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1';
let pack = null, packLista = null, packElegidos = new Set(), packFiltro = '', packEnCola = 0;
const ordenPack = (a, b) => (a.carpeta + '/' + a.nombre).localeCompare(b.carpeta + '/' + b.nombre, 'es', { numeric: true });

function abrirPack() {
  if (pack) { pack.n.remove(); pack = null; return; }
  const texto = el('textarea', { placeholder: 'Enlaces', ariaLabel: 'Enlaces del pack', spellcheck: false, rows: 3 });
  const leer = el('button', { className: 'caja elegir' }, dibujo('M5 12l5 5L20 7'), 'Leer');
  leer.onclick = () => { if (texto.value.trim()) { packEsperando(); enviar('pack', { que: 'texto', texto: texto.value }); } };
  texto.onkeydown = e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) leer.click(); };
  const lista = el('div', { className: 'lista-pack' }), pie = el('div', { className: 'pie-pack' });
  pack = { texto, lista, pie, n: el('section', { className: 'tarjeta pack' }, el('div', { className: 'pega-pack' }, texto, leer), lista, pie) };
  $('contenido').querySelector('.titulo').after(pack.n);
  pintarPack();
  texto.focus();
}

window.packEsperando = () => {
  if (!hojaBajadas) return;
  if (!pack) abrirPack();
  packLista = 'leyendo';
  pintarPack();
};
window.packLlega = lista => {
  packLista = lista.sort(ordenPack);
  packElegidos = new Set(lista.map(a => a.url));
  packFiltro = '';
  if (hojaBajadas && !pack) abrirPack();
  pintarPack();
};
window.packCola = n => { packEnCola = n; if (pack) pintarPie(); };

function pintarPack() {
  if (!pack) return;
  const { lista } = pack;
  if (packLista === 'leyendo') return lista.replaceChildren(el('p', { className: 'vacio-pack' }, 'Leyendo…')), pintarPie();
  if (!packLista) return lista.replaceChildren(), pintarPie();
  if (!packLista.length) return lista.replaceChildren(el('p', { className: 'vacio-pack' }, 'Sin enlaces de descarga')), pintarPie();
  const busca = el('input', { type: 'search', placeholder: 'Filtrar', ariaLabel: 'Filtrar el pack', value: packFiltro, spellcheck: false });
  const todos = el('input', { type: 'checkbox', ariaLabel: 'Elegir todos' });
  const filas = el('div', { className: 'filas-pack' });
  const vistos = () => packLista.filter(a => !packFiltro || (a.carpeta + ' ' + a.nombre + ' ' + a.sitio).toLowerCase().includes(packFiltro.toLowerCase()));
  const repintar = () => {
    const v = vistos();
    todos.checked = v.length > 0 && v.every(a => packElegidos.has(a.url));
    todos.indeterminate = !todos.checked && v.some(a => packElegidos.has(a.url));
    filas.replaceChildren(...v.map(a => {
      const c = el('input', { type: 'checkbox', checked: packElegidos.has(a.url) });
      c.onchange = () => { c.checked ? packElegidos.add(a.url) : packElegidos.delete(a.url); repintar(); };
      return el('label', { className: 'fila-pack', title: a.url }, c,
        el('span', { className: 'cara' }, dibujo(TIPOS_BAJADA[a.tipo] || I.archivo)),
        el('b', {}, a.nombre), a.carpeta ? el('i', {}, a.carpeta) : '', el('small', {}, a.sitio), el('output', {}, a.tam ? peso(a.tam) : '–'));
    }));
    pintarPie();
  };
  busca.oninput = () => { packFiltro = busca.value; repintar(); };
  todos.onchange = () => { for (const a of vistos()) todos.checked ? packElegidos.add(a.url) : packElegidos.delete(a.url); repintar(); };
  lista.replaceChildren(el('div', { className: 'cabeza-pack' }, todos, el('label', { className: 'caja busca-historial' }, dibujo('M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20'), busca)), filas);
  repintar();
}

function pintarPie() {
  const elegidos = Array.isArray(packLista) ? packLista.filter(a => packElegidos.has(a.url)) : [];
  const total = elegidos.reduce((t, a) => t + (a.tam || 0), 0);
  const bajar = el('button', { className: 'caja elegir principal', disabled: !elegidos.length }, dibujo('M12 4v11M7 10l5 5 5-5M5 19h14'), elegidos.length ? `Descargar ${elegidos.length}` : 'Descargar');
  bajar.onclick = () => {
    enviar('pack', { que: 'bajar', lista: elegidos.map(a => ({ url: a.url, pagina: a.pagina })) });
    packLista = null;
    pack.texto.value = '';
    pintarPack();
  };
  const parar = el('button', { className: 'caja elegir' }, dibujo(QUITAR_BAJADA), 'Vaciar cola');
  parar.onclick = () => enviar('pack', { que: 'parar' });
  pack.pie.replaceChildren(
    el('span', {}, elegidos.length ? `${elegidos.length} de ${packLista.length}${total ? ' · ' + peso(total) : ''}` : ''),
    packEnCola ? el('span', { className: 'cola-pack' }, `${packEnCola} en cola`, parar) : '',
    Array.isArray(packLista) && packLista.length ? bajar : '');
}
