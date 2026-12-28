// Buscador central: la pestaña no se crea hasta elegir adónde ir.
const LUPA = 'M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20';
// Las mismas sugerencias salen bajo la dirección mientras se escribe en ella.
const buscador = $('buscador'), consulta = $('consulta'), hallazgos = $('hallazgos'), dir = $('dir'), sugeridas = $('sugeridas');
const NUEVA = 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6';
let peticion = 0, elegida = 0, primera = true, enDir = false;
const vacia = () => modo.pestanas?.find(p => p.activa && !p.url);
const abierto = () => buscador.matches(':popover-open');
const legible = u => { try { return decodeURI(u); } catch { return u; } };
const cajaSugerencias = () => enDir ? sugeridas : hallazgos;
const sugerir = () => enviar('sugerir', { texto: (enDir ? dir : consulta).value.trim(), n: ++peticion });

function abrirBuscador(texto = '') {
  if (porNombrar || document.querySelector('.renombrar')) return;
  cerrarSugeridas();
  enDir = false;
  if (!abierto()) consulta.value = texto;
  consulta.placeholder = `Buscar en ${BUSCADORES[modo.cfg?.buscador] ?? 'la web'} o escribir dirección`;
  if (abierto()) return consulta.select();
  hallazgos.replaceChildren();
  buscador.showPopover();
  consulta.focus();
  sugerir();
}
// Desde la dirección se va en la pestaña que se ve; desde el buscador, en una nueva salvo que la de ahora esté vacía.
function irA(texto) {
  if (enDir) { cerrarSugeridas(); dir.blur(); return enviar('ir', { texto }); }
  buscador.hidePopover();
  enviar(vacia() ? 'ir' : 'abrir', { texto });
}
function enNueva(texto) {
  if (enDir) { cerrarSugeridas(); dir.value = urlActiva; dir.blur(); return enviar('abrir', { texto }); }
  buscador.hidePopover();
  enviar(vacia() ? 'ir' : 'abrir', { texto });
}
function marcar(n) {
  const l = [...cajaSugerencias().children];
  if (!l.length) return;
  elegida = (n + l.length) % l.length;
  l.forEach((f, i) => { f.ariaSelected = i === elegida; });
  (enDir ? dir : consulta).setAttribute('aria-activedescendant', l[elegida].id);
  l[elegida].scrollIntoView({ block: 'nearest' });
}
function sugerencias(n, lista, busca) {
  if (n !== peticion || !(enDir ? document.activeElement === dir : abierto())) return;
  const texto = (enDir ? dir : consulta).value.trim(), filas = [];
  const hacer = (icono, partes, accion, ...mas) => {
    const f = el('div', { className: 'h', role: 'option', id: (enDir ? 's' : 'h') + filas.length }, icono, el('p', {}, ...partes), ...mas), i = filas.length;
    f.onmousemove = () => { if (elegida !== i) marcar(i); };
    // Pulsar una fila no le quita el foco a lo escrito.
    f.onmousedown = e => e.preventDefault();
    f.onclick = accion;
    f.nueva = accion;
    filas.push(f);
  };
  const conNueva = (url, ...mas) => {
    const b = botonIcono('nueva', 'Abrir en pestaña nueva', NUEVA, () => enNueva(url));
    b.addEventListener('click', e => e.stopPropagation());
    filas.at(-1).append(b, ...mas);
    filas.at(-1).nueva = () => enNueva(url);
  };
  const trazo = d => dibujo(d).firstChild;
  if (texto) hacer(trazo(busca ? LUPA : ICONOS[9]), [texto, el('small', {}, busca ? BUSCADORES[modo.cfg.buscador] ?? 'Buscar' : 'Abrir')], () => irA(texto));
  if (texto) filas.at(-1).nueva = () => enNueva(texto);
  for (const s of lista) {
    const icono = s.icono ? el('img', { alt: '', src: 'data:image/png;base64,' + s.icono }) : trazo(ICONOS[9]);
    const corta = legible(s.url).replace(/^https?:\/\/(www\.)?/, '').replace(/\/$/, '');
    const partes = s.titulo ? [s.titulo, el('small', {}, corta)] : [corta];
    if (s.id) {
      hacer(icono, partes, () => {
        const v = vacia();
        buscador.hidePopover();
        enviar('activar', { id: s.id });
        if (v) enviar('eliminar', { id: v.id });
      }, el('em', {}, 'Ir a la pestaña', trazo(D.mover)));
      // Ya abierta, pero también se puede querer otra vez en una nueva.
      conNueva(s.url);
    } else if (s.marcador) {
      hacer(icono, partes, () => irA(s.url));
      conNueva(s.url, el('em', {}, trazo('M7 4h10v16l-5-4-5 4z')));
    } else {
      hacer(icono, partes, () => irA(s.url));
      const quitar = botonIcono('', 'Quitar del historial', P.cerrar[1], () => { enviar('olvidar_visita', { url: s.url }); sugerir(); (enDir ? dir : consulta).focus(); });
      quitar.addEventListener('click', e => e.stopPropagation());
      conNueva(s.url, quitar);
    }
  }
  const caja = cajaSugerencias();
  if (enDir) {
    if (!filas.length) return cerrarSugeridas();
    caja.replaceChildren(...filas);
    colocarSugeridas();
    if (!caja.matches(':popover-open')) caja.showPopover();
  } else caja.replaceChildren(...filas);
  marcar(0);
  const m = enDir ? sugeridas : buscador;
  abrirHueco(m);
  recortarDebajo(m, 0);
}
// Intro va a la marcada; con Alt (Opción en el Mac) o Ctrl/Cmd, a una pestaña nueva.
function pulsarFila(e, campo) {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); marcar(elegida + (e.key === 'ArrowDown' ? 1 : -1)); return; }
  if (e.key !== 'Enter' || e.isComposing) return;
  e.preventDefault();
  const f = cajaSugerencias().children[elegida], texto = campo.value.trim(), nueva = e.altKey || e.ctrlKey || e.metaKey;
  // Con prisa se pulsa Intro antes de que lleguen las sugerencias de lo último escrito.
  if (elegida > 0 && f) nueva ? f.nueva() : f.click();
  else if (texto) nueva ? enNueva(texto) : irA(texto);
  else f?.click();
}
consulta.oninput = sugerir;
buscador.onkeydown = e => { if (!(e.key === 'Enter' && e.target !== consulta)) pulsarFila(e, consulta); };

// Bajo la dirección: salen al escribir y se van al salir de ella.
function colocarSugeridas() {
  const c = $('campo').getBoundingClientRect(), ancho = Math.min(Math.max(c.width, 420), innerWidth - 16);
  sugeridas.style.width = ancho + 'px';
  sugeridas.style.left = Math.max(8, Math.min(c.left, innerWidth - ancho - 8)) + 'px';
  sugeridas.style.top = c.bottom + 4 + 'px';
}
function cerrarSugeridas() {
  if (sugeridas.matches(':popover-open')) sugeridas.hidePopover();
  sugeridas.replaceChildren();
  dir.removeAttribute('aria-activedescendant');
}
dir.oninput = () => {
  enDir = true;
  if (dir.value.trim()) sugerir(); else { ++peticion; cerrarSugeridas(); }
};
dir.onkeydown = e => {
  if (e.key === 'Escape') { if (sugeridas.matches(':popover-open')) return cerrarSugeridas(); dir.value = urlActiva; return dir.blur(); }
  if (sugeridas.matches(':popover-open')) return pulsarFila(e, dir);
  if (e.key !== 'Enter' || e.isComposing) return;
  if (e.altKey || e.ctrlKey || e.metaKey) { enDir = true; return enNueva(dir.value.trim()); }
  enviar('ir', { texto: dir.value });
  dir.blur();
};
dir.addEventListener('blur', () => { ++peticion; cerrarSugeridas(); });
// En una pestaña vacía basta con empezar a escribir.
addEventListener('keydown', e => {
  if (e.key.length !== 1 || e.key === ' ' || e.ctrlKey || e.altKey || e.metaKey || e.target.closest?.('input, textarea') || !vacia() || document.querySelector(':popover-open')) return;
  e.preventDefault();
  abrirBuscador(e.key);
  consulta.setSelectionRange(1, 1);
});
function pintarBuscador() {
  if (primera && modo.pestanas.length) { primera = false; if (vacia()) abrirBuscador(); }
}
