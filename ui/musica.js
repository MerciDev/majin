// Música: reproductor propio en el lateral y acceso en la barra superior.
const NOTA = 'M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z';
const ICONOS_MUSICA = {
  antes: 'M6 6v12M18 6v12l-9-6z', sigue: 'M18 6v12M6 6v12l9-6z',
  pausa: 'M8 5v14M16 5v14', tocar: 'M7 5l12 7-12 7z', abrir: 'M15 4h5v5M20 4l-7 7M10 20H4v-6M4 20l7-7', cerrar: 'M7 7l10 10M17 7L7 17', quitar: 'M7 7l10 10M17 7L7 17',
};
let musica = {}, estadoMusicaActual = null;
const mini = $('musica-mini'), barraMusica = $('musica-barra');

const ecualizador = () => el('i', { className: 'eq' }, el('b'), el('b'), el('b'), el('b'));
function botonMusica(que, nombre, orden) {
  const b = el('button', { className: que, ariaLabel: nombre }, dibujar(ICONOS_MUSICA[que]));
  b.onclick = e => { e.stopPropagation(); orden(); };
  return b;
}
const ordenMusica = (que, mas = {}) => enviar('musica_orden', { que, ...mas });

// Se monta una vez; luego solo cambian textos y atributos.
(() => {
  const tocar = el('button', { className: 'tocar', ariaLabel: 'Reproducir' }, trazoMusica(ICONOS_MUSICA.tocar, 'icono-tocar'), trazoMusica(ICONOS_MUSICA.pausa, 'icono-pausa'));
  tocar.onclick = e => { e.stopPropagation(); ordenMusica('pausa'); };
  const progreso = el('div', { className: 'progreso', role: 'slider', ariaLabel: 'Posición' }, el('i'));
  progreso.onclick = e => {
    e.stopPropagation();
    const r = progreso.getBoundingClientRect();
    ordenMusica('saltar', { valor: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) });
  };
  mini.append(
    el('i', { className: 'halo' }),
    botonMusica('quitar', 'Cerrar', () => { mini.classList.add('sale'); setTimeout(() => enviar('musica_cerrar'), 260); }),
    el('div', { className: 'tapa' }, el('div', { className: 'disco' }, el('img', { alt: '' }), dibujar(NOTA)), ecualizador()),
    el('div', { className: 'info' }, el('b', {}, el('span')), el('small')),
    el('div', { className: 'mandos' }, botonMusica('antes', 'Anterior', () => ordenMusica('previoustrack')), tocar,
      botonMusica('sigue', 'Siguiente', () => ordenMusica('nexttrack')), botonMusica('abrir', 'Abrir', () => enviar('musica'))),
    progreso);
  mini.onclick = () => enviar('musica');
  barraMusica.append(dibujar(NOTA), ecualizador());
  barraMusica.onclick = () => enviar('musica');
})();
function trazoMusica(d, clase) { const s = dibujar(d); s.classList.add(clase); return s; }

function pintarMusica(m, cfg) {
  musica = m || {};
  mini.hidden = !musica.cargada;
  if (!musica.cargada) mini.classList.remove('sale');
  barraMusica.hidden = !cfg?.musica_barra;
  for (const n of [mini, barraMusica]) n.classList.toggle('abierta', !!musica.abierta);
  const abrir = mini.querySelector('.abrir');
  abrir.replaceChildren(dibujar(ICONOS_MUSICA[musica.abierta ? 'cerrar' : 'abrir']));
  abrir.ariaLabel = musica.abierta ? 'Cerrar' : 'Abrir';
  dibujarEstadoMusica();
}

function estadoMusica(e) {
  const antes = estadoMusicaActual;
  estadoMusicaActual = e;
  // Canción nueva: la tarjeta se renueva con un pequeño salto.
  if (antes && e.titulo && antes.titulo !== e.titulo) {
    mini.classList.remove('nueva');
    void mini.offsetWidth;
    mini.classList.add('nueva');
  }
  dibujarEstadoMusica();
}

function dibujarEstadoMusica() {
  const e = estadoMusicaActual || {}, suena = !!e.suena;
  for (const n of [mini, barraMusica]) n.classList.toggle('suena', suena);
  mini.classList.toggle('anuncio', !!e.anuncio);
  const img = mini.querySelector('img');
  if (img.getAttribute('src') !== (e.caratula || null)) {
    if (e.caratula) img.src = e.caratula; else img.removeAttribute('src');
  }
  mini.classList.toggle('con-caratula', !!e.caratula);
  const titulo = e.titulo || musica.nombre || 'Música', span = mini.querySelector('.info span');
  if (span.textContent !== titulo) span.textContent = titulo;
  mini.querySelector('.info small').textContent = e.anuncio ? '' : e.artista || '';
  // El título largo se desliza.
  requestAnimationFrame(() => {
    const sobra = span.scrollWidth - span.parentElement.clientWidth;
    span.style.setProperty('--sobra', Math.max(0, sobra) + 'px');
    span.classList.toggle('largo', sobra > 4);
  });
  mini.querySelector('.tocar').ariaLabel = suena ? 'Pausar' : 'Reproducir';
  mini.querySelector('.antes').disabled = !e.antes;
  mini.querySelector('.sigue').disabled = !e.sigue;
  // La barra de progreso avanza sola con una animación del tiempo que queda.
  const barra = mini.querySelector('.progreso i'), dur = e.duracion || 0, pos = Math.min(e.posicion || 0, dur);
  barra.getAnimations().forEach(a => a.cancel());
  const desde = dur ? pos / dur : 0;
  barra.style.scale = `${desde} 1`;
  if (dur && suena) barra.animate([{ scale: `${desde} 1` }, { scale: '1 1' }], { duration: (dur - pos) * 1000, easing: 'linear', fill: 'forwards' });
  mini.querySelector('.progreso').hidden = !dur;
}
