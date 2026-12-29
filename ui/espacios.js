// Espacios, carpetas y clic derecho.
const ICONOS = ['M4 11l8-7 8 7v9h-5v-6H9v6H4z', 'M4 8h16v11H4zM9 8V5h6v3M4 13h16', 'M12 4l2.5 5 5.5.8-4 3.9 1 5.5-5-2.7-5 2.7 1-5.5-4-3.9 5.5-.8z', 'M12 6c-2-1.5-5-2-8-2v14c3 0 6 .5 8 2 2-1.5 5-2 8-2V4c-3 0-6 .5-8 2zM12 6v14',
  'M7 8h10a4 4 0 0 1 4 5l-1 4c-.5 2-3 2-4 0l-1-2H9l-1 2c-1 2-3.5 2-4 0l-1-4a4 4 0 0 1 4-5zM8 11v2M7 12h2M16 12h.01', 'M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
  'M8 8l-4 4 4 4M16 8l4 4-4 4M13 5l-2 14', 'M12 20C5 15 3 12 3 9a4.5 4.5 0 0 1 9-1 4.5 4.5 0 0 1 9 1c0 3-2 6-9 11z', 'M13 3L5 14h6l-1 7 8-11h-6z', 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18'];
const D = { paleta: 'M12 3a9 9 0 1 0 0 18c2 0 2-1.5 1.5-2.5-.8-1.7.3-3 2-3H18a3 3 0 0 0 3-3C21 7 17 3 12 3zM7.5 11v.01M11 7.5v.01M15.5 8.5v.01', carpeta: 'M3 6h6l2 2h10v11H3z', mas: 'M12 5v14M5 12h14', lapiz: 'M5 19l1-4L16 5l3 3L9 18zM14 7l3 3', punta: 'M9 6l6 6-6 6', atras: 'M15 6l-6 6 6 6', si: 'M5 12l5 5 9-10', ojo: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2',
  archivar: 'M4 5h16v4H4zM6 9v10h12V9M10 13h4', bajar: 'M12 4v11M7 11l5 5 5-5M5 20h14', mover: 'M4 12h15M13 6l6 6-6 6', guardar: 'M6 4h12v16l-6-4-6 4z' };
const iconoEspacio = n => ICONOS[n % ICONOS.length];
const contexto = $('contexto');

// La página abre un hueco con la forma del menú que se despliega.
const abrirHueco = m => { const r = m.getBoundingClientRect(); enviar('hueco', { x: r.x, y: r.y, ancho: r.width, alto: r.height }); };
for (const m of document.querySelectorAll('.flotante')) {
  m.addEventListener('beforetoggle', e => { if (e.newState === 'closed') enviar('hueco'); });
  m.addEventListener('toggle', e => { if (e.newState === 'open') abrirHueco(m); });
  m.onkeydown = e => {
    const paso = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!paso || e.target.closest('.editor')) return;
    e.preventDefault();
    const l = [...m.querySelectorAll('button:enabled')], i = l.indexOf(document.activeElement);
    l[i < 0 ? (paso > 0 ? 0 : l.length - 1) : (i + paso + l.length) % l.length].focus();
  };
}

addEventListener('resize', () => { for (const m of document.querySelectorAll(':popover-open')) m.hidePopover(); });

// Lo que queda debajo de un menú se recorta al mismo ritmo, para que detrás solo esté el cristal de la ventana.
const recortes = new Map();
function silueta(n, r, desdeAbajo, abierto) {
  const b = n.getBoundingClientRect(), alto = abierto ? r.height : 0, c = abierto ? 12 : 0;
  const x = r.x - b.x, y = (desdeAbajo ? r.bottom - alto : r.y) - b.y, x2 = x + r.width, y2 = y + alto, arco = `A${c} ${c} 0 0 1`;
  return `path(evenodd, "M-9999 -9999H19999V19999H-9999Z M${x + c} ${y}H${x2 - c}${arco} ${x2} ${y + c}V${y2 - c}${arco} ${x2 - c} ${y2}H${x + c}${arco} ${x} ${y2 - c}V${y + c}${arco} ${x + c} ${y}Z")`;
}
function recortarDebajo(m, duration = quieto.matches ? 0 : modo.ritmo ?? 220) {
  recortes.get(m)?.forEach(a => a.cancel());
  const r = m.getBoundingClientRect(), abajo = m.matches('.menu');
  recortes.set(m, [$('panel'), $('pagina')].filter(n => !n.hidden).map(n =>
    n.animate([false, true].map(si => ({ clipPath: silueta(n, r, abajo, si) })), { duration, easing: 'cubic-bezier(.215, .61, .355, 1)', fill: 'both' })));
}
function soltarRecortes() { for (const l of recortes.values()) l.forEach(a => a.cancel()); recortes.clear(); }
document.addEventListener('toggle', e => { if (e.target.popover && e.newState === 'open') recortarDebajo(e.target); }, true);
document.addEventListener('beforetoggle', e => {
  const m = e.target, l = recortes.get(m);
  if (!m.popover || e.newState !== 'closed' || !l) return;
  recortes.delete(m);
  for (const a of l) {
    const n = a.effect.target, [k0, k1] = a.effect.getKeyframes(), ahora = getComputedStyle(n).clipPath;
    a.cancel();
    n.animate([{ clipPath: ahora === 'none' ? k1.clipPath : ahora }, { clipPath: k0.clipPath }], { duration: quieto.matches ? 0 : modo.ritmo ?? 220, easing: 'cubic-bezier(.215, .61, .355, 1)' });
  }
}, true);

// Cada fila: [nombre, icono, acción, { marca, abre }] o null para separar.
let raton = [0, 0];
function rellenar(filas) {
  contexto.replaceChildren(...filas.filter(f => f !== undefined).map(f => {
    if (!f) return el('hr');
    if (f instanceof Node) return f;
    const [nombre, d, accion, { marca, abre } = {}] = f;
    const b = el('button', { role: 'menuitem' }, ...dibujo(d).childNodes, el('span', {}, nombre));
    if (marca || abre) { const s = dibujo(marca ? D.si : D.punta).firstChild; s.classList.add('marca'); b.append(s); }
    b.onclick = () => { if (!abre) contexto.hidePopover(); accion(); };
    return b;
  }));
  const abierto = contexto.matches(':popover-open');
  // Con el teclado en la barra, pulsar en la web se nota y lo cierra.
  if (!document.hasFocus()) enviar('foco');
  if (!abierto) contexto.showPopover();
  contexto.style.setProperty('--x', Math.max(8, Math.min(raton[0], innerWidth - contexto.offsetWidth - 8)) + 'px');
  contexto.style.setProperty('--y', Math.max(8, Math.min(raton[1], innerHeight - contexto.offsetHeight - 8)) + 'px');
  if (abierto) { abrirHueco(contexto); recortarDebajo(contexto, 0); }
}

// Editor de color del espacio a la vista, en el propio menú.
let mios = [];
function colorEspacio() {
  const antes = refrescos;
  refrescos = [];
  const editor = editorColor();
  mios = refrescos;
  refrescos = [...antes, ...mios];
  rellenar([editor]);
}
contexto.addEventListener('toggle', e => { if (e.newState === 'closed') { refrescos = refrescos.filter(f => !mios.includes(f)); mios = []; } });
// Hace algo en un espacio, pasando antes a él si no está a la vista.
const enEspacio = (id, que) => {
  if (id === modo.espacio) return que === 'color' ? colorEspacio() : nombrarEspacio();
  contexto.hidePopover();
  porNombrar = que;
  enviar('espacio', { que: 'ir', id });
};

let porNombrar;
const nuevaCarpeta = pestana => { porNombrar = 'carpeta'; enviar('carpeta', { que: 'nueva', pestana }); };
const nuevoEspacio = () => { porNombrar = 'espacio'; enviar('espacio', { que: 'nuevo' }); };
const nuevoTemporal = () => enviar('espacio', { que: 'nuevo', temporal: true });
const RELOJ = 'M7 4h10M7 20h10M8 4c0 5 8 5 8 10v6M16 4c0 5-8 5-8 10v6';
const creaEspacios = () => [['Nuevo espacio', ICONOS[9], nuevoEspacio], ['Nuevo espacio temporal', RELOJ, nuevoTemporal]];
function menuPestana(id) {
  const p = modo.pestanas.find(p => p.id === id);
  if (!p) return;
  const normal = p.url && !esPropia(p.url);
  const volver = ['Volver', D.atras, () => menuPestana(id), { abre: true }];
  const aCarpeta = () => rellenar([volver, null,
    ...modo.carpetas.filter(c => c.espacio === p.espacio).map(c => [c.nombre, D.carpeta, () => enviar('mover_pestana', { id, carpeta: c.id }), { marca: c.id === p.carpeta }]),
    p.carpeta ? ['Sacar de la carpeta', D.mover, () => enviar('mover_pestana', { id })] : undefined,
    ['Nueva carpeta', D.mas, () => nuevaCarpeta(id)]]);
  const aEspacio = () => rellenar([volver, null, ...modo.espacios.filter(s => s.id !== p.espacio).map(s => [s.nombre, iconoEspacio(s.icono), () => enviar('mover_pestana', { id, espacio: s.id })])]);
  rellenar([
    normal ? [p.fija ? 'Desfijar' : 'Fijar', P.fijar[1], () => enviar('fijar', { id })] : undefined,
    p.movida ? ['Fijar esta página', D.guardar, () => enviar('origen', { id })] : undefined,
    normal ? ['Mover a carpeta', D.carpeta, aCarpeta, { abre: true }] : undefined,
    modo.espacios.length > 1 ? ['Mover a espacio', D.mover, aEspacio, { abre: true }] : undefined,
    null,
    ...menuDividir(p),
    ['Mantener despierta', D.ojo, () => enviar('despertar', { id }), { marca: p.despierta }],
    p.viva && !p.activa && !filas.get(id)?.matches('.al-lado') ? ['Dormir', P.dormir[1], () => enviar('dormir', { id })] : undefined,
    null,
    !p.fija && normal && !modo.espacios.find(s => s.id === p.espacio)?.temporal ? ['Archivar', D.archivar, () => enviar('archivo', { que: 'archivar', id })] : undefined,
    p.fija && p.viva ? ['Descargar', D.bajar, () => enviar('cerrar', { id })] : undefined,
    [p.fija ? 'Eliminar' : 'Cerrar', p.fija ? PAPELERA : P.cerrar[1], () => enviar('eliminar', { id })],
  ]);
}
function menuCarpeta(c, f) {
  rellenar([
    ['Cambiar nombre', D.lapiz, () => nombrarCarpeta(c, f)],
    null,
    ['Eliminar carpeta', PAPELERA, () => enviar('carpeta', { que: 'borrar', id: c.id })],
  ]);
}
function menuEspacio(s) {
  const iconos = el('div', { className: 'iconos' }, ...ICONOS.map((d, icono) => {
    const b = el('button', { role: 'radio', ariaLabel: 'Icono ' + (icono + 1), ariaChecked: icono === s.icono % ICONOS.length }, ...dibujo(d).childNodes);
    b.onclick = () => { contexto.hidePopover(); enviar('espacio', { que: 'icono', id: s.id, icono }); };
    return b;
  }));
  rellenar([
    ['Cambiar nombre', D.lapiz, () => enEspacio(s.id, 'espacio')],
    ['Cambiar color', D.paleta, () => enEspacio(s.id, 'color'), { abre: true }],
    null, iconos, null,
    ...creaEspacios(),
    modo.espacios.some(o => o.id !== s.id && (s.temporal || !o.temporal)) ? ['Eliminar espacio', PAPELERA, () => enviar('espacio', { que: 'borrar', id: s.id })] : undefined,
  ]);
}
// Un clic fuera lo cierra siempre, aunque ese clic sirva además para otra cosa.
addEventListener('pointerdown', e => { if (contexto.matches(':popover-open') && !contexto.contains(e.target)) contexto.hidePopover(); }, true);
addEventListener('contextmenu', e => {
  if (e.target.closest('input, textarea')) return;
  e.preventDefault();
  raton = [e.clientX, e.clientY];
  const f = e.target.closest('.p, .c, #espacios button[data-id], #espacio');
  if (f?.matches('.p')) return menuPestana(+f.dataset.id);
  if (f?.matches('.c')) return menuCarpeta(modo.carpetas.find(c => c.id === +f.dataset.id), f);
  if (f) return menuEspacio(modo.espacios.find(s => s.id === +(f.dataset.id ?? modo.espacio)));
  if (e.target.closest('#panel') && !e.target.closest('header, footer, .menu'))
    rellenar([['Nueva pestaña', D.mas, () => enviar('nueva')], ['Nueva carpeta', D.carpeta, () => nuevaCarpeta()], ...creaEspacios()]);
});

function renombrar(n, fin) {
  if (n.nextSibling?.matches?.('.renombrar')) return;
  const i = el('input', { className: 'renombrar', value: n.textContent, maxLength: 40, spellcheck: false, ariaLabel: 'Nombre' });
  let hecho = false;
  const acabar = si => { if (hecho) return; hecho = true; i.remove(); n.hidden = false; if (si && i.value.trim()) fin(i.value.trim()); pintarEspacios(modo); if (vacia()) abrirBuscador(); };
  i.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') acabar(true); if (e.key === 'Escape') acabar(false); };
  i.onblur = () => acabar(true);
  i.onclick = i.ondblclick = e => e.stopPropagation();
  n.hidden = true;
  n.after(i);
  i.focus();
  i.select();
}
const nombrarCarpeta = (c, f) => renombrar(f.querySelector('span'), nombre => enviar('carpeta', { que: 'nombre', id: c.id, nombre }));
const nombrarEspacio = () => { const id = modo.espacio; $('espacio').hidden = false; renombrar($('espacio').firstChild, nombre => enviar('espacio', { que: 'nombre', id, nombre })); };
$('espacio').ondblclick = nombrarEspacio;

// Arrastrar pestañas para ordenarlas o llevarlas a una carpeta o a un espacio.
// Al empezar se ofrece también a las demás ventanas de Majin, con un número que solo sirve para recogerla.
const PASE = 'application/x-majin-pestana';
let arrastrada, caida = false, visita;
const deFuera = e => arrastrada === undefined && !modo.privada && !!e.dataTransfer?.types.includes(PASE);
// Llega una pestaña de otra ventana: el lateral sale y se queda mientras siga encima.
window.llegaVisita = () => {
  if (arrastrada !== undefined || modo.privada) return;
  const nueva = visita === undefined;
  clearTimeout(visita);
  visita = setTimeout(() => { visita = undefined; limpiarArrastre(); revisar(); }, 800);
  if (nueva) revisar();
};
addEventListener('dragover', e => { if (deFuera(e)) llegaVisita(); });
const limpiarArrastre = () => { for (const n of document.querySelectorAll('.sobre, .sobre-antes, .sobre-despues')) n.classList.remove('sobre', 'sobre-antes', 'sobre-despues'); };
function destino(e) {
  const n = e.target.closest?.('.p, .c, #espacios button[data-id], #lista, #nueva');
  if (!n || +n.dataset.id === arrastrada && n.matches('.p')) return;
  if (n.matches('.p')) {
    const q = modo.pestanas.find(p => p.id === +n.dataset.id), r = n.getBoundingClientRect(), despues = e.clientY > r.y + r.height / 2;
    return q && [n, despues ? 'sobre-despues' : 'sobre-antes', { junto: q.id, despues, carpeta: q.carpeta, fija: q.fija }];
  }
  if (n.matches('.c')) return [n, 'sobre', { carpeta: +n.dataset.id }];
  if (n.matches('#espacios button')) return [n, 'sobre', { espacio: +n.dataset.id }];
  return [n, '', { fija: false }];
}
$('panel').addEventListener('dragstart', e => {
  const f = e.target.closest?.('.p');
  if (!f) return e.preventDefault();
  arrastrada = +f.dataset.id;
  caida = false;
  e.dataTransfer.effectAllowed = 'move';
  if (!modo.privada) {
    const pase = [...crypto.getRandomValues(new Uint8Array(16))].map(b => b.toString(16).padStart(2, '0')).join('');
    e.dataTransfer.setData(PASE, pase);
    enviar('ofrecer_pestana', { id: arrastrada, pase });
  }
  f.classList.add('arrastrada');
});
// Se acepta ya al entrar: si se suelta enseguida, no llega a haber un dragover.
$('panel').addEventListener('dragenter', e => { if (deFuera(e)) { e.preventDefault(); llegaVisita(); } });
$('panel').addEventListener('dragover', e => {
  const ajena = deFuera(e);
  if (arrastrada === undefined && !ajena) return;
  limpiarArrastre();
  const d = destino(e) || (ajena && [$('panel'), '', { fija: false }]);
  if (!d) return;
  e.preventDefault();
  if (d[1]) d[0].classList.add(d[1]);
});
$('panel').addEventListener('drop', e => {
  if (deFuera(e)) {
    e.preventDefault();
    limpiarArrastre();
    return enviar('recibir_pestana', { pase: e.dataTransfer.getData(PASE), ...(destino(e)?.[2] ?? { fija: false }) });
  }
  const d = arrastrada !== undefined && destino(e);
  if (d) { e.preventDefault(); caida = true; enviar('mover_pestana', { id: arrastrada, ...d[2] }); }
});
addEventListener('dragend', e => {
  // Si la recoge otra ventana, se va de esta. Sin sitio donde caer puede haberse soltado fuera: Majin mira dónde está el ratón y, si salió, la abre en otra.
  if (arrastrada !== undefined) enviar('soltar_pestana', { id: arrastrada, como: caida ? 'dentro' : e.dataTransfer?.dropEffect === 'none' ? 'nada' : 'otra' });
  limpiarArrastre(); filas.get(arrastrada)?.classList.remove('arrastrada'); arrastrada = undefined;
});

const cabeceras = new Map(), corte = el('hr', { id: 'corte' });
function cabecera(c) {
  let f = cabeceras.get(c.id);
  if (!f) {
    f = el('div', { className: 'c', tabIndex: 0, role: 'button' }, ...dibujo(D.carpeta).childNodes, el('span'), ...dibujo(D.punta).childNodes);
    f.lastChild.classList.add('punta');
    f.dataset.id = c.id;
    f.onclick = () => enviar('carpeta', { que: 'abrir', id: c.id });
    f.onkeydown = e => { if (e.key === 'Enter') f.click(); };
    cabeceras.set(c.id, f);
  }
  f.dataset.globo = c.nombre;
  f.ariaExpanded = c.abierta;
  f.classList.toggle('abierta', c.abierta);
  f.querySelector('span').textContent = c.nombre;
  return f;
}

// Coloca las filas en orden moviendo solo las que cambian; las que se están plegando se quedan donde están.
let espacioVisto, carpetasVistas = new Set();
function pintarEspacios(e) {
  const aqui = e.pestanas.filter(p => p.espacio === e.espacio), lista = $('lista');
  const cambia = espacioVisto !== undefined && espacioVisto !== e.espacio;
  const sitio = id => e.espacios.findIndex(s => s.id === id);
  const orden = [], suave = { duration: quieto.matches ? 0 : e.ritmo * 1.3, easing: 'cubic-bezier(.215, .61, .355, 1)' };
  const lado = cambia && (sitio(e.espacio) > sitio(espacioVisto) ? 1 : -1) * e.ancho * .7;
  // La lista anterior sale por un lado mientras la nueva entra por el otro.
  if (cambia && suave.duration) {
    const r = lista.getBoundingClientRect(), copia = lista.cloneNode(true);
    copia.removeAttribute('id');
    copia.className = 'saliente';
    copia.inert = true;
    Object.assign(copia.style, { left: r.x + 'px', top: r.y + 'px', width: r.width + 'px', height: r.height + 'px' });
    document.body.append(copia);
    copia.scrollTop = lista.scrollTop;
    copia.animate([{ translate: '0', opacity: 1 }, { translate: -lado + 'px', opacity: 0 }], { ...suave, fill: 'both' }).finished.finally(() => copia.remove());
  }
  const meter = p => { const f = filas.get(p.id); f.classList.toggle('dentro', !!p.carpeta); orden.push(f); };
  aqui.filter(p => p.fija && !p.carpeta).forEach(meter);
  for (const c of e.carpetas.filter(c => c.espacio === e.espacio)) {
    orden.push(cabecera(c));
    aqui.filter(p => p.carpeta === c.id && (c.abierta || p.activa)).forEach(meter);
  }
  if (orden.length) orden.push(corte);
  aqui.filter(p => !p.fija).forEach(meter);
  const quedan = new Set(orden);
  for (const n of [...lista.children]) {
    if (quedan.has(n) || (n.inert && !cambia)) continue;
    // Al cerrar una carpeta sus pestañas se pliegan.
    if (!cambia && n.matches('.p') && espacioVisto === e.espacio && aqui.some(p => p.id === +n.dataset.id)) plegar(n, 'reverse').finished.then(a => { a.cancel(); n.inert = false; if (!n.matches('.vista')) n.remove(); }, () => {});
    else n.remove();
    n.classList.remove('vista');
  }
  let sig = lista.firstChild;
  for (const n of orden) {
    while (sig?.inert && !quedan.has(sig)) sig = sig.nextSibling;
    const nueva = !n.isConnected || n.inert;
    if (n.inert) { n.getAnimations().forEach(a => a.cancel()); n.inert = false; }
    n.classList.add('vista');
    if (n === sig) sig = sig.nextSibling; else lista.insertBefore(n, sig);
    if (nueva && !cambia && n.matches('.p')) plegar(n, 'normal');
  }
  if (cambia) {
    for (const n of [lista, $('espacio')]) n.animate([{ opacity: 0, translate: lado + 'px' }, { opacity: 1, translate: '0' }], suave);
  }
  espacioVisto = e.espacios.length ? e.espacio : undefined;

  const actual = e.espacios.find(s => s.id === e.espacio);
  $('espacio').firstChild.textContent = actual?.nombre ?? '';
  $('espacio').classList.toggle('temporal', !!actual?.temporal);
  $('espacio').hidden = e.espacios.length < 2 && !actual?.temporal && !$('espacio').querySelector('input');
  const firma = JSON.stringify([e.espacio, e.espacios.map(s => [s.id, s.nombre, s.icono, s.temporal])]);
  if ($('espacios').dataset.firma !== firma) {
    $('espacios').dataset.firma = firma;
    const mas = botonIcono('mas', 'Nuevo espacio', D.mas, nuevoEspacio);
    $('espacios').replaceChildren(...e.espacios.map(s => {
      const b = botonIcono('', s.nombre, iconoEspacio(s.icono), () => enviar('espacio', { que: 'ir', id: s.id }));
      b.dataset.id = s.id;
      b.classList.toggle('temporal', s.temporal);
      if (s.id === e.espacio) b.ariaCurrent = 'true';
      return b;
    }), mas);
  }
  // Lo recién creado se nombra en el sitio.
  const nueva = e.carpetas.find(c => !carpetasVistas.has(c.id));
  carpetasVistas = new Set(e.carpetas.map(c => c.id));
  for (const id of cabeceras.keys()) if (!carpetasVistas.has(id)) cabeceras.delete(id);
  if (porNombrar === 'carpeta' && nueva) { porNombrar = ''; nombrarCarpeta(nueva, cabeceras.get(nueva.id)); }
  if (porNombrar && cambia) {
    const que = porNombrar;
    porNombrar = '';
    // La página recién mostrada se queda con el teclado: se recupera antes de seguir.
    setTimeout(() => { enviar('foco'); que === 'color' ? colorEspacio() : nombrarEspacio(); }, e.ritmo);
  }
}
