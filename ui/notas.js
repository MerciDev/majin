// Notas del espacio a la vista: se guardan solas.
const notas = $('notas'), textoNota = $('texto-nota'), verNotas = $('ver-notas');
let espacioNota = null, guardaNota = null;
const guardarNota = () => {
  if (!guardaNota) return;
  clearTimeout(guardaNota);
  guardaNota = null;
  enviar('nota', { que: 'guardar', id: espacioNota, texto: textoNota.value });
};
function abrirNotas() { if (!notas.matches(':popover-open')) notas.showPopover(); textoNota.focus(); }
// Las direcciones que hay escritas, para abrirlas.
function enlacesNota() {
  const l = [...new Set(textoNota.value.match(/https?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]]/g) ?? [])].slice(-12);
  $('enlaces-nota').replaceChildren(...l.map(u => {
    const b = el('button', { title: u }, legible(u).replace(/^https?:\/\/(www\.)?/, '').replace(/\/$/, ''));
    b.onclick = () => { notas.hidePopover(); enviar('abrir', { texto: u }); };
    return b;
  }));
  if (notas.matches(':popover-open')) { abrirHueco(notas); recortarDebajo(notas, 0); }
}
window.notaLlega = (id, texto) => {
  if (guardaNota && id === espacioNota) return;
  espacioNota = id;
  textoNota.disabled = false;
  if (textoNota.value !== texto) textoNota.value = texto;
  enlacesNota();
};
textoNota.oninput = () => { clearTimeout(guardaNota); guardaNota = setTimeout(() => { guardarNota(); enlacesNota(); }, 400); };
textoNota.onblur = guardarNota;
const paginaNota = botonIcono('', 'Añadir esta página', ENLACE, () => {
  const p = modo.pestanas.find(p => p.activa);
  if (!p?.url || esPropia(p.url)) return;
  textoNota.focus();
  textoNota.setSelectionRange(textoNota.value.length, textoNota.value.length);
  // Así se puede deshacer.
  document.execCommand('insertText', false, `${textoNota.value && !textoNota.value.endsWith('\n') ? '\n' : ''}${p.titulo ? p.titulo + '\n' : ''}${p.url}\n`);
  textoNota.scrollTop = textoNota.scrollHeight;
});
notas.querySelector('h3').append(paginaNota);
notas.addEventListener('beforetoggle', e => {
  if (e.newState !== 'open') return guardarNota();
  const r = verNotas.getBoundingClientRect(), seVe = modo.visible && r.width;
  notas.style.bottom = (seVe ? innerHeight - r.top + 6 : 10) + 'px';
  notas.style[modo.derecha ? 'right' : 'left'] = '10px';
  notas.style[modo.derecha ? 'left' : 'right'] = 'auto';
  textoNota.disabled = true;
  enviar('nota', { que: 'ver' });
});
notas.addEventListener('toggle', e => { if (e.newState === 'open') { textoNota.disabled = false; textoNota.focus(); } });
function pintarNotas(e) {
  verNotas.classList.toggle('con-nota', e.hay_nota);
  $('nombre-nota').textContent = e.espacios.find(s => s.id === e.espacio)?.nombre ?? '';
  const p = e.pestanas.find(p => p.activa);
  paginaNota.disabled = !p?.url || esPropia(p.url);
  if (notas.matches(':popover-open') && espacioNota !== null && espacioNota !== e.espacio) { guardarNota(); enviar('nota', { que: 'ver' }); }
}
