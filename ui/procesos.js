// Monitor de procesos: memoria y procesador de cada pestaña y de cada parte de Majin.
const PARTES = {
  nucleo: ['Majin', 'M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4'],
  interfaz: ['Interfaz', 'M4 5h16v14H4zM9 5v14M4 10h5M4 14h5'],
  graficos: ['Gráficos', 'M4 5h16v11H4zM9 20h6M12 16v4'],
  motor: ['Motor del navegador', 'M4 12h3l2-6 4 12 2-6h5'],
  red: ['Red', ICONOS[9]],
  audio: ['Audio', 'M4 10v4h4l5 4V6L8 10zM16 9a4 4 0 0 1 0 6'],
  almacenamiento: ['Almacenamiento', 'M5 6c0-1.7 3-3 7-3s7 1.3 7 3v12c0 1.7-3 3-7 3s-7-1.3-7-3zM5 6c0 1.7 3 3 7 3s7-1.3 7-3M5 12c0 1.7 3 3 7 3s7-1.3 7-3'],
  camara: ['Cámara y micrófono', 'M4 7h11v10H4zM15 10l5-3v10l-5-3'],
  servicios: ['Otros servicios', 'M4 6h16M4 12h16M4 18h16'],
  extensiones: ['Extensiones', SECCIONES.find(s => s[0] === 'Extensiones')[1]],
  marcos: ['Marcos compartidos', 'M3 4h18v16H3zM8 9h8v6H8z'],
  ventanas: ['Otras ventanas', 'M4 8h12v11H4zM8 8V5h12v11h-4'],
  fondo: ['Segundo plano', P.dormir[1]],
};
// Lo que se puede hacer para que cada parte gaste menos.
const irAjustes = nombre => { seccion = SECCIONES.findIndex(s => s[0] === nombre); enviar('ajustes'); };
const DORMIR_TODAS = () => [['Dormir pestañas', P.dormir[1], () => { enviar('liberar'); enviar('procesos', { que: 'ver' }); }]];
const REDUCIR = {
  graficos: () => [
    ['Aceleración gráfica', PARTES.graficos[1], () => poner({ gpu: !modo.cfg.gpu }), { marca: modo.cfg.gpu }],
    ['Reserva de vídeo', 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4', () => irAjustes('General')],
  ],
  interfaz: () => [
    ['Efecto cristal', 'M4 5h16v14H4zM8 15l8-8', () => poner({ cristal: !modo.cfg.cristal }), { marca: modo.cfg.cristal }],
    ['Animaciones', 'M5 12h4l3-6 3 12 3-6h1', () => poner({ animacion_ms: modo.cfg.animacion_ms ? 0 : 220 }), { marca: modo.cfg.animacion_ms > 0 }],
  ],
  nucleo: () => modo.cfg.vpn ? [['VPN', 'M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6z', () => poner({ vpn: false }), { marca: true }]] : DORMIR_TODAS(),
  motor: DORMIR_TODAS,
  fondo: DORMIR_TODAS,
  ventanas: DORMIR_TODAS,
  marcos: DORMIR_TODAS,
  extensiones: () => [['Extensiones', PARTES.extensiones[1], () => irAjustes('Extensiones')]],
};
const COLUMNAS = { nombre: 'Nombre', cpu: 'Procesador', ram: 'Memoria' };
let ordenProcesos = 'ram', ultimos = [], relojProcesos, monitor = null;
const porciento = n => n === null ? '–' : n.toLocaleString('es', { maximumFractionDigits: 1 }) + ' %';

// Las pestañas que comparten un proceso van juntas: no se sabe cuánto es de cada una.
function agrupar(lista) {
  const grupos = [];
  for (const p of lista) {
    const g = { clave: p.tipo, ids: new Set(p.pestanas), ram: p.ram, cpu: p.cpu };
    for (let i = grupos.length; i--;) {
      const o = grupos[i];
      if (g.ids.size ? ![...g.ids].some(id => o.ids.has(id)) : o.clave !== g.clave) continue;
      o.ids.forEach(id => g.ids.add(id));
      g.ram += o.ram;
      g.cpu = g.cpu === null && o.cpu === null ? null : g.cpu + o.cpu;
      grupos.splice(i, 1);
    }
    grupos.push(g);
  }
  return grupos;
}
function dato(nombre) {
  const v = el('b'), i = el('i');
  return { v, i, n: el('div', { className: 'tarjeta dato' }, el('span', {}, nombre), v, el('div', { className: 'medida' }, i)) };
}
function abrirMonitor() {
  const ram = dato('Memoria'), cpu = dato('Procesador'), vivas = dato('Pestañas despiertas');
  const cabeza = el('div', { className: 'proceso cabeza' }, ...Object.entries(COLUMNAS).map(([k, n]) => {
    const b = el('button', {}, n, dibujo('M7 10l5 5 5-5'));
    b.dataset.orden = k;
    b.onclick = () => { ordenProcesos = k; pintarProcesos(ultimos); };
    return b;
  }));
  const boton = el('button', { className: 'caja liberar' }, dibujo(P.dormir[1]), 'Liberar memoria');
  const pedir = () => { if (!document.hidden) enviar('procesos', { que: 'ver' }); };
  boton.onclick = () => { enviar('liberar'); pedir(); };
  const abiertas = el('div', { className: 'tarjeta' }), partes = el('div', { className: 'tarjeta' });
  monitor = { ram, cpu, vivas, cabeza, abiertas, partes, filas: new Map() };
  $('contenido').replaceChildren(el('div', { className: 'titulo' }, el('h1', {}, 'Procesos'), boton), el('div', { className: 'datos' }, ram.n, cpu.n, vivas.n),
    cabeza, el('section', {}, el('h2', {}, 'Pestañas'), abiertas), el('section', {}, el('h2', {}, 'Navegador'), partes));
  pedir();
  // La segunda lectura, pronto: el procesador se mide entre dos.
  setTimeout(pedir, 400);
  relojProcesos = setInterval(pedir, 1500);
}
function cerrarMonitor() { clearInterval(relojProcesos); monitor = null; ultimos = []; }

function filaProceso(g) {
  const cara = el('span', { className: 'cara' }), nombre = el('button', { className: 'quien', disabled: !g.suyas.length }), cpu = el('output'), ram = el('output'), i = el('i'), botones = el('span', { className: 'botones' });
  if (g.suyas.length) {
    nombre.onclick = () => enviar('activar', { id: g.suyas[0].id });
    const todas = op => () => { for (const s of g.suyas) enviar(op, { id: s.id }); enviar('procesos', { que: 'ver' }); };
    botones.append(botonIcono('', 'Dormir', P.dormir[1], todas('dormir')), botonIcono('', 'Cerrar', P.cerrar[1], todas('cerrar')));
  } else if (REDUCIR[g.clave]) {
    const b = botonIcono('', 'Reducir', 'M4 14a8 8 0 1 1 16 0M12 14l4-4M8 18h8', () => { const r = b.getBoundingClientRect(); raton = [r.left, r.bottom + 4]; rellenar(REDUCIR[g.clave]()); });
    botones.append(b);
  }
  return { cara, nombre, cpu, ram, i, n: el('div', { className: 'proceso' }, el('div', { className: 'nombre' }, cara, nombre, botones), cpu, el('div', {}, ram, el('div', { className: 'medida' }, i))) };
}
function pintarProcesos(lista) {
  if (!monitor) return;
  ultimos = lista;
  const suma = k => lista.reduce((t, p) => t + (p[k] ?? 0), 0), total = suma('ram'), uso = lista.every(p => p.cpu === null) ? null : suma('cpu');
  const webs = modo.pestanas.filter(p => p.url && !esPropia(p.url)), despiertas = webs.filter(p => p.viva).length;
  const ver = (d, t, parte) => { d.v.textContent = t; d.i.style.width = Math.min(100, parte * 100) + '%'; };
  ver(monitor.ram, `${tam(Math.round(total))} de ${tam(modo.limite)}`, total / modo.limite);
  ver(monitor.cpu, porciento(uso), (uso ?? 0) / 100);
  ver(monitor.vivas, `${despiertas} de ${webs.length}`, despiertas / (webs.length || 1));
  for (const b of monitor.cabeza.children) b.ariaPressed = b.dataset.orden === ordenProcesos;
  const grupos = agrupar(lista).map(g => {
    const suyas = modo.pestanas.filter(p => g.ids.has(p.id));
    return { ...g, suyas, id: suyas.length ? suyas.map(p => p.id).join() : g.clave, nombre: suyas.map(p => p.titulo || p.url).join(' · ') || PARTES[g.clave]?.[0] };
  }).filter(g => g.nombre);
  grupos.sort((a, b) => ordenProcesos === 'nombre' ? a.nombre.localeCompare(b.nombre) : b[ordenProcesos] - a[ordenProcesos]);
  const mayor = Math.max(1, ...grupos.map(g => g.ram)), sitio = [[], []];
  for (const g of grupos) {
    if (!monitor.filas.has(g.id)) monitor.filas.set(g.id, filaProceso(g));
    const f = monitor.filas.get(g.id), p = g.suyas[0], cara = p ? filas.get(p.id)?.firstChild.cloneNode(true) : dibujo(PARTES[g.clave][1]);
    if (cara && !f.cara.firstChild?.isEqualNode(cara)) f.cara.replaceChildren(cara);
    f.nombre.textContent = g.nombre;
    f.cpu.textContent = porciento(g.cpu);
    f.ram.textContent = tam(Math.round(g.ram));
    f.i.style.width = g.ram / mayor * 100 + '%';
    sitio[p ? 0 : 1].push(f.n);
  }
  for (const id of monitor.filas.keys()) if (!grupos.some(g => g.id === id)) monitor.filas.delete(id);
  // Sin recolocar lo que ya está en su sitio, para no soltar el botón que se pulsa.
  [monitor.abiertas, monitor.partes].forEach((caja, k) => {
    if (sitio[k].length !== caja.children.length || sitio[k].some((n, i) => n !== caja.children[i])) caja.replaceChildren(...sitio[k]);
    caja.parentElement.hidden = !sitio[k].length;
  });
}

// Menú de memoria, junto a la barra de uso.
for (const i of document.querySelectorAll('#memoria [data-num]')) {
  const caja = i.closest('label');
  i.oninput = () => caja.classList.remove('mal');
  i.onchange = () => {
    const n = +i.value.trim(), bien = Number.isInteger(n) && n >= 1 && n <= +i.dataset.max;
    caja.classList.toggle('mal', !bien);
    if (bien) poner({ [i.dataset.num]: n });
  };
  i.onkeydown = e => { if (e.key === 'Enter') i.blur(); };
}
$('liberar').onclick = () => { $('memoria').hidePopover(); enviar('liberar'); };
$('monitor').onclick = () => { $('memoria').hidePopover(); enviar('procesos'); };
// Contraída no hay sitio para el menú.
$('abrir-memoria').onclick = e => { if (modo.cfg.contraida) { e.preventDefault(); enviar('procesos'); } };
function pintarMemoria(c) {
  for (const i of document.querySelectorAll('#memoria [data-num]')) if (document.activeElement !== i && !i.closest('.mal')) i.value = c[i.dataset.num];
}
