// Pantalla dividida: el divisor entre las dos páginas y los lados donde soltar una pestaña.
const DOS = { izq: 'M4 5h16v14H4zM11 5v14M7.5 9v6', der: 'M4 5h16v14H4zM13 5v14M16.5 9v6', junta: 'M4 5h16v14H4zM12 5v14', girar: 'M4 9h14M14 5l4 4-4 4M20 15H6M10 11l-4 4 4 4' };
const dividir = (que, mas) => enviar('dividir', { que, ...mas });
const divisor = el('button', { ariaLabel: 'Tamaño' }), dos = el('div', { id: 'dos', hidden: true }, el('div'), divisor, el('div'));
const lados = el('div', { id: 'lados', hidden: true }, el('div', { ariaLabel: 'Izquierda' }, dibujo(DOS.izq)), el('div', { ariaLabel: 'Derecha' }, dibujo(DOS.der)));
$('espera').before(dos, lados);

let parteNueva, tirando = false;
const ponerParte = n => {
  const pide = parteNueva === undefined;
  parteNueva = Math.min(.8, Math.max(.2, n));
  dos.style.setProperty('--parte', parteNueva);
  if (pide) requestAnimationFrame(() => { dividir('parte', { parte: parteNueva }); parteNueva = undefined; });
};
divisor.onpointerdown = e => { if (e.button) return; tirando = true; divisor.setPointerCapture(e.pointerId); divisor.classList.add('tirando'); };
divisor.onpointermove = e => { if (!tirando) return; const r = dos.getBoundingClientRect(); ponerParte((e.clientX - r.x - 4) / (r.width - 8)); };
divisor.onlostpointercapture = () => { tirando = false; divisor.classList.remove('tirando'); };
divisor.ondblclick = () => ponerParte(.5);
divisor.onkeydown = e => { const n = { ArrowLeft: -.05, ArrowRight: .05 }[e.key]; if (n) { e.preventDefault(); ponerParte(+dos.style.getPropertyValue('--parte') + n); } };

function pintarDividida(e) {
  const d = e.dividida;
  for (const c of [dos, lados]) c.classList.toggle('suelta', e.ocultar);
  dos.hidden = !d?.visible;
  if (d) {
    const activa = e.pestanas.find(p => p.activa)?.id;
    if (!tirando) dos.style.setProperty('--parte', d.parte);
    dos.firstChild.classList.toggle('manda', d.izq === activa);
    dos.lastChild.classList.toggle('manda', d.der === activa);
  }
  for (const [id, f] of filas) f.classList.toggle('al-lado', !!d && (id === d.izq || id === d.der));
  situarEspera();
}
// La animación de carga, solo en el lado de la que manda.
function situarEspera() {
  const caja = $('espera'), lado = !dos.hidden && dos.querySelector('.manda'), r = lado && lado.getBoundingClientRect();
  caja.style.left = r ? r.x + 'px' : '';
  caja.style.right = r ? innerWidth - r.right + 'px' : '';
}
new ResizeObserver(situarEspera).observe(dos);

const divisible = p => !!p?.url && !esPropia(p.url);
const menuDividir = p => {
  const activa = modo.pestanas.find(p => p.activa), d = modo.dividida;
  if (d && (p.id === d.izq || p.id === d.der)) return [['Cambiar de lado', DOS.girar, () => dividir('girar', { id: p.id })], ['Quitar pantalla dividida', DOS.junta, () => dividir('separar', { id: p.id })], null];
  if (p.activa || !divisible(p) || !divisible(activa)) return [];
  return [['Dividir a la izquierda', DOS.izq, () => dividir('juntar', { id: p.id, izquierda: true })], ['Dividir a la derecha', DOS.der, () => dividir('juntar', { id: p.id })], null];
};

// Al sacar una pestaña del lateral, la página deja libres sus dos lados.
const ensenarLados = si => { if (si === !lados.hidden) return; lados.hidden = !si; dividir('soltando', { si }); };
$('panel').addEventListener('dragleave', e => {
  if (arrastrada === undefined || $('panel').contains(e.relatedTarget)) return;
  const p = modo.pestanas.find(p => p.id === arrastrada);
  if (p && !p.activa && divisible(p) && divisible(modo.pestanas.find(p => p.activa))) ensenarLados(true);
});
for (const n of lados.children) {
  n.ondragenter = n.ondragover = e => { if (arrastrada === undefined) return; e.preventDefault(); n.classList.add('encima'); };
  n.ondragleave = () => n.classList.remove('encima');
  n.ondrop = e => { e.preventDefault(); n.classList.remove('encima'); caida = true; const id = arrastrada; ensenarLados(false); dividir('juntar', { id, izquierda: n === lados.firstChild }); };
}
addEventListener('dragend', () => { for (const n of lados.children) n.classList.remove('encima'); ensenarLados(false); });
