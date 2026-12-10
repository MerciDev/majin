// Nombre de lo que hay bajo el ratón, con el estilo de los menús.
const globo = $('globo');
let anclaGlobo = null, esperaGlobo = 0;
function quitarGlobo() {
  clearTimeout(esperaGlobo);
  anclaGlobo = null;
  if (!globo.matches(':popover-open')) return;
  globo.hidePopover();
  if (globo.dataset.fuera) enviar('hueco');
}
function ponerGlobo(a) {
  if (!a.isConnected || !a.dataset.globo || document.querySelector('.arrastrada')) return;
  const marco = a.closest('.flotante, .menu'), c = (marco || a.closest('#pagina') || $('panel')).getBoundingClientRect(), r = a.getBoundingClientRect();
  if (!marco && menuAbierto()) return;
  const fuera = !marco && modo.cfg.contraida && a.closest('#panel') && !document.querySelector(':popover-open');
  globo.replaceChildren(a.dataset.globo, ...(a.dataset.sitio ? [el('small', {}, a.dataset.sitio)] : []));
  globo.classList.toggle('dentro', !!marco);
  globo.style.maxWidth = (fuera ? 280 : c.width - 16) + 'px';
  globo.showPopover();
  const g = globo.getBoundingClientRect(), entre = (n, a, b) => Math.max(a, Math.min(n, b));
  const x = fuera ? (modo.derecha ? c.x - g.width - 6 : c.right + 6) : entre(r.x + (a.matches('.p, .c, #medio') ? 0 : (r.width - g.width) / 2), c.x + 8, c.right - g.width - 8);
  const y = fuera ? r.y + (r.height - g.height) / 2 : r.bottom + 4 + g.height > c.bottom ? r.y - g.height - 4 : r.bottom + 4;
  Object.assign(globo.style, { left: x + 'px', top: entre(y, 4, innerHeight - g.height - 4) + 'px' });
  globo.dataset.fuera = fuera ? 1 : '';
  if (fuera) abrirHueco(globo);
  recortarDebajo(globo, 0);
}
document.addEventListener('mouseover', e => {
  const a = e.target.closest?.('[data-globo]');
  if (a === anclaGlobo) return;
  quitarGlobo();
  anclaGlobo = a;
  if (a) esperaGlobo = setTimeout(ponerGlobo, 450, a);
});
for (const t of ['mousedown', 'wheel', 'keydown', 'dragstart', 'contextmenu']) addEventListener(t, () => { const a = anclaGlobo; quitarGlobo(); anclaGlobo = a; }, { capture: true, passive: true });
document.documentElement.addEventListener('mouseleave', quitarGlobo);
