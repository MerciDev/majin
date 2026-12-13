// Buscador central: la pestaña no se crea hasta elegir adónde ir.
const LUPA = 'M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20';
const buscador = $('buscador'), consulta = $('consulta'), hallazgos = $('hallazgos');
let peticion = 0, elegida = 0, primera = true;
const vacia = () => modo.pestanas?.find(p => p.activa && !p.url);
const abierto = () => buscador.matches(':popover-open');
const legible = u => { try { return decodeURI(u); } catch { return u; } };
const sugerir = () => enviar('sugerir', { texto: consulta.value.trim(), n: ++peticion });

function abrirBuscador(texto = '') {
  if (porNombrar || document.querySelector('.renombrar')) return;
  if (!abierto()) consulta.value = texto;
  consulta.placeholder = `Buscar en ${BUSCADORES[modo.cfg?.buscador] ?? 'la web'} o escribir dirección`;
  if (abierto()) return consulta.select();
  hallazgos.replaceChildren();
  buscador.showPopover();
  consulta.focus();
  sugerir();
}
function irA(texto) {
  buscador.hidePopover();
  enviar(vacia() ? 'ir' : 'abrir', { texto });
}
function marcar(n) {
  const l = [...hallazgos.children];
  if (!l.length) return;
  elegida = (n + l.length) % l.length;
  l.forEach((f, i) => { f.ariaSelected = i === elegida; });
  consulta.setAttribute('aria-activedescendant', l[elegida].id);
  l[elegida].scrollIntoView({ block: 'nearest' });
}
function sugerencias(n, lista, busca) {
  if (n !== peticion || !abierto()) return;
  const texto = consulta.value.trim(), filas = [];
  const hacer = (icono, partes, accion, ...mas) => {
    const f = el('div', { className: 'h', role: 'option', id: 'h' + filas.length }, icono, el('p', {}, ...partes), ...mas), i = filas.length;
    f.onmousemove = () => { if (elegida !== i) marcar(i); };
    f.onclick = accion;
    filas.push(f);
  };
  const trazo = d => dibujo(d).firstChild;
  if (texto) hacer(trazo(busca ? LUPA : ICONOS[9]), [texto, el('small', {}, busca ? BUSCADORES[modo.cfg.buscador] ?? 'Buscar' : 'Abrir')], () => irA(texto));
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
    } else if (s.marcador) {
      hacer(icono, partes, () => irA(s.url), el('em', {}, trazo('M7 4h10v16l-5-4-5 4z')));
    } else {
      hacer(icono, partes, () => irA(s.url), botonIcono('', 'Quitar del historial', P.cerrar[1], () => { enviar('olvidar_visita', { url: s.url }); sugerir(); consulta.focus(); }));
      filas.at(-1).querySelector('button').addEventListener('click', e => e.stopPropagation());
    }
  }
  hallazgos.replaceChildren(...filas);
  marcar(0);
  abrirHueco(buscador);
  recortarDebajo(buscador, 0);
}
consulta.oninput = sugerir;
buscador.onkeydown = e => {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); marcar(elegida + (e.key === 'ArrowDown' ? 1 : -1)); }
  if (e.key !== 'Enter' || e.isComposing || e.target !== consulta) return;
  e.preventDefault();
  const f = hallazgos.children[elegida];
  // Con prisa se pulsa Intro antes de que lleguen las sugerencias de lo último escrito.
  if (elegida > 0 && f) f.click(); else if (consulta.value.trim()) irA(consulta.value.trim()); else f?.click();
};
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
