// Novedades de una versión nueva: los cambios por importancia, instalar con progreso y reiniciar.
const panelVersion = $('novedades');
const CLASES_VERSION = [
  ['importante', 'Importante', /^(importante|important|seguridad|security|cr[ií]tico|critical)/i, 'M12 4l9 16H3zM12 10v4M12 17h.01'],
  ['novedades', 'Novedades', /^(novedades|nuevo|nueva|new|features|añadido|added)/i, 'M12 3l2.6 5.6 6 .7-4.5 4.1 1.2 6L12 16.5 6.7 19.4l1.2-6L3.4 9.3l6-.7z'],
  ['arreglos', 'Arreglos', /^(arreglos|arreglado|correcciones|corregido|fixed|fixes|bugs?)/i, 'M14.5 4a4.5 4.5 0 0 0-4.2 6.1L4 16.4V20h3.6l6.3-6.3A4.5 4.5 0 0 0 20 9.5l-2.7 2.7-3-.5-.5-3L16.5 4z'],
  ['menores', 'Cambios menores', /^(cambios menores|menores|minor|otros|other|changes|mejoras|improvements)/i, 'M5 12h14M5 7h14M5 17h9'],
];
const SUBIR = 'M12 19V6M6 11l6-6 6 6', HECHO = 'M5 12.5l4.5 4.5L19 7';
let claveVersion = '';

const limpiarNota = t => t.replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\*\*|__|`/g, '').trim();

// Las notas van por secciones («**New**», «## Arreglos»…); lo de antes de la primera y las descargas no cuentan.
function clasificarNotas(notas) {
  const grupos = Object.fromEntries(CLASES_VERSION.map(c => [c[0], []]));
  for (const { version, texto } of notas) {
    let clase = null;
    for (const linea of texto.split(/\r?\n/)) {
      const t = linea.trim(), cab = t.match(/^\*\*(.+?)\*\*:?$/) || t.match(/^#{1,4}\s+(.+?):?$/);
      if (cab) {
        const nombre = limpiarNota(cab[1]);
        clase = /descarga|download/i.test(nombre) ? null : CLASES_VERSION.find(c => c[2].test(nombre))?.[0] ?? 'menores';
        continue;
      }
      const item = t.match(/^[-*•]\s+(.+)/);
      if (item && clase) grupos[clase].push({ version, texto: limpiarNota(item[1]) });
    }
  }
  return grupos;
}

function montarVersion() {
  const boton = (clase, texto, fn) => { const b = el('button', { className: clase }, texto); b.onclick = fn; return b; };
  const icono = el('span', { className: 'icono' }, el('i', { className: 'orbita' }), dibujar(SUBIR), dibujar(HECHO));
  panelVersion.append(
    el('section', { className: 'portada' }, el('i', { className: 'luz' }), icono, el('b', { className: 'titulo' }), el('span', { className: 'salto' })),
    el('div', { className: 'cambios' }),
    el('div', { className: 'pie' },
      el('div', { className: 'carga' }, el('i'), el('span')),
      el('span', { className: 'mensaje' }),
      boton('luego', 'Más tarde', () => panelVersion.hidePopover()),
      boton('bajar', 'Descargar', () => enviar('version', { que: 'bajar' })),
      boton('principal instalar', 'Instalar', () => enviar('version', { que: 'instalar' })),
      boton('principal reintentar', 'Reintentar', () => enviar('version', { que: 'instalar' })),
      boton('principal reiniciar', 'Reiniciar', () => enviar('version', { que: 'reiniciar' }))));
}

function verVersion(buscar) {
  if (!panelVersion.firstChild) montarVersion();
  if (buscar) enviar('version', { que: 'buscar' });
  pintarVersion(modo.version);
  if (!panelVersion.matches(':popover-open')) panelVersion.showPopover();
  colocarVersion();
}

function colocarVersion() {
  const ancho = Math.min(400, innerWidth - 24);
  Object.assign(panelVersion.style, { width: ancho + 'px', left: (innerWidth - ancho) / 2 + 'px', top: Math.max(10, Math.min(72, innerHeight * .08)) + 'px' });
  abrirHueco(panelVersion);
  recortarDebajo(panelVersion, 0);
}

function pintarVersion(v) {
  if (!v || !panelVersion.firstChild) return;
  const estado = v.estado || 'al_dia', hay = !!v.nueva;
  panelVersion.dataset.estado = estado;
  panelVersion.querySelector('.titulo').textContent = hay ? 'Majin ' + v.nueva : estado === 'buscando' ? 'Buscando…' : 'Majin ' + v.actual;
  panelVersion.querySelector('.salto').textContent = hay ? `${v.actual} → ${v.nueva}` : estado === 'al_dia' ? 'Al día' : '';
  panelVersion.querySelector('.mensaje').textContent = { lista: 'Lista para usar', fallo: 'No se pudo actualizar' }[estado] || '';
  avanceVersion(v.progreso || 0);
  const clave = (v.notas || []).map(n => n.version).join();
  if (clave !== claveVersion) { claveVersion = clave; pintarCambios(v.notas || []); }
  if (panelVersion.matches(':popover-open')) requestAnimationFrame(colocarVersion);
}

function pintarCambios(notas) {
  const grupos = clasificarNotas(notas), varias = notas.length > 1;
  let retraso = 0;
  const secciones = CLASES_VERSION.filter(c => grupos[c[0]].length).map(([clase, nombre, , d]) => {
    const filas = grupos[clase].map(n => {
      const f = el('li', {}, el('span', {}, n.texto), varias ? el('small', {}, n.version) : '');
      f.style.animationDelay = (retraso += 35) + 'ms';
      return f;
    });
    const cabeza = el('summary', {}, el('span', { className: 'marca' }, dibujar(d)), el('b', {}, nombre), el('small', { className: 'cuenta' }, String(filas.length)));
    return el('details', { className: 'grupo ' + clase, open: clase !== 'menores' }, cabeza, el('ul', {}, ...filas));
  });
  panelVersion.querySelector('.cambios').replaceChildren(...secciones);
}

// Llega directo de Majin mientras baja, sin repintar todo.
function avanceVersion(p) {
  if (!panelVersion.firstChild) return;
  const c = panelVersion.querySelector('.carga');
  c.style.setProperty('--p', Math.max(0, Math.min(1, p)));
  c.querySelector('span').textContent = Math.round(p * 100) + ' %';
}
