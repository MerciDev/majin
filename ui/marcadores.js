// Página de marcadores: por carpetas, con buscador, editar, borrar y arrastrar para ordenar.
const CARPETA_MARC = 'M3 6h6l2 2h10v11H3z', BORRAR_MARC = 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13';
let hojaMarcadores = null, listaMarcadores = [], iconosMarcadores = {}, buscaMarcadores = '', editandoMarcador = null, carpetaEditada = null, arrastrado = null;

const marcadores = (que, mas) => enviar('marcadores', { que, ...mas });

function abrirMarcadores() {
  [buscaMarcadores, editandoMarcador, carpetaEditada] = ['', null, null];
  const busca = el('input', { type: 'search', placeholder: 'Buscar en marcadores', ariaLabel: 'Buscar en marcadores', spellcheck: false });
  busca.oninput = () => { buscaMarcadores = busca.value; pintarMarcadores(); };
  hojaMarcadores = el('div', { className: 'lista-marcadores' }, el('p', { className: 'vacio' }, 'Cargando…'));
  $('contenido').replaceChildren(el('div', { className: 'titulo' }, el('h1', {}, 'Marcadores')),
    el('label', { className: 'caja busca-historial' }, dibujo('M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20'), busca), hojaMarcadores);
  marcadores('ver');
  busca.focus();
}

function cerrarMarcadores() { hojaMarcadores = null; }

window.marcadoresLlegan = ({ lista, iconos }) => {
  [listaMarcadores, iconosMarcadores] = [lista, iconos];
  pintarMarcadores();
};

const planoMarc = t => (t || '').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');

function editorMarcador(m) {
  const campo = (nombre, valor, extra = {}) => el('input', { placeholder: nombre, ariaLabel: nombre, value: valor, spellcheck: false, ...extra });
  const carpetas = [...new Set(listaMarcadores.map(x => x.carpeta).filter(Boolean))];
  const lista = el('datalist', { id: 'carpetas-marcadores' }, ...carpetas.map(c => el('option', { value: c })));
  const [n, u, c] = [campo('Nombre', m.titulo), campo('Dirección', m.url), campo('Carpeta', m.carpeta)];
  c.setAttribute('list', 'carpetas-marcadores');
  const f = el('form', { className: 'editor-marcador' }, n, u, c, lista,
    el('div', {}, el('button', { type: 'button', className: 'no' }, 'Cancelar'), el('button', { className: 'si' }, 'Guardar')));
  f.onsubmit = e => {
    e.preventDefault();
    if (!/^(https?|file):/.test(u.value.trim())) { u.classList.add('mal'); u.focus(); return; }
    editandoMarcador = null;
    marcadores('editar', { id: m.id, titulo: n.value, url: u.value, carpeta: c.value });
  };
  f.querySelector('.no').onclick = () => { editandoMarcador = null; pintarMarcadores(); };
  f.onkeydown = e => { if (e.key === 'Escape') f.querySelector('.no').click(); };
  return f;
}

function filaMarcador(m) {
  if (editandoMarcador === m.id) return editorMarcador(m);
  const cara = iconosMarcadores[m.sitio] ? el('img', { src: 'data:image/png;base64,' + iconosMarcadores[m.sitio], alt: '' }) : el('i', {}, (m.sitio || m.titulo || '?')[0].toUpperCase());
  const ir = el('button', { className: 'ir' }, cara, el('span', {}, m.titulo || m.url, el('small', {}, m.sitio || m.url)));
  ir.dataset.globo = m.url;
  ir.onclick = () => enviar('abrir', { texto: m.url });
  const f = el('div', { className: 'visita marcador', draggable: !buscaMarcadores }, ir, el('div', { className: 'botones' },
    botonIcono('', 'Editar', D.lapiz, () => { editandoMarcador = m.id; pintarMarcadores(); hojaMarcadores.querySelector('.editor-marcador input')?.focus(); }),
    botonIcono('', 'Quitar', BORRAR_MARC, () => marcadores('quitar', { id: m.id }))));
  f.ondragstart = e => { arrastrado = m.id; f.classList.add('arrastrando'); e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', m.url); };
  f.ondragend = () => { arrastrado = null; f.classList.remove('arrastrando'); hojaMarcadores?.querySelectorAll('.encima').forEach(x => x.classList.remove('encima')); };
  soltarEn(f, () => ({ antes: m.id, carpeta: m.carpeta }));
  return f;
}

// Dónde se puede soltar un marcador arrastrado: delante de otro o al final de una carpeta.
function soltarEn(n, destino) {
  n.ondragover = e => { if (!arrastrado) return; e.preventDefault(); n.classList.add('encima'); };
  n.ondragleave = () => n.classList.remove('encima');
  n.ondrop = e => {
    e.preventDefault();
    n.classList.remove('encima');
    if (arrastrado && destino().antes !== arrastrado) marcadores('mover', { id: arrastrado, ...destino() });
  };
}

function cabezaCarpeta(nombre, cuantos) {
  if (carpetaEditada === nombre) {
    const i = el('input', { value: nombre, ariaLabel: 'Nombre de la carpeta', spellcheck: false });
    const f = el('form', { className: 'renombrar-carpeta' }, i);
    f.onsubmit = e => { e.preventDefault(); carpetaEditada = null; marcadores('carpeta', { de: nombre, a: i.value }); };
    i.onblur = () => f.requestSubmit();
    i.onkeydown = e => { if (e.key === 'Escape') { carpetaEditada = null; pintarMarcadores(); } };
    setTimeout(() => { i.focus(); i.select(); });
    return el('h2', {}, f);
  }
  const h = el('h2', {}, nombre ? dibujo(CARPETA_MARC) : '', el('span', {}, nombre || 'Marcadores'), el('small', {}, String(cuantos)));
  if (nombre) h.append(botonIcono('renombrar', 'Cambiar nombre', D.lapiz, () => { carpetaEditada = nombre; pintarMarcadores(); }));
  return h;
}

function pintarMarcadores() {
  if (!hojaMarcadores?.isConnected) return;
  const t = planoMarc(buscaMarcadores).trim();
  const vistos = t ? listaMarcadores.filter(m => planoMarc(m.titulo + ' ' + m.url + ' ' + m.carpeta).includes(t)) : listaMarcadores;
  if (!vistos.length) return hojaMarcadores.replaceChildren(el('p', { className: 'vacio' }, t ? 'Sin resultados' : 'Sin marcadores'));
  const grupos = new Map([['', []]]);
  for (const m of vistos) { if (!grupos.has(m.carpeta)) grupos.set(m.carpeta, []); grupos.get(m.carpeta).push(m); }
  const secciones = [...grupos].filter(([c, l]) => l.length || (!c && !t && arrastrado)).map(([c, l]) => {
    const tarjeta = el('div', { className: 'tarjeta' }, ...l.map(filaMarcador));
    const s = el('section', {}, cabezaCarpeta(c, l.length), tarjeta);
    soltarEn(s.querySelector('h2'), () => ({ carpeta: c }));
    return s;
  });
  hojaMarcadores.replaceChildren(...secciones);
}
