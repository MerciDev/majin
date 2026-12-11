// Herramienta de PDF de Majin: todo ocurre en esta página, sin servidores.
// pdf.js pinta las páginas y pdf-lib escribe el resultado.
import * as pdfjs from './pdf.min.mjs';

pdfjs.GlobalWorkerOptions.workerSrc = './pdf.worker.min.mjs';
const { PDFDocument, StandardFonts, degrees, rgb, BlendMode } = window.PDFLib;
const $ = id => document.getElementById(id);
const el = (etiqueta, clase, hijos = []) => { const e = document.createElement(etiqueta); if (clase) e.className = clase; e.append(...hijos); return e; };
const icono = d => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.innerHTML = `<path d="${d}"/>`; return s; };
const I = {
  si: 'M5 12l5 5 9-10', girar: 'M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5', borrar: 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13', mas: 'M12 5v14M5 12h14',
};
const A4 = [595.28, 841.89];
const TONOS = ['#6d4aff', '#ff4f9a', '#18c3ff', '#22c55e', '#f59e0b', '#ef4444', '#14b8a6'];
const COLORES = { texto: ['#1d1b29', '#e11d48', '#2563eb', '#16a34a', '#ffffff'], caja: ['#ffffff', '#000000', '#f1efe8'], marca: ['#fde047', '#86efac', '#f9a8d4', '#93c5fd'] };
const TINTAS = ['#1d1b29', '#1e3a8a', '#6d4aff'];
const LETRAS = ['"Segoe Script", "Snell Roundhand", cursive', '"Brush Script MT", "Bradley Hand", cursive', '"Ink Free", "Chalkboard SE", cursive', '"Lucida Handwriting", "Apple Chancery", cursive'];
const dpr = () => Math.min(window.devicePixelRatio || 1, 2.5);

let fuentes = [], paginas = [], seleccion = new Set(), ultimo = null, historial = [], ocupado = false, sig = 1;
const opciones = { marca: '', opacidad: 18, numeros: '', comprimir: '', separar: 'cada' };
const editor = { util: 'mover', sel: null, color: { texto: COLORES.texto[0], caja: COLORES.caja[0], marca: COLORES.marca[0] }, tam: 14 };
const nuevoId = () => sig++;
const porId = id => paginas.find(p => p.id === +id);
const giro = p => (p.base + p.rot) % 360;
const medidas = p => (giro(p) % 180 ? [p.H, p.W] : [p.W, p.H]);
const copiar = p => ({ ...p, id: nuevoId(), anots: p.anots.map(a => ({ ...a })) });

/* ───────── Abrir ───────── */
async function cargar(lista) {
  const archivos = [...lista].filter(f => /pdf$/i.test(f.type) || /\.pdf$/i.test(f.name) || f.type.startsWith('image/'));
  if (!archivos.length || ocupado) return;
  ocupado = true;
  guardarHistorial();
  aviso('Abriendo…');
  let fallos = 0;
  for (const [i, a] of archivos.entries()) {
    try {
      const bytes = new Uint8Array(await a.arrayBuffer());
      if (a.type.startsWith('image/')) await cargarImagen(a, bytes); else await cargarPdf(a.name, bytes);
    } catch (e) { if (e !== 'cancelado') fallos++; }
    progreso((i + 1) / archivos.length);
  }
  ocupado = false;
  if (!paginas.length) { historial.pop(); avisoFin('No se pudo abrir', true); return; }
  const pdfs = fuentes.filter(f => f.tipo === 'pdf');
  $('nombre').textContent = fuentes.length === 1 ? fuentes[0].nombre : `${fuentes.length} archivos`;
  $('grupo-formulario').hidden = !pdfs.some(f => f.campos);
  if (document.body.dataset.vista === 'inicio') ir('organizar'); else repintar();
  fallos ? avisoFin('No se pudo abrir', true) : avisoFin(`${paginas.length} páginas`);
}

async function cargarPdf(nombre, bytes) {
  const tarea = pdfjs.getDocument({ data: bytes.slice(), useSystemFonts: true });
  let cancelado = false;
  tarea.onPassword = async (dar, motivo) => {
    const c = await pedirClave(nombre, motivo === pdfjs.PasswordResponses.INCORRECT_PASSWORD);
    if (c == null) { cancelado = true; tarea.destroy(); } else dar(c);
  };
  let doc;
  try { doc = await tarea.promise; } catch (e) { throw cancelado ? 'cancelado' : e; }
  const f = { id: nuevoId(), nombre, tipo: 'pdf', bytes, doc, color: TONOS[fuentes.length % TONOS.length], campos: null };
  fuentes.push(f);
  // Los formularios se buscan después, sin hacer esperar.
  if (bytes.length < 30e6) PDFDocument.load(bytes, { ignoreEncryption: true, updateMetadata: false }).then(l => {
    if (l.getForm().getFields().length) { f.campos = {}; $('grupo-formulario').hidden = false; }
  }).catch(() => {});
  for (let i = 1; i <= doc.numPages; i++) {
    const p = await doc.getPage(i), [x0, y0, x1, y1] = p.view;
    paginas.push({ id: nuevoId(), f, n: i - 1, base: p.rotate, rot: 0, W: x1 - x0, H: y1 - y0, anots: [] });
  }
}

async function cargarImagen(a, bytes) {
  let url = URL.createObjectURL(new Blob([bytes], { type: a.type })), img = await imagen(url), mime = a.type;
  if (!/jpe?g|png/.test(mime)) {
    const c = lienzo(img.naturalWidth, img.naturalHeight);
    c.getContext('2d').drawImage(img, 0, 0);
    bytes = await bytesDe(c, 'image/png');
    mime = 'image/png';
  }
  const f = { id: nuevoId(), nombre: a.name, tipo: 'img', bytes, mime, img, color: TONOS[fuentes.length % TONOS.length] };
  fuentes.push(f);
  const apaisada = img.naturalWidth > img.naturalHeight;
  paginas.push({ id: nuevoId(), f, n: 0, base: 0, rot: 0, W: apaisada ? A4[1] : A4[0], H: apaisada ? A4[0] : A4[1], anots: [] });
}

const imagen = src => new Promise((ok, mal) => { const i = new Image(); i.onload = () => ok(i); i.onerror = mal; i.src = src; });
const lienzo = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });
const bytesDe = (c, tipo, q) => new Promise(ok => c.toBlob(async b => ok(new Uint8Array(await b.arrayBuffer())), tipo, q));

function pedirClave(nombre, mal) {
  return new Promise(ok => {
    const d = $('clave'), v = $('clave-valor');
    $('clave-nombre').textContent = nombre;
    v.value = '';
    d.classList.toggle('mal', mal);
    d.returnValue = '';
    d.onclose = () => ok(d.returnValue === 'si' && v.value ? v.value : null);
    d.showModal();
  });
}
$('clave-valor').onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); $('clave').close('si'); } };

/* ───────── Pintar páginas ───────── */
async function dibujar(p, c, escala) {
  const [w, h] = medidas(p);
  c._tarea?.cancel();
  c.width = Math.max(1, Math.round(w * escala));
  c.height = Math.max(1, Math.round(h * escala));
  const ctx = c.getContext('2d');
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, c.width, c.height);
  if (p.f?.tipo === 'pdf') {
    const pag = await p.f.doc.getPage(p.n + 1);
    const vp = pag.getViewport({ scale: escala, rotation: giro(p) });
    c._tarea = pag.render({ canvasContext: ctx, canvas: c, viewport: vp });
    try { await c._tarea.promise; } catch { return false; } finally { c._tarea = null; }
  } else if (p.f?.tipo === 'img') {
    const { img } = p.f, iw = img.naturalWidth, ih = img.naturalHeight, k = Math.min(p.W / iw, p.H / ih) * escala;
    ctx.save();
    ctx.translate(c.width / 2, c.height / 2);
    ctx.rotate(giro(p) * Math.PI / 180);
    ctx.drawImage(img, -iw * k / 2, -ih * k / 2, iw * k, ih * k);
    ctx.restore();
  }
  return true;
}

// Pocas a la vez: un PDF grande no bloquea la página.
let enMarcha = 0;
const cola = [];
function encolar(fn) {
  return new Promise(ok => { cola.push(async () => { await fn(); ok(); }); seguir(); });
}
function seguir() {
  while (enMarcha < 3 && cola.length) {
    const t = cola.shift();
    enMarcha++;
    t().finally(() => { enMarcha--; seguir(); });
  }
}

/* ───────── Organizar ───────── */
const rejilla = $('rejilla');
const cartas = new Map();
const vigiaMini = new IntersectionObserver(es => es.forEach(e => e.isIntersecting && pintarMini(e.target)), { root: rejilla, rootMargin: '300px' });
const anadirCarta = el('button', 'carta anadir-carta', [icono(I.mas)]);
anadirCarta.setAttribute('aria-label', 'Añadir archivos');
anadirCarta.onclick = () => $('archivo').click();

function carta(p) {
  let c = cartas.get(p.id);
  if (c) return c;
  const girar = el('button', '', [icono(I.girar)]), borrar = el('button', 'peligro', [icono(I.borrar)]);
  girar.setAttribute('aria-label', 'Girar');
  borrar.setAttribute('aria-label', 'Borrar');
  girar.onclick = e => { e.stopPropagation(); girarPaginas([porId(c.dataset.id)], 90); };
  borrar.onclick = e => { e.stopPropagation(); quitarPaginas([porId(c.dataset.id)]); };
  c = el('div', 'carta', [el('span', 'tilde', [icono(I.si)]), el('div', 'rapidas', [girar, borrar]), el('div', 'miniatura', [el('span', 'esqueleto')]), el('span', 'num', [el('i'), el('b')])]);
  c.dataset.id = p.id;
  c.style.animationDelay = Math.min(cartas.size, 24) * 25 + 'ms';
  cartas.set(p.id, c);
  vigiaMini.observe(c);
  return c;
}

async function pintarMini(c) {
  const p = porId(c.dataset.id);
  if (!p) return;
  const clave = `${giro(p)}`;
  if (c.dataset.pintada === clave) return;
  c.dataset.pintada = clave;
  const [w, h] = medidas(p);
  const k = Math.min(130 / w, 170 / h);
  await encolar(async () => {
    const lz = lienzo(1, 1);
    if (await dibujar(p, lz, k * dpr())) {
      lz.style.width = w * k + 'px';
      lz.style.height = h * k + 'px';
      c.querySelector('.miniatura').replaceChildren(lz);
    }
  });
}

function pintarRejilla() {
  const antes = posiciones();
  const vivas = new Set(paginas.map(p => p.id));
  for (const [id, c] of cartas) if (!vivas.has(id)) { vigiaMini.unobserve(c); c.remove(); cartas.delete(id); }
  for (const s of [...seleccion]) if (!vivas.has(s)) seleccion.delete(s);
  paginas.forEach((p, i) => {
    const c = carta(p);
    c.querySelector('.num b').textContent = i + 1;
    c.querySelector('.num i').style.background = p.f?.color || 'var(--borde)';
    c.classList.toggle('si', seleccion.has(p.id));
    if (rejilla.children[i] !== c) rejilla.insertBefore(c, rejilla.children[i] || null);
    if (c.dataset.pintada && c.dataset.pintada !== `${giro(p)}`) pintarMini(c);
  });
  rejilla.append(anadirCarta);
  animarDesde(antes);
  pintarSeleccion();
}

function posiciones() {
  return new Map([...cartas.values()].filter(c => c.isConnected).map(c => [c, c.getBoundingClientRect()]));
}
function animarDesde(antes) {
  for (const [c, r] of antes) {
    if (!c.isConnected || c.classList.contains('fantasma')) continue;
    const n = c.getBoundingClientRect(), dx = r.left - n.left, dy = r.top - n.top;
    if (dx || dy) c.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], { duration: 380, easing: 'cubic-bezier(.22,1,.36,1)' });
  }
}

function pintarSeleccion() {
  const n = seleccion.size;
  $('cuenta').textContent = n ? `${n} / ${paginas.length}` : paginas.length;
  document.querySelectorAll('[data-hacer]').forEach(b => { b.disabled = b.dataset.hacer === 'blanco' ? false : !n; });
  for (const [id, c] of cartas) c.classList.toggle('si', seleccion.has(id));
}

function elegidas() { return paginas.filter(p => seleccion.has(p.id)); }

function clicCarta(c, e) {
  const id = +c.dataset.id;
  if (e.shiftKey && ultimo != null) {
    const a = paginas.findIndex(p => p.id === ultimo), b = paginas.findIndex(p => p.id === id);
    paginas.slice(Math.min(a, b), Math.max(a, b) + 1).forEach(p => seleccion.add(p.id));
  } else if (seleccion.has(id)) seleccion.delete(id);
  else seleccion.add(id);
  ultimo = id;
  pintarSeleccion();
}

rejilla.addEventListener('dblclick', e => {
  const c = e.target.closest('.carta[data-id]');
  if (c) { ir('editar'); requestAnimationFrame(() => hojasEd.get(+c.dataset.id)?.scrollIntoView({ block: 'start' })); }
});

// Arrastrar para ordenar; si la carta está elegida, se lleva todas las elegidas.
rejilla.addEventListener('pointerdown', e => {
  const c = e.target.closest('.carta[data-id]');
  if (!c || e.button || e.target.closest('button')) return;
  const x0 = e.clientX, y0 = e.clientY;
  let a = null;
  const mover = ev => {
    if (!a) {
      if (Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
      a = empezarArrastre(c, ev);
    }
    moverArrastre(a, ev);
  };
  const soltar = ev => {
    removeEventListener('pointermove', mover);
    removeEventListener('pointerup', soltar);
    removeEventListener('pointercancel', soltar);
    if (a) acabarArrastre(a); else if (ev.type === 'pointerup') clicCarta(c, ev);
  };
  addEventListener('pointermove', mover);
  addEventListener('pointerup', soltar);
  addEventListener('pointercancel', soltar);
});

function empezarArrastre(c, ev) {
  const id = +c.dataset.id;
  const ids = seleccion.has(id) ? paginas.filter(p => seleccion.has(p.id)).map(p => p.id) : [id];
  const llevadas = ids.map(i => cartas.get(i));
  const r = c.getBoundingClientRect();
  const vuela = c.cloneNode(true);
  vuela.classList.add('volando');
  Object.assign(vuela.style, { left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
  const lz = c.querySelector('canvas'), lz2 = vuela.querySelector('canvas');
  if (lz && lz2) { lz2.width = lz.width; lz2.height = lz.height; lz2.getContext('2d').drawImage(lz, 0, 0); }
  if (ids.length > 1) vuela.querySelector('.num b').textContent = `${ids.length}`;
  document.body.append(vuela);
  llevadas.forEach(x => x.classList.add('fantasma'));
  return { vuela, llevadas, dx: ev.clientX - r.left, dy: ev.clientY - r.top, ref: undefined, y: ev.clientY };
}

function moverArrastre(a, ev) {
  a.vuela.style.left = ev.clientX - a.dx + 'px';
  a.vuela.style.top = ev.clientY - a.dy + 'px';
  const caja = rejilla.getBoundingClientRect();
  if (ev.clientY > caja.bottom - 50) rejilla.scrollBy(0, 14); else if (ev.clientY < caja.top + 50) rejilla.scrollBy(0, -14);
  let ref = anadirCarta;
  for (const c of rejilla.querySelectorAll('.carta[data-id]:not(.fantasma)')) {
    const r = c.getBoundingClientRect();
    if (ev.clientY < r.bottom && (ev.clientY < r.top || ev.clientX < r.left + r.width / 2)) { ref = c; break; }
  }
  if (a.ref === ref) return;
  a.ref = ref;
  const antes = posiciones();
  a.llevadas.forEach(c => rejilla.insertBefore(c, ref));
  animarDesde(antes);
}

function acabarArrastre(a) {
  const r = a.llevadas[0].getBoundingClientRect();
  a.vuela.animate([{}, { left: r.left + 'px', top: r.top + 'px', transform: 'none' }], { duration: 220, easing: 'ease-out' }).onfinish = () => a.vuela.remove();
  a.llevadas.forEach(c => c.classList.remove('fantasma'));
  const orden = [...rejilla.querySelectorAll('.carta[data-id]')].map(c => +c.dataset.id);
  if (orden.join() !== paginas.map(p => p.id).join()) {
    guardarHistorial();
    paginas = orden.map(porId);
    pintarRejilla();
  }
}

/* ───────── Acciones de página ───────── */
function girarPaginas(lista, d) {
  if (!lista.length) return;
  guardarHistorial();
  for (const p of lista) {
    const [w, h] = medidas(p);
    // Lo añadido sigue en su sitio de la hoja y derecho.
    for (const a of p.anots) {
      const cu = a.u + a.w / 2, cv = a.v + a.h / 2;
      const [nu, nv] = d > 0 ? [h - cv, cu] : [cv, w - cu];
      a.u = nu - a.w / 2;
      a.v = nv - a.h / 2;
    }
    p.rot = (p.rot + d + 360) % 360;
    const c = cartas.get(p.id)?.querySelector('canvas');
    c?.animate([{ transform: 'none' }, { transform: `rotate(${d}deg) scale(.85)` }], { duration: 300, easing: 'cubic-bezier(.34,1.56,.64,1)', fill: 'forwards' });
  }
  setTimeout(repintar, 260);
}

function quitarPaginas(lista) {
  if (!lista.length) return;
  guardarHistorial();
  const fuera = new Set(lista.map(p => p.id));
  lista.forEach(p => cartas.get(p.id)?.classList.add('sale'));
  setTimeout(() => {
    paginas = paginas.filter(p => !fuera.has(p.id));
    fuera.forEach(id => seleccion.delete(id));
    if (!paginas.length) { reiniciar(); return; }
    repintar();
  }, 280);
}

function duplicar(lista) {
  guardarHistorial();
  for (const p of [...lista].reverse()) paginas.splice(paginas.indexOf(p) + 1, 0, copiar(p));
  repintar();
}

function enBlanco() {
  guardarHistorial();
  const ref = elegidas().at(-1) || paginas.at(-1);
  const [w, h] = ref ? medidas(ref) : A4;
  const p = { id: nuevoId(), f: null, n: 0, base: 0, rot: 0, W: w, H: h, anots: [] };
  paginas.splice(ref ? paginas.indexOf(ref) + 1 : paginas.length, 0, p);
  repintar();
}

function reiniciar() {
  fuentes.forEach(f => f.doc?.loadingTask?.destroy());
  fuentes = []; paginas = []; seleccion.clear(); historial = [];
  for (const c of cartas.values()) c.remove();
  cartas.clear();
  hojasEd.clear();
  $('hojas').replaceChildren();
  $('nombre').textContent = 'PDF';
  ir('inicio');
}

document.querySelectorAll('[data-hacer]').forEach(b => b.onclick = () => {
  const l = elegidas();
  ({
    izq: () => girarPaginas(l, -90), der: () => girarPaginas(l, 90), duplicar: () => duplicar(l), blanco: enBlanco, borrar: () => quitarPaginas(l),
    extraer: () => trabajo('Extrayendo…', async () => { bajar(pdf(await construir(l)), nombreSalida('paginas', 'pdf')); }),
    imagenes: () => trabajo('Creando imágenes…', () => comoImagenes(l)),
  })[b.dataset.hacer]();
});
$('todas').onclick = () => { if (seleccion.size === paginas.length) seleccion.clear(); else paginas.forEach(p => seleccion.add(p.id)); pintarSeleccion(); };

/* ───────── Historial ───────── */
function guardarHistorial() {
  historial.push(paginas.map(p => ({ ...p, anots: p.anots.map(a => ({ ...a })) })));
  if (historial.length > 40) historial.shift();
  $('deshacer').disabled = false;
}
function deshacer() {
  const h = historial.pop();
  if (!h) return;
  paginas = h;
  editor.sel = null;
  $('deshacer').disabled = !historial.length;
  if (!paginas.length) { reiniciar(); return; }
  repintar();
}
$('deshacer').onclick = deshacer;

function repintar() {
  if (document.body.dataset.vista === 'organizar') pintarRejilla();
  if (document.body.dataset.vista === 'editar') pintarEdicion();
}

/* ───────── Vistas ───────── */
function ir(v) {
  if (v !== 'inicio' && !paginas.length) v = 'inicio';
  document.activeElement?.blur?.();
  document.body.dataset.vista = v;
  document.querySelectorAll('.vistas [data-ir]').forEach(b => b.setAttribute('aria-selected', b.dataset.ir === v));
  const b = document.querySelector(`.vistas [data-ir=${v}]`), pastilla = document.querySelector('.pastilla');
  if (b) { pastilla.style.width = b.offsetWidth + 'px'; pastilla.style.transform = `translateX(${b.offsetLeft - 3}px)`; }
  repintar();
}
document.querySelectorAll('[data-ir]').forEach(b => b.onclick = () => ir(b.dataset.ir));
addEventListener('resize', () => ir(document.body.dataset.vista));

/* ───────── Editar ───────── */
const hojas = $('hojas');
const hojasEd = new Map();
const vigiaHoja = new IntersectionObserver(es => es.forEach(e => e.isIntersecting && pintarHoja(e.target)), { root: hojas, rootMargin: '700px' });

function anchoHoja(p) {
  const [w, h] = medidas(p), max = Math.min(hojas.clientWidth - 40, 920);
  const alto = (hojas.clientHeight - 90) * 1.6;
  return Math.max(120, Math.min(max, alto * w / h));
}

function pintarEdicion() {
  const vivas = new Set(paginas.map(p => p.id));
  for (const [id, h] of hojasEd) if (!vivas.has(id)) { vigiaHoja.unobserve(h); h.remove(); hojasEd.delete(id); }
  paginas.forEach((p, i) => {
    let h = hojasEd.get(p.id);
    if (!h) {
      h = el('div', 'hoja-ed', [document.createElement('canvas'), el('div', 'capa'), el('span', 'pie-num')]);
      h.dataset.id = p.id;
      hojasEd.set(p.id, h);
      vigiaHoja.observe(h);
    }
    const [w, hh] = medidas(p), ancho = anchoHoja(p), k = ancho / w;
    Object.assign(h.style, { width: ancho + 'px', height: hh * k + 'px' });
    h.style.setProperty('--k', k);
    h.querySelector('.pie-num').textContent = i + 1;
    if (hojas.children[i] !== h) hojas.insertBefore(h, hojas.children[i] || null);
    if (h.dataset.pintada && h.dataset.pintada !== `${giro(p)}:${Math.round(ancho)}`) pintarHoja(h);
    pintarObjetos(p);
  });
  pintarPropiedades();
}

async function pintarHoja(h) {
  const p = porId(h.dataset.id);
  if (!p) return;
  const ancho = parseFloat(h.style.width), clave = `${giro(p)}:${Math.round(ancho)}`;
  if (h.dataset.pintada === clave) return;
  h.dataset.pintada = clave;
  const lz = lienzo(1, 1);
  await encolar(async () => {
    if (h.dataset.pintada === clave && await dibujar(p, lz, Math.min(ancho / medidas(p)[0] * dpr(), 4))) h.querySelector('canvas').replaceWith(lz);
  });
}

let tamTimer;
new ResizeObserver(() => { clearTimeout(tamTimer); tamTimer = setTimeout(() => document.body.dataset.vista === 'editar' && pintarEdicion(), 120); }).observe(hojas);

function escalaHoja(p) { return parseFloat(hojasEd.get(p.id)?.style.getPropertyValue('--k')) || 1; }

function pintarObjetos(p) {
  const h = hojasEd.get(p.id);
  if (!h) return;
  // Se reutiliza lo que ya está: así no se pierde el texto que se está escribiendo.
  const capa = h.querySelector('.capa'), viejos = new Map([...capa.querySelectorAll('.obj')].map(o => [o._a, o]));
  for (const [a, o] of viejos) if (!p.anots.includes(a)) o.remove();
  for (const a of p.anots) {
    const o = viejos.get(a);
    if (!o) { capa.append(objeto(p, a)); continue; }
    colocar(o, p, a);
    o.classList.toggle('si', editor.sel?.a === a);
    const t = o.querySelector('[contenteditable]');
    if (t) { t.style.color = a.color; if (document.activeElement !== t) t.textContent = a.texto; } else o.style.background = a.tipo === 'imagen' ? '' : a.color;
  }
}

function objeto(p, a) {
  const o = el('div', 'obj ' + a.tipo);
  o._a = a;
  o._p = p;
  colocar(o, p, a);
  if (a.tipo === 'texto') {
    const t = el('div');
    t.contentEditable = 'plaintext-only';
    t.spellcheck = false;
    t.textContent = a.texto;
    t.style.color = a.color;
    t.addEventListener('focus', () => guardarHistorial(), { once: true });
    t.oninput = () => { a.texto = t.innerText.replace(/\n$/, ''); a.h = o.offsetHeight / escalaHoja(p); };
    t.onblur = () => {
      if (!a.texto.trim() && p.anots.includes(a)) { p.anots.splice(p.anots.indexOf(a), 1); if (editor.sel?.a === a) editor.sel = null; pintarObjetos(p); pintarPropiedades(); }
    };
    o.append(t);
  } else if (a.tipo === 'imagen') {
    const i = el('img');
    i.src = a.src;
    i.draggable = false;
    o.append(i);
  } else o.style.background = a.color;
  if (a.tipo === 'marca') o.style.opacity = .45;
  o.append(el('i', 'asa'));
  o.classList.toggle('si', editor.sel?.a === a);
  return o;
}

function colocar(o, p, a) {
  const [w, h] = medidas(p);
  Object.assign(o.style, { left: a.u / w * 100 + '%', top: a.v / h * 100 + '%', width: a.w / w * 100 + '%' });
  if (a.tipo === 'texto') o.style.fontSize = `calc(var(--k) * ${a.tam}px)`;
  else o.style.height = a.h / h * 100 + '%';
}

function elegir(p, a) {
  editor.sel = a ? { p, a } : null;
  document.querySelectorAll('.obj.si').forEach(o => o.classList.toggle('si', o._a === a));
  if (a) hojasEd.get(p.id)?.querySelectorAll('.obj').forEach(o => o.classList.toggle('si', o._a === a));
  pintarPropiedades();
}

function pintarPropiedades() {
  const tipo = editor.sel?.a.tipo || editor.util;
  const caja = $('propiedades'), colores = COLORES[tipo];
  caja.classList.toggle('vacio', !editor.sel && !colores);
  $('quitar-objeto').hidden = !editor.sel;
  $('tam').hidden = tipo !== 'texto';
  $('tam-valor').textContent = editor.sel?.a.tam ?? editor.tam;
  const actual = editor.sel?.a.color ?? editor.color[tipo];
  $('colores').replaceChildren(...(colores || []).map(c => {
    const b = el('button', c === actual ? 'si' : '');
    b.style.setProperty('--c', c);
    b.setAttribute('aria-label', c);
    b.onclick = () => {
      if (COLORES[tipo]) editor.color[tipo] = c;
      if (editor.sel) { guardarHistorial(); editor.sel.a.color = c; pintarObjetos(editor.sel.p); }
      pintarPropiedades();
    };
    return b;
  }));
}

$('tam').onclick = e => {
  const b = e.target.closest('[data-t]');
  if (!b) return;
  const d = +b.dataset.t * (e.shiftKey ? 4 : 1), a = editor.sel?.a;
  if (a?.tipo === 'texto') { guardarHistorial(); a.tam = Math.max(6, Math.min(96, a.tam + d)); pintarObjetos(editor.sel.p); }
  else editor.tam = Math.max(6, Math.min(96, editor.tam + d));
  pintarPropiedades();
};
$('quitar-objeto').onclick = quitarObjeto;
function quitarObjeto() {
  const s = editor.sel;
  if (!s) return;
  guardarHistorial();
  s.p.anots.splice(s.p.anots.indexOf(s.a), 1);
  editor.sel = null;
  pintarObjetos(s.p);
  pintarPropiedades();
}

document.querySelectorAll('[data-util]').forEach(b => b.onclick = () => {
  const u = b.dataset.util;
  if (u === 'firma') { abrirFirma(); return; }
  if (u === 'imagen') { $('archivo-imagen').click(); return; }
  usar(u);
});
function usar(u) {
  soltarTexto();
  editor.util = u;
  document.body.dataset.util = u;
  document.querySelectorAll('[data-util]').forEach(b => b.classList.toggle('si', b.dataset.util === u));
  pintarPropiedades();
}

$('archivo-imagen').onchange = async e => {
  const f = e.target.files[0];
  e.target.value = '';
  if (!f) return;
  let url = await new Promise(ok => { const r = new FileReader(); r.onload = () => ok(r.result); r.readAsDataURL(f); });
  if (!/^data:image\/(png|jpe?g)/.test(url)) {
    const i = await imagen(url), c = lienzo(i.naturalWidth, i.naturalHeight);
    c.getContext('2d').drawImage(i, 0, 0);
    url = c.toDataURL('image/png');
  }
  ponerImagen(url);
};

function hojaVisible() {
  const caja = hojas.getBoundingClientRect();
  let mejor = null, max = -1;
  for (const [id, h] of hojasEd) {
    const r = h.getBoundingClientRect(), v = Math.min(r.bottom, caja.bottom) - Math.max(r.top, caja.top);
    if (v > max) { max = v; mejor = porId(id); }
  }
  return mejor || paginas[0];
}

async function ponerImagen(src) {
  const i = await imagen(src), p = hojaVisible();
  if (!p) return;
  guardarHistorial();
  const [w, h] = medidas(p), ancho = Math.min(190, w * .4), alto = ancho * i.naturalHeight / i.naturalWidth;
  const caja = hojas.getBoundingClientRect(), r = hojasEd.get(p.id).getBoundingClientRect(), k = escalaHoja(p);
  const centro = Math.max(alto / 2, Math.min(h - alto / 2, ((caja.top + caja.bottom) / 2 - r.top) / k));
  const a = { tipo: 'imagen', src, u: (w - ancho) / 2, v: centro - alto / 2, w: ancho, h: alto };
  p.anots.push(a);
  usar('mover');
  pintarObjetos(p);
  elegir(p, a);
}

const soltarTexto = () => document.activeElement?.isContentEditable && document.activeElement.blur();

hojas.addEventListener('pointerdown', e => {
  const h = e.target.closest('.hoja-ed');
  if (!h || e.button) return;
  if (!e.target.closest('[contenteditable]')) soltarTexto();
  const p = porId(h.dataset.id), k = escalaHoja(p), r = h.getBoundingClientRect();
  const pt = ev => [(ev.clientX - r.left) / k, (ev.clientY - r.top) / k];
  const o = e.target.closest('.obj');
  const [x0, y0] = pt(e);
  if (o) {
    const a = o._a;
    if (a.tipo === 'texto' && editor.sel?.a === a && e.target.closest('[contenteditable]')) return;
    e.preventDefault();
    elegir(p, a);
    const asa = !!e.target.closest('.asa'), ini = { ...a };
    let movido = false;
    const mover = ev => {
      const [x, y] = pt(ev), dx = x - x0, dy = y - y0;
      if (!movido && Math.hypot(dx, dy) * k < 3) return;
      if (!movido) { movido = true; guardarHistorial(); }
      const [w, hh] = medidas(p);
      if (asa) {
        a.w = Math.max(10, ini.w + dx);
        if (a.tipo === 'imagen') a.h = a.w * ini.h / ini.w;
        else if (a.tipo !== 'texto') a.h = Math.max(4, ini.h + dy);
      } else {
        a.u = Math.max(-a.w / 2, Math.min(w - a.w / 2, ini.u + dx));
        a.v = Math.max(-a.h / 2, Math.min(hh - a.h / 2, ini.v + dy));
      }
      colocar(o, p, a);
    };
    const soltar = () => {
      removeEventListener('pointermove', mover);
      removeEventListener('pointerup', soltar);
      if (a.tipo === 'texto') { a.h = o.offsetHeight / k; if (!movido) o.querySelector('[contenteditable]').focus(); }
    };
    addEventListener('pointermove', mover);
    addEventListener('pointerup', soltar);
    return;
  }
  if (editor.util === 'texto') {
    e.preventDefault();
    const tam = editor.tam, a = { tipo: 'texto', u: x0, v: y0 - tam * .65, w: Math.min(220, medidas(p)[0] - x0 - 8), h: tam * 1.25, texto: '', tam, color: editor.color.texto };
    a.w = Math.max(60, a.w);
    p.anots.push(a);
    pintarObjetos(p);
    elegir(p, a);
    const t = [...h.querySelectorAll('.obj')].find(x => x._a === a)?.querySelector('[contenteditable]');
    requestAnimationFrame(() => t?.focus());
    return;
  }
  if (editor.util === 'caja' || editor.util === 'marca') {
    e.preventDefault();
    const marco = el('div', 'dibujando');
    h.querySelector('.capa').append(marco);
    let caja = null;
    const mover = ev => {
      const [x, y] = pt(ev);
      caja = { u: Math.min(x, x0), v: Math.min(y, y0), w: Math.abs(x - x0), h: Math.abs(y - y0) };
      Object.assign(marco.style, { left: caja.u * k + 'px', top: caja.v * k + 'px', width: caja.w * k + 'px', height: caja.h * k + 'px' });
    };
    const soltar = () => {
      removeEventListener('pointermove', mover);
      removeEventListener('pointerup', soltar);
      marco.remove();
      if (!caja || caja.w * k < 6 || caja.h * k < 4) return;
      guardarHistorial();
      const a = { tipo: editor.util, ...caja, color: editor.color[editor.util] };
      p.anots.push(a);
      pintarObjetos(p);
      elegir(p, a);
    };
    addEventListener('pointermove', mover);
    addEventListener('pointerup', soltar);
    return;
  }
  elegir(p, null);
});

/* ───────── Firma ───────── */
const pad = $('pad'), pctx = pad.getContext('2d');
let trazos = [], tinta = TINTAS[0], fondoFirma = null, modoFirma = 'dibujar', letra = 0;

function abrirFirma() {
  soltarTexto();
  pintarTintas();
  pintarGuardadas();
  pintarLetras();
  $('firmar').showModal();
  pintarPad();
}
$('firma-cerrar').onclick = () => $('firmar').close();
$('firma-limpiar').onclick = () => { trazos = []; fondoFirma = null; $('firma-texto').value = ''; document.querySelector('.lienzo').classList.remove('cargada'); pintarLetras(); pintarPad(); };
$('modo-firma').onclick = e => {
  const b = e.target.closest('[data-v]');
  if (!b) return;
  modoFirma = b.dataset.v;
  $('modo-firma').querySelectorAll('button').forEach(x => x.classList.toggle('si', x === b));
  document.querySelector('.lienzo').dataset.modo = modoFirma;
  if (modoFirma === 'escribir') $('firma-texto').focus();
};
$('firma-subir').onclick = () => {
  const i = Object.assign(document.createElement('input'), { type: 'file', accept: 'image/*' });
  i.onchange = async () => {
    const f = i.files[0];
    if (!f) return;
    const img = await imagen(URL.createObjectURL(f));
    fondoFirma = sinFondo(img);
    document.querySelector('.lienzo').classList.add('cargada');
    pintarPad();
  };
  i.click();
};

// Lo casi blanco de una foto de firma se vuelve transparente.
function sinFondo(img) {
  const k = Math.min(1, 1600 / img.naturalWidth), c = lienzo(img.naturalWidth * k, img.naturalHeight * k), ctx = c.getContext('2d');
  ctx.drawImage(img, 0, 0, c.width, c.height);
  const d = ctx.getImageData(0, 0, c.width, c.height), x = d.data;
  for (let i = 0; i < x.length; i += 4) {
    const l = (x[i] + x[i + 1] + x[i + 2]) / 3;
    x[i + 3] = Math.round(x[i + 3] * Math.max(0, Math.min(1, (235 - l) / 60)));
  }
  ctx.putImageData(d, 0, 0);
  return c;
}

function pintarTintas() {
  $('tinta').replaceChildren(...TINTAS.map(c => {
    const b = el('button', c === tinta ? 'si' : '');
    b.style.setProperty('--c', c);
    b.setAttribute('aria-label', c);
    b.onclick = () => { tinta = c; pintarTintas(); pintarPad(); pintarLetras(); };
    return b;
  }));
}

function pintarLetras() {
  const nombre = $('firma-texto').value || 'Firma';
  $('estilos').replaceChildren(...LETRAS.map((f, i) => {
    const b = el('button', i === letra ? 'si' : '');
    b.style.fontFamily = f;
    b.style.color = tinta;
    b.textContent = nombre;
    b.onclick = () => { letra = i; pintarLetras(); };
    return b;
  }));
}
$('firma-texto').oninput = pintarLetras;

function puntoPad(e) {
  const r = pad.getBoundingClientRect();
  return { x: (e.clientX - r.left) * pad.width / r.width, y: (e.clientY - r.top) * pad.height / r.height, t: e.timeStamp };
}
pad.onpointerdown = e => {
  if (e.button) return;
  pad.setPointerCapture(e.pointerId);
  trazos.push([puntoPad(e)]);
  pintarPad();
};
pad.onpointermove = e => {
  if (!(e.buttons & 1) || !trazos.length) return;
  const t = trazos.at(-1);
  for (const ev of e.getCoalescedEvents?.() || [e]) t.push(puntoPad(ev));
  pintarPad();
};

function pintarPad() {
  pctx.clearRect(0, 0, pad.width, pad.height);
  if (fondoFirma) {
    const k = Math.min(pad.width * .9 / fondoFirma.width, pad.height * .85 / fondoFirma.height);
    pctx.drawImage(fondoFirma, (pad.width - fondoFirma.width * k) / 2, (pad.height - fondoFirma.height * k) / 2, fondoFirma.width * k, fondoFirma.height * k);
  }
  pctx.fillStyle = pctx.strokeStyle = tinta;
  pctx.lineCap = pctx.lineJoin = 'round';
  for (const t of trazos) {
    if (t.length < 3) { pctx.beginPath(); pctx.arc(t[0].x, t[0].y, 4, 0, 7); pctx.fill(); continue; }
    // El grosor sigue a la velocidad, como una pluma.
    let ancho = 7;
    for (let i = 1; i < t.length - 1; i++) {
      const a = t[i - 1], b = t[i], c = t[i + 1];
      const v = Math.hypot(b.x - a.x, b.y - a.y) / Math.max(1, b.t - a.t);
      ancho = ancho * .7 + Math.max(2.5, Math.min(9, 9 - v * 1.6)) * .3;
      pctx.lineWidth = ancho;
      pctx.beginPath();
      pctx.moveTo((a.x + b.x) / 2, (a.y + b.y) / 2);
      pctx.quadraticCurveTo(b.x, b.y, (b.x + c.x) / 2, (b.y + c.y) / 2);
      pctx.stroke();
    }
  }
}

function recortar(c) {
  const { width: w, height: h } = c, d = c.getContext('2d').getImageData(0, 0, w, h).data;
  let x0 = w, y0 = h, x1 = -1, y1 = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > 10) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
  if (x1 < 0) return null;
  const m = 8, r = lienzo(x1 - x0 + 1 + m * 2, y1 - y0 + 1 + m * 2);
  r.getContext('2d').drawImage(c, x0 - m, y0 - m, r.width, r.height, 0, 0, r.width, r.height);
  return r;
}

$('firma-usar').onclick = () => {
  let fuente = pad;
  if (modoFirma === 'escribir') {
    const t = $('firma-texto').value.trim();
    if (!t) { $('firma-texto').focus(); return; }
    fuente = lienzo(1600, 440);
    const ctx = fuente.getContext('2d');
    ctx.font = `130px ${LETRAS[letra]}`;
    ctx.fillStyle = tinta;
    ctx.textBaseline = 'middle';
    ctx.fillText(t, 40, 220, 1520);
  }
  const r = recortar(fuente);
  if (!r) { document.querySelector('#firmar .dialogo').animate([{ transform: 'translateX(-8px)' }, { transform: 'translateX(8px)' }, { transform: 'none' }], { duration: 260 }); return; }
  const url = r.toDataURL('image/png');
  recordarFirma(url);
  $('firmar').close();
  ponerImagen(url);
};

function firmasGuardadas() {
  try { return JSON.parse(localStorage.getItem('firmas') || '[]'); } catch { return []; }
}
function recordarFirma(url) {
  try { localStorage.setItem('firmas', JSON.stringify([url, ...firmasGuardadas().filter(x => x !== url)].slice(0, 6))); } catch {}
}
function pintarGuardadas() {
  $('guardadas').replaceChildren(...firmasGuardadas().map((url, i) => {
    const b = el('button', '', [Object.assign(el('img'), { src: url })]);
    b.setAttribute('aria-label', 'Firma ' + (i + 1));
    b.style.animationDelay = i * 40 + 'ms';
    b.onclick = () => { $('firmar').close(); ponerImagen(url); };
    return b;
  }));
}

/* ───────── Formulario ───────── */
$('grupo-formulario').addEventListener('toggle', async e => {
  if (!e.target.open || $('campos').childElementCount) return;
  const partes = [];
  for (const f of fuentes.filter(f => f.campos)) {
    let form;
    try { form = (await PDFDocument.load(f.bytes, { ignoreEncryption: true })).getForm(); } catch { continue; }
    if (fuentes.filter(x => x.campos).length > 1) partes.push(el('b', '', [f.nombre]));
    for (const c of form.getFields()) {
      const nombre = c.getName(), tipo = c.constructor.name;
      let entrada;
      if (c instanceof window.PDFLib.PDFTextField) {
        entrada = el('input');
        entrada.value = c.getText() || '';
        entrada.oninput = () => { f.campos[nombre] = entrada.value; };
        partes.push(el('label', 'campo', [nombre, entrada]));
      } else if (c instanceof window.PDFLib.PDFCheckBox) {
        entrada = Object.assign(el('input'), { type: 'checkbox', checked: c.isChecked() });
        entrada.onchange = () => { f.campos[nombre] = entrada.checked; };
        partes.push(el('label', 'campo casilla', [entrada, nombre]));
      } else if (c instanceof window.PDFLib.PDFDropdown || c instanceof window.PDFLib.PDFRadioGroup) {
        entrada = el('select', '', ['', ...c.getOptions()].map(o => Object.assign(el('option'), { value: o, textContent: o })));
        entrada.value = (c.getSelected?.() || [])[0] ?? c.getSelected?.() ?? '';
        entrada.onchange = () => { f.campos[nombre] = entrada.value; };
        partes.push(el('label', 'campo', [nombre, entrada]));
      } else void tipo;
    }
  }
  $('campos').replaceChildren(...partes);
});

function rellenar(lib, campos) {
  const L = window.PDFLib, form = lib.getForm();
  for (const [nombre, v] of Object.entries(campos)) {
    try {
      const c = form.getField(nombre);
      if (c instanceof L.PDFTextField) c.setText(v);
      else if (c instanceof L.PDFCheckBox) v ? c.check() : c.uncheck();
      else if ((c instanceof L.PDFDropdown || c instanceof L.PDFRadioGroup) && v) c.select(v);
    } catch {}
  }
  try { form.flatten(); } catch {}
}

/* ───────── Opciones ───────── */
function grupoElegir(id, clave, luz) {
  $(id).onclick = e => {
    const b = e.target.closest('[data-v]');
    if (!b) return;
    opciones[clave] = b.dataset.v;
    $(id).querySelectorAll('button').forEach(x => x.classList.toggle('si', x === b));
    if (luz) $(luz).classList.toggle('on', !!b.dataset.v);
    if (clave === 'separar') $('rangos').hidden = b.dataset.v !== 'rangos';
  };
}
grupoElegir('numeros', 'numeros', 'luz-numeros');
grupoElegir('comprimir', 'comprimir', 'luz-comprimir');
grupoElegir('modo-separar', 'separar');
$('marca-texto').oninput = e => { opciones.marca = e.target.value.trim(); $('luz-marca').classList.toggle('on', !!opciones.marca); };
$('marca-opacidad').oninput = e => { opciones.opacidad = +e.target.value; };

/* ───────── Construir el PDF ───────── */
const hex = c => rgb(parseInt(c.slice(1, 3), 16) / 255, parseInt(c.slice(3, 5), 16) / 255, parseInt(c.slice(5, 7), 16) / 255);

function transformador(R, cb) {
  const { x: x0, y: y0, width: W, height: H } = cb;
  // De la hoja tal como se ve (u a la derecha, v hacia abajo) a la del PDF.
  const punto = (u, v) => (R === 0 ? [x0 + u, y0 + H - v] : R === 90 ? [x0 + v, y0 + u] : R === 180 ? [x0 + W - u, y0 + v] : [x0 + W - v, y0 + H - u]);
  return { R, punto, w: R % 180 ? H : W, h: R % 180 ? W : H };
}

function partir(texto, medir, ancho) {
  const lineas = [];
  for (const parrafo of texto.split('\n')) {
    let linea = '';
    for (const palabra of parrafo.split(/(\s+)/)) {
      const prueba = linea + palabra;
      if (!linea || medir(prueba.trimEnd()) <= ancho) { linea = prueba; continue; }
      lineas.push(linea.trimEnd());
      linea = palabra.trimStart();
      while (linea && medir(linea) > ancho) {
        let i = linea.length;
        while (i > 1 && medir(linea.slice(0, i)) > ancho) i--;
        lineas.push(linea.slice(0, i));
        linea = linea.slice(i);
      }
    }
    lineas.push(linea.trimEnd());
  }
  return lineas;
}

// Texto que la letra estándar del PDF no sabe escribir: va como imagen.
function textoComoImagen(a) {
  const k = 4, c = lienzo(a.w * k, a.h * k + 4), ctx = c.getContext('2d');
  ctx.font = `${a.tam * k}px Arial, Helvetica, sans-serif`;
  ctx.fillStyle = a.color;
  ctx.textBaseline = 'alphabetic';
  partir(a.texto, t => ctx.measureText(t).width / k, a.w).forEach((l, i) => ctx.fillText(l, 0, (i * 1.25 + .97) * a.tam * k));
  return c.toDataURL('image/png');
}

async function construir(lista) {
  const out = await PDFDocument.create();
  const letra = await out.embedFont(StandardFonts.Helvetica), negrita = await out.embedFont(StandardFonts.HelveticaBold);
  const incrustadas = new Map();
  const incrustar = async src => {
    if (!incrustadas.has(src)) incrustadas.set(src, typeof src === 'string' ? (/^data:image\/jpe?g/.test(src) ? out.embedJpg(src) : out.embedPng(src)) : src.mime === 'image/png' ? out.embedPng(src.bytes) : out.embedJpg(src.bytes));
    return incrustadas.get(src);
  };
  // Cada PDF de origen se lee una vez y se copian de golpe sus páginas.
  const copiadas = new Map(), porFuente = new Map();
  for (const p of lista) if (p.f?.tipo === 'pdf') (porFuente.get(p.f) || porFuente.set(p.f, []).get(p.f)).push(p);
  for (const [f, ps] of porFuente) {
    let lib = null;
    try { lib = await PDFDocument.load(f.bytes, { ignoreEncryption: true, updateMetadata: false }); } catch {}
    if (!lib || lib.isEncrypted) continue;
    if (f.campos && Object.keys(f.campos).length) rellenar(lib, f.campos);
    const copias = await out.copyPages(lib, ps.map(p => p.n));
    ps.forEach((p, i) => copiadas.set(p, copias[i]));
  }
  for (const [i, p] of lista.entries()) {
    progreso(i / lista.length);
    let pag = copiadas.get(p), base = p.base;
    if (pag) out.addPage(pag);
    else if (p.f?.tipo === 'pdf') {
      // Protegido: se guarda como imagen de la página.
      const plano = { ...p, rot: 0 }, c = lienzo(1, 1);
      await dibujar(plano, c, 2.2);
      const [w, h] = medidas(plano);
      pag = out.addPage([w, h]);
      pag.drawImage(await out.embedJpg(await bytesDe(c, 'image/jpeg', .9)), { x: 0, y: 0, width: w, height: h });
      base = 0;
    } else {
      pag = out.addPage([p.W, p.H]);
      base = 0;
      if (p.f?.tipo === 'img') {
        const im = await incrustar(p.f), k = Math.min(p.W / im.width, p.H / im.height);
        pag.drawImage(im, { x: (p.W - im.width * k) / 2, y: (p.H - im.height * k) / 2, width: im.width * k, height: im.height * k });
      }
    }
    const R = (base + p.rot) % 360;
    pag.setRotation(degrees(R));
    const T = transformador(R, pag.getCropBox()), giroD = degrees(R);
    for (const a of p.anots) {
      const [x, y] = T.punto(a.u, a.v + a.h);
      if (a.tipo === 'imagen') pag.drawImage(await incrustar(a.src), { x, y, width: a.w, height: a.h, rotate: giroD });
      else if (a.tipo === 'caja' || a.tipo === 'marca') pag.drawRectangle({ x, y, width: a.w, height: a.h, color: hex(a.color), rotate: giroD, ...(a.tipo === 'marca' ? { opacity: .45, blendMode: BlendMode.Multiply } : {}) });
      else if (a.tipo === 'texto' && a.texto.trim()) {
        let sabe = true;
        try { letra.encodeText(a.texto.replace(/\n/g, '')); } catch { sabe = false; }
        if (sabe) partir(a.texto, t => letra.widthOfTextAtSize(t, a.tam), a.w).forEach((l, n) => {
          const [lx, ly] = T.punto(a.u, a.v + (n * 1.25 + .97) * a.tam);
          if (l) pag.drawText(l, { x: lx, y: ly, size: a.tam, font: letra, color: hex(a.color), rotate: giroD });
        });
        else {
          const im = await incrustar(textoComoImagen(a));
          const alto = im.height / 4, [ix, iy] = T.punto(a.u, a.v + alto);
          pag.drawImage(im, { x: ix, y: iy, width: a.w, height: alto, rotate: giroD });
        }
      }
    }
    if (opciones.marca) marcaDeAgua(pag, T, negrita);
    if (opciones.numeros) numerar(pag, T, letra, i + 1);
  }
  progreso(1);
  return out.save();
}

function marcaDeAgua(pag, T, letra) {
  const t = opciones.marca;
  try { letra.encodeText(t); } catch { return; }
  const ang = Math.atan2(T.h, T.w), uno = letra.widthOfTextAtSize(t, 1);
  const tam = Math.min(Math.hypot(T.w, T.h) * .75 / uno, Math.min(T.w, T.h) / 3.2), ancho = uno * tam, alto = tam * .7;
  const d = [Math.cos(ang), -Math.sin(ang)], n = [-Math.sin(ang), -Math.cos(ang)];
  const u = T.w / 2 - d[0] * ancho / 2 - n[0] * alto / 2, v = T.h / 2 - d[1] * ancho / 2 - n[1] * alto / 2;
  const [x, y] = T.punto(u, v);
  pag.drawText(t, { x, y, size: tam, font: letra, color: rgb(.45, .45, .5), opacity: opciones.opacidad / 100, rotate: degrees(T.R + ang * 180 / Math.PI) });
}

function numerar(pag, T, letra, n) {
  const t = String(n), tam = 10, ancho = letra.widthOfTextAtSize(t, tam);
  const u = opciones.numeros === 'izq' ? 36 : opciones.numeros === 'der' ? T.w - 36 - ancho : (T.w - ancho) / 2;
  const [x, y] = T.punto(u, T.h - 22);
  pag.drawText(t, { x, y, size: tam, font: letra, color: rgb(.3, .3, .35), rotate: degrees(T.R) });
}

// Comprime pasando cada página a imagen; si no gana espacio, se queda el original.
async function comprimir(bytes, nivel) {
  const [esc, q] = nivel === 'alta' ? [1.15, .5] : [1.7, .72];
  const doc = await pdfjs.getDocument({ data: bytes.slice(), useSystemFonts: true }).promise;
  const out = await PDFDocument.create();
  for (let i = 1; i <= doc.numPages; i++) {
    progreso(i / doc.numPages);
    const p = await doc.getPage(i), vp = p.getViewport({ scale: esc }), uno = p.getViewport({ scale: 1 });
    const c = lienzo(vp.width, vp.height), ctx = c.getContext('2d');
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, c.width, c.height);
    await p.render({ canvasContext: ctx, canvas: c, viewport: vp }).promise;
    const pag = out.addPage([uno.width, uno.height]);
    pag.drawImage(await out.embedJpg(await bytesDe(c, 'image/jpeg', q)), { x: 0, y: 0, width: uno.width, height: uno.height });
  }
  doc.loadingTask.destroy();
  const r = await out.save();
  return r.length < bytes.length ? r : bytes;
}

async function comoImagenes(lista) {
  const archivos = [];
  for (const [i, p] of lista.entries()) {
    progreso(i / lista.length);
    const c = lienzo(1, 1);
    await dibujar({ ...p, anots: [] }, c, 2);
    await ponerEncima(c, p, 2);
    archivos.push({ nombre: `${nombreBase()}-${paginas.indexOf(p) + 1}.png`, datos: await bytesDe(c, 'image/png') });
  }
  if (archivos.length === 1) bajar(new Blob([archivos[0].datos], { type: 'image/png' }), archivos[0].nombre);
  else bajar(zip(archivos), nombreSalida('imagenes', 'zip'));
}

// Lo añadido encima de una página ya pintada (para las imágenes).
async function ponerEncima(c, p, k) {
  const ctx = c.getContext('2d');
  for (const a of p.anots) {
    if (a.tipo === 'imagen' || a.tipo === 'texto') {
      const i = await imagen(a.tipo === 'imagen' ? a.src : textoComoImagen(a));
      ctx.drawImage(i, a.u * k, a.v * k, a.w * k, a.tipo === 'imagen' ? a.h * k : i.height / 4 * k);
    } else {
      ctx.save();
      ctx.globalAlpha = a.tipo === 'marca' ? .45 : 1;
      if (a.tipo === 'marca') ctx.globalCompositeOperation = 'multiply';
      ctx.fillStyle = a.color;
      ctx.fillRect(a.u * k, a.v * k, a.w * k, a.h * k);
      ctx.restore();
    }
  }
}

/* ───────── Separar ───────── */
function rangos(texto, total) {
  const grupos = [];
  for (const parte of texto.split(/[,;]+/)) {
    const m = parte.trim().match(/^(\d+)\s*(?:-\s*(\d+))?$/);
    if (!m) continue;
    const a = Math.max(1, Math.min(total, +m[1])), b = Math.max(1, Math.min(total, +(m[2] || m[1])));
    const g = [];
    for (let i = Math.min(a, b); i <= Math.max(a, b); i++) g.push(i - 1);
    grupos.push(g);
  }
  return grupos;
}

$('separar').onclick = () => {
  const grupos = opciones.separar === 'rangos' ? rangos($('rangos').value, paginas.length) : paginas.map((_, i) => [i]);
  if (!grupos.length) { $('rangos').focus(); $('rangos').animate([{ transform: 'translateX(-6px)' }, { transform: 'translateX(6px)' }, { transform: 'none' }], { duration: 240 }); return; }
  trabajo('Separando…', async () => {
    const archivos = [];
    for (const g of grupos) {
      const nombre = g.length === 1 ? `${g[0] + 1}` : `${g[0] + 1}-${g.at(-1) + 1}`;
      archivos.push({ nombre: `${nombreBase()}-${nombre}.pdf`, datos: await construir(g.map(i => paginas[i])) });
    }
    if (archivos.length === 1) bajar(pdf(archivos[0].datos), archivos[0].nombre);
    else bajar(zip(archivos), nombreSalida('separado', 'zip'));
    return `${archivos.length} archivos`;
  });
};

/* ───────── Zip sin comprimir (los PDF ya van comprimidos) ───────── */
const TABLA = new Uint32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
const crc32 = d => { let c = ~0; for (let i = 0; i < d.length; i++) c = TABLA[(c ^ d[i]) & 255] ^ (c >>> 8); return ~c >>> 0; };
function zip(lista) {
  const cod = new TextEncoder(), partes = [], central = [];
  let pos = 0;
  for (const { nombre, datos } of lista) {
    const n = cod.encode(nombre), crc = crc32(datos), h = new DataView(new ArrayBuffer(30)), c = new DataView(new ArrayBuffer(46));
    h.setUint32(0, 0x04034b50, true); h.setUint16(4, 20, true); h.setUint16(6, 0x0800, true); h.setUint16(12, 0x21, true);
    h.setUint32(14, crc, true); h.setUint32(18, datos.length, true); h.setUint32(22, datos.length, true); h.setUint16(26, n.length, true);
    c.setUint32(0, 0x02014b50, true); c.setUint16(4, 20, true); c.setUint16(6, 20, true); c.setUint16(8, 0x0800, true); c.setUint16(14, 0x21, true);
    c.setUint32(16, crc, true); c.setUint32(20, datos.length, true); c.setUint32(24, datos.length, true); c.setUint16(28, n.length, true); c.setUint32(42, pos, true);
    partes.push(h, n, datos);
    central.push(c, n);
    pos += 30 + n.length + datos.length;
  }
  const tam = central.reduce((s, x) => s + x.byteLength, 0), fin = new DataView(new ArrayBuffer(22));
  fin.setUint32(0, 0x06054b50, true); fin.setUint16(8, lista.length, true); fin.setUint16(10, lista.length, true); fin.setUint32(12, tam, true); fin.setUint32(16, pos, true);
  return new Blob([...partes, ...central, fin], { type: 'application/zip' });
}

/* ───────── Guardar ───────── */
const pdf = b => new Blob([b], { type: 'application/pdf' });
function nombreBase() {
  const pdfs = fuentes.filter(f => f.tipo === 'pdf');
  return pdfs.length === 1 && fuentes.length === 1 ? pdfs[0].nombre.replace(/\.pdf$/i, '') : fuentes.length === 1 ? fuentes[0].nombre.replace(/\.[^.]+$/, '') : 'documento';
}
const nombreSalida = (que, ext) => `${nombreBase()}-${que}.${ext}`;
function bajar(blob, nombre) {
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: nombre });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
const tamano = n => (n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);

$('guardar').onclick = guardar;
function guardar() {
  if (!paginas.length) return;
  document.activeElement?.blur?.();
  trabajo('Guardando…', async () => {
    let b = await construir(paginas);
    const antes = b.length;
    if (opciones.comprimir) { aviso('Comprimiendo…'); b = await comprimir(b, opciones.comprimir); }
    bajar(pdf(b), fuentes.length === 1 && fuentes[0].tipo === 'pdf' ? `${nombreBase()}-majin.pdf` : nombreSalida('unido', 'pdf'));
    return opciones.comprimir && b.length < antes ? `${tamano(b.length)} · −${Math.round((1 - b.length / antes) * 100)} %` : tamano(b.length);
  });
}

/* ───────── Avisos ───────── */
let avisoT;
function aviso(t) {
  const a = $('aviso');
  clearTimeout(avisoT);
  a.className = 'ver';
  a.style.setProperty('--p', 0);
  $('aviso-texto').textContent = t;
}
const progreso = p => $('aviso').style.setProperty('--p', p);
function avisoFin(t, mal) {
  const a = $('aviso');
  a.className = 'ver ' + (mal ? 'mal' : 'hecho');
  $('aviso-texto').textContent = t;
  progreso(1);
  avisoT = setTimeout(() => { a.className = ''; }, 2400);
}
async function trabajo(t, fn) {
  if (ocupado) return;
  ocupado = true;
  aviso(t);
  try { avisoFin((await fn()) || 'Listo'); } catch { avisoFin('No se pudo completar', true); } finally { ocupado = false; }
}

/* ───────── Entrada de archivos y teclado ───────── */
$('abrir').onclick = $('anadir').onclick = () => $('archivo').click();
$('archivo').onchange = e => { cargar(e.target.files); e.target.value = ''; };
let entradas = 0;
const conArchivos = e => [...(e.dataTransfer?.types || [])].includes('Files');
addEventListener('dragenter', e => { if (conArchivos(e)) { entradas++; document.body.classList.add('soltando'); } });
addEventListener('dragleave', e => { if (conArchivos(e) && --entradas <= 0) { entradas = 0; document.body.classList.remove('soltando'); } });
addEventListener('dragover', e => { if (conArchivos(e)) e.preventDefault(); });
addEventListener('drop', e => {
  if (!conArchivos(e)) return;
  e.preventDefault();
  entradas = 0;
  document.body.classList.remove('soltando');
  cargar(e.dataTransfer.files);
});

addEventListener('keydown', e => {
  const escribiendo = e.target.closest?.('input, [contenteditable], select, textarea');
  const ctrl = e.ctrlKey || e.metaKey, vista = document.body.dataset.vista;
  if (ctrl && e.key.toLowerCase() === 's') { e.preventDefault(); guardar(); return; }
  if (ctrl && e.key.toLowerCase() === 'o') { e.preventDefault(); $('archivo').click(); return; }
  if (ctrl && e.key.toLowerCase() === 'p') { e.preventDefault(); $('imprimir').click(); return; }
  if (escribiendo) { if (e.key === 'Escape') e.target.blur(); return; }
  if (ctrl && e.key.toLowerCase() === 'z') { e.preventDefault(); deshacer(); return; }
  if (vista === 'organizar') {
    if (ctrl && e.key.toLowerCase() === 'a') { e.preventDefault(); paginas.forEach(p => seleccion.add(p.id)); pintarSeleccion(); }
    else if (e.key === 'Delete' || e.key === 'Backspace') quitarPaginas(elegidas());
    else if (e.key === 'Escape') { seleccion.clear(); pintarSeleccion(); }
  } else if (vista === 'editar') {
    if ((e.key === 'Delete' || e.key === 'Backspace') && editor.sel) quitarObjeto();
    else if (e.key === 'Escape') { elegir(null, null); usar('mover'); }
  }
});

pintarPropiedades();
ir('inicio');

// Un PDF que Majin trae de una pestaña: se recoge una vez y la dirección se queda limpia.
const traido = new URLSearchParams(location.search).get('abrir');
if (traido) {
  history.replaceState(null, '', location.pathname);
  fetch('traido/' + encodeURIComponent(traido)).then(async r => {
    if (!r.ok) throw r.status;
    const nombre = decodeURIComponent(r.headers.get('X-Nombre') || '') || 'documento.pdf';
    await cargar([new File([await r.arrayBuffer()], nombre, { type: 'application/pdf' })]);
    if (paginas.length) ir('editar');
  }).catch(() => avisoFin('No se pudo abrir', true));
}

// Los colores del tema de Majin, que llegan al cargar y cada vez que cambian.
window.temaMajin = ({ claro, acento, tonos = [], vivos = [] }) => {
  const s = document.documentElement.style, base = tonos[0], mezcla = (c, p, otro) => `color-mix(in oklab, ${c} ${p}%, ${otro})`;
  const fondo = claro ? '#f5f6fa' : '#0b0c11', capa = claro ? '#ffffff' : '#17181e';
  const v = {
    '--fondo': base ? mezcla(base, claro ? 45 : 40, fondo) : fondo,
    '--capa': mezcla(base ? mezcla(base, claro ? 22 : 45, capa) : capa, 86, 'transparent'),
    '--capa2': base ? mezcla(base, claro ? 12 : 35, claro ? '#fff' : '#1e1f27') : (claro ? '#fff' : '#1e1f26'),
    '--borde': claro ? '#10111a17' : '#ffffff12', '--texto': claro ? '#1b1c22' : '#eceef4', '--suave': claro ? '#1b1c2299' : '#eceef499',
    '--acento': acento || (claro ? '#3f7fd6' : '#9cc9ff'), '--sobre': claro ? '#fff' : '#14151a',
    '--acento2': vivos[1] || vivos[0] || null, '--acento3': vivos[2] || vivos[0] || null,
  };
  for (const [k, x] of Object.entries(v)) x ? s.setProperty(k, x) : s.removeProperty(k);
  s.colorScheme = claro ? 'light' : 'dark';
};

// Imprimir lo editado: se hace el PDF como al descargarlo y se pasa a imágenes para la impresora.
$('imprimir').onclick = () => {
  if (!paginas.length) return;
  document.activeElement?.blur?.();
  trabajo('Preparando…', async () => {
    const caja = $('impresion');
    for (const i of caja.querySelectorAll('img')) URL.revokeObjectURL(i.src);
    caja.replaceChildren();
    const doc = await pdfjs.getDocument({ data: (await construir(paginas)).slice(), useSystemFonts: true }).promise;
    const escala = 2.5;
    for (let n = 1; n <= doc.numPages; n++) {
      const p = await doc.getPage(n), vp = p.getViewport({ scale: escala }), c = document.createElement('canvas');
      [c.width, c.height] = [Math.ceil(vp.width), Math.ceil(vp.height)];
      const ctx = c.getContext('2d');
      ctx.fillStyle = '#fff';
      ctx.fillRect(0, 0, c.width, c.height);
      await p.render({ canvasContext: ctx, viewport: vp }).promise;
      const img = new Image();
      img.src = URL.createObjectURL(await new Promise(r => c.toBlob(r, 'image/jpeg', .92)));
      img.style.width = vp.width / escala + 'pt';
      await img.decode();
      caja.append(img);
      progreso(n / doc.numPages);
    }
    doc.loadingTask.destroy();
    setTimeout(() => print(), 60);
  });
};
