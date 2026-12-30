// Lo que recuerda cada web: botones del panel y lista en Ajustes.
const cambiarWeb = (sitioWeb, cambios) => enviar('web', { sitio: sitioWeb, cambios });
const alternarWeb = k => () => cambiarWeb(modo.web.sitio, { [k]: !modo.web[k] });
const estiloWeb = el('textarea', { spellcheck: false, ariaLabel: 'Estilo propio', hidden: true });
let deEstilo = null, guardaEstilo;
const botonesWeb = {
  mudo: botonIcono('', 'Silenciar siempre', ALTAVOZ.true, alternarWeb('mudo')),
  despierta: botonIcono('', 'No dormir nunca', D.ojo, alternarWeb('despierta')),
  calidad: botonIcono('', 'Calidad máxima', 'M3 6h18v12H3zM7 9.5v5M7 12h3M10 9.5v5M13.5 9.5v5h1.5a2 2 0 0 0 2-2v-1a2 2 0 0 0-2-2z', alternarWeb('calidad')),
  emergentes: botonIcono('', 'Permitir ventanas emergentes', 'M4 5h11v9H4zM9 14v5h11v-9h-5', alternarWeb('emergentes')),
  css: botonIcono('', 'Estilo propio', 'M8 7l-5 5 5 5M16 7l5 5-5 5', () => { estiloWeb.hidden = !estiloWeb.hidden; if (!estiloWeb.hidden) estiloWeb.focus(); abrirHueco(sitio); }),
};
const filaWeb = el('div', { className: 'acciones de-web' }, ...Object.values(botonesWeb));
for (const b of filaWeb.children) b.dataset.globo = b.ariaLabel;
$('oscuro').after(filaWeb, estiloWeb);
const guardarEstilo = () => { clearTimeout(guardaEstilo); guardaEstilo = null; if (deEstilo) cambiarWeb(deEstilo, { css: estiloWeb.value }); };
estiloWeb.oninput = () => { clearTimeout(guardaEstilo); guardaEstilo = setTimeout(guardarEstilo, 500); };
sitio.addEventListener('toggle', e => { if (e.newState === 'closed') { if (guardaEstilo) guardarEstilo(); estiloWeb.hidden = true; } });
function pintarWeb(e) {
  const clave = JSON.stringify(e.frenadas);
  if ($('frenadas').dataset.vistas !== clave) {
    $('frenadas').dataset.vistas = clave;
    $('frenadas').replaceChildren(...e.frenadas.map(f => {
      const b = el('button', {}, dibujo('M4 5h11v9H4zM9 14v5h11v-9h-5'), el('span', {}, f.sitio), el('small', {}, 'Abrir'));
      b.dataset.globo = f.url.slice(0, 200);
      b.onclick = () => { sitio.hidePopover(); enviar('abrir', { texto: f.url }); };
      return b;
    }));
    if (sitio.matches(':popover-open')) abrirHueco(sitio);
  }
  $('abrir-sitio').classList.toggle('frenada', !!e.frenadas.length);
  const w = e.web;
  filaWeb.hidden = !w;
  if (!w) { estiloWeb.hidden = true; deEstilo = null; return; }
  for (const [k, b] of Object.entries(botonesWeb)) b.ariaPressed = !!w[k];
  botonesWeb.calidad.hidden = !/(^|\.)youtube\.com$/.test(w.sitio);
  if (deEstilo !== w.sitio) { if (guardaEstilo) guardarEstilo(); deEstilo = w.sitio; estiloWeb.value = w.css ?? ''; estiloWeb.hidden = true; }
  else if (document.activeElement !== estiloWeb && !guardaEstilo) estiloWeb.value = w.css ?? '';
}

function seccionWebs() {
  const c = el('div'), dicho = { valor: '' };
  alCambiar(cfg => {
    const firma = JSON.stringify(cfg.webs);
    if (firma === dicho.valor) return;
    dicho.valor = firma;
    const l = Object.entries(cfg.webs).sort(([a], [b]) => a.localeCompare(b));
    c.replaceChildren(...l.map(([s, w]) => el('div', { className: 'ajuste web' }, el('span', { className: 'nombre' }, s), el('span', { className: 'dato' }, [
      w.zoom && `${Math.round(w.zoom * 100)} %`, w.oscuro === true && 'Oscuro', w.oscuro === false && 'Sin oscurecer', w.mudo && 'Silenciada', w.despierta && 'Sin dormir', w.calidad && 'Calidad máxima', w.emergentes && 'Con emergentes', w.css && 'Estilo propio'].filter(Boolean).join(' · ')),
      botonIcono('', 'Quitar', PAPELERA, () => cambiarWeb(s, null)))), ...l.length ? [] : [el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, 'Ninguna'))]);
  });
  return c;
}
