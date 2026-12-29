// Buscar texto dentro de todas las pestañas.
const enPestanas = $('en-pestanas'), textoPestanas = $('texto-pestanas'), listaPestanas = $('lista-pestanas');
let turnoHallar = 0, marcadaHallar = 0, esperaHallar;
const pedirHallar = () => enviar('en_pestanas', { que: 'buscar', texto: textoPestanas.value, n: ++turnoHallar });
function abrirEnPestanas() {
  if (enPestanas.matches(':popover-open')) return textoPestanas.select();
  textoPestanas.value = '';
  listaPestanas.replaceChildren();
  enPestanas.showPopover();
  textoPestanas.focus();
  enviar('en_pestanas', { que: 'abrir' });
}
function marcarHallar(n) {
  const l = [...listaPestanas.querySelectorAll('.h')];
  if (!l.length) return textoPestanas.removeAttribute('aria-activedescendant');
  marcadaHallar = (n + l.length) % l.length;
  l.forEach((f, i) => { f.ariaSelected = i === marcadaHallar; });
  textoPestanas.setAttribute('aria-activedescendant', l[marcadaHallar].id);
  l[marcadaHallar].scrollIntoView({ block: 'nearest' });
}
window.halladas = (n, l) => {
  if (n !== turnoHallar || !enPestanas.matches(':popover-open')) return;
  const era = listaPestanas.querySelector('[aria-selected=true]')?.dataset.id;
  listaPestanas.replaceChildren(...l.map((x, i) => {
    const f = el('div', { className: 'h', role: 'option', id: 'e' + i },
      x.icono ? el('img', { alt: '', src: 'data:image/png;base64,' + x.icono }) : dibujo(ICONOS[9]).firstChild,
      el('div', {}, el('p', {}, x.titulo || legible(x.url)), ...x.trozo ? [el('p', { className: 'trozo' }, x.trozo[0], el('mark', {}, x.trozo[1]), x.trozo[2])] : []),
      ...x.espacio ? [el('em', {}, x.espacio)] : [], ...x.veces ? [el('em', { className: 'veces' }, x.veces.toLocaleString('es'))] : []);
    f.dataset.id = x.id;
    f.onmousemove = () => { if (marcadaHallar !== i) marcarHallar(i); };
    f.onmousedown = e => e.preventDefault();
    f.onclick = () => { enPestanas.hidePopover(); enviar('en_pestanas', { que: 'ir', id: x.id, texto: x.trozo?.[1] ?? '' }); };
    return f;
  }), ...l.length || textoPestanas.value.trim().length < 2 ? [] : [el('p', { className: 'nada' }, 'Sin resultados')]);
  marcarHallar(Math.max(0, l.findIndex(x => String(x.id) === era)));
  abrirHueco(enPestanas);
  recortarDebajo(enPestanas, 0);
};
textoPestanas.oninput = () => { clearTimeout(esperaHallar); esperaHallar = setTimeout(pedirHallar, 80); };
enPestanas.onkeydown = e => {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); marcarHallar(marcadaHallar + (e.key === 'ArrowDown' ? 1 : -1)); }
  else if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); listaPestanas.querySelectorAll('.h')[marcadaHallar]?.click(); }
};
enPestanas.addEventListener('toggle', e => { if (e.newState === 'closed') { clearTimeout(esperaHallar); ++turnoHallar; listaPestanas.replaceChildren(); enviar('en_pestanas', { que: 'cerrar' }); } });
