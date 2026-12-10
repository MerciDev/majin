// Ruta seguida en la pestaña: el paso anterior y el actual bajo la dirección, y todos al pulsar.
const recorrido = $('recorrido'), tira = $('ruta');
const anfitrion = u => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
const camino = u => { try { const p = new URL(u); return decodeURI(p.pathname + p.search); } catch { return u; } };
// Las webs añaden su nombre al final del título.
const corto = ([u, t]) => t.split(/ [-–—|·] /)[0].trim() || anfitrion(u) || u;
const PUNTA = () => dibujar(D.punta);

function pintarRuta(e) {
  const { pasos, actual } = e.ruta ?? { pasos: [], actual: 0 }, firma = JSON.stringify([pasos, actual]);
  tira.hidden = !e.cfg.ver_ruta;
  // Con la dirección arriba va junto a ella: el panel puede estar oculto.
  const cabecera = document.querySelector('header'), sitio = e.arriba ? cabecera.querySelector('nav') : cabecera.parentNode;
  if (tira.parentNode !== sitio) e.arriba ? sitio.append(tira) : cabecera.after(tira);
  if (tira.dataset.firma === firma) return;
  tira.dataset.firma = firma;
  tira.disabled = pasos.length < 2;
  const ver = pasos.slice(Math.max(0, actual - 1), actual + 1);
  tira.replaceChildren(dibujar('M6 16a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM18 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM8 18h7a3.5 3.5 0 0 0 0-7H9a3.5 3.5 0 0 1 0-6h7'),
    ...ver.flatMap((p, i) => [...(i ? [PUNTA()] : []), el('span', {}, corto(p))]));
  if (recorrido.matches(':popover-open')) recorrido.hidePopover();
}

tira.onclick = () => {
  const { pasos, actual } = modo.ruta;
  recorrido.replaceChildren(...pasos.map((p, i) => {
    const antes = pasos[i - 1], sitio = anfitrion(p[0]);
    const nota = !antes || anfitrion(antes[0]) !== sitio ? sitio : corto(antes) === corto(p) ? camino(p[0]) : '';
    const b = el('button', { className: i > actual ? 'luego' : '' }, el('i'), el('span', {}, corto(p), ...(nota ? [el('small', {}, nota)] : [])));
    if (i === actual) b.ariaCurrent = 'step';
    b.onclick = () => { recorrido.hidePopover(); if (i !== actual) enviar('paso', { n: i }); };
    return b;
  }));
  const r = tira.getBoundingClientRect();
  recorrido.style.left = Math.max(8, Math.min(r.x, innerWidth - 308)) + 'px';
  recorrido.style.top = r.bottom + 4 + 'px';
  recorrido.style.maxHeight = innerHeight - r.bottom - 12 + 'px';
  recorrido.showPopover();
  recorrido.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' });
};
