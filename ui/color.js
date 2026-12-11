// Tema: hasta tres puntos sobre un círculo cromático (ángulo = tono, distancia al centro = intensidad).
const PASTELES = [[70, .12], [355, .75], [320, .7], [20, .95], [50, .95], [88, .95], [155, .95], [230, .8], [285, .75]];
const LUCES = [.88, .78, .66];
// Giro de los demás puntos respecto al primero, según cuántos haya.
const ARMONIAS = { 2: [[180], [45], [90]], 3: [[120, 240], [150, 210], [40, 320]] };
const MODOS = [
  ['auto', 'Automático', 'M11 4l2 6 6 2-6 2-2 6-2-6-6-2 6-2zM19 3v4M17 5h4'],
  ['claro', 'Claro', 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1 1M18 18l1 1M5 19l1-1M18 6l1-1'],
  ['oscuro', 'Oscuro', 'M20 14A8 8 0 1 1 10 4a6.5 6.5 0 0 0 10 10z'],
];
const PASOS = 16;
const sistemaClaro = matchMedia('(prefers-color-scheme: light)');
const polar = ([x, y]) => { const a = x - .5, b = y - .5; return { h: (Math.atan2(b, a) * 180 / Math.PI + 360) % 360, r: Math.min(1, Math.hypot(a, b) / .42) }; };
const lugar = (h, r) => { const a = h * Math.PI / 180; return [.5 + Math.cos(a) * r * .42, .5 + Math.sin(a) * r * .42]; };
const color = (p, luz, fuerza = .11) => { const { h, r } = polar(p); return `oklch(${luz} ${(r * fuerza).toFixed(3)} ${h.toFixed(1)})`; };
const opacidadActual = () => {
  const m = /\/\s*([\d.]+)(%?)/.exec(getComputedStyle(document.documentElement).getPropertyValue('--tinte'));
  return m ? Math.round(m[2] ? +m[1] : m[1] * 100) : 50;
};

// Lo elegido aquí manda sobre el CSS propio; sin elegir, se respeta ese CSS.
let claroEnviado = false, paletaEnviada = '';
function tema({ opacidad, acento, tema: t, menus_iguales, opacidad_menus }) {
  const raiz = document.documentElement, s = raiz.style;
  const poner = (k, v) => v === null ? s.removeProperty(k) : s.setProperty(k, v);
  const claro = t.modo === 'claro' || (t.modo === 'auto' && sistemaClaro.matches);
  poner('--tinte', null);
  const alfa = (opacidad ?? opacidadActual()) / 100;
  raiz.classList.toggle('claro', claro);
  if (claro) poner('--tinte', `rgb(246 246 250 / ${alfa})`);
  else if (opacidad !== null) poner('--tinte', `rgb(10 11 16 / ${alfa})`);
  const luz = claro ? .7 + .24 * t.luz : .12 + .3 * t.luz;
  const c = t.puntos.map(p => color(p, luz.toFixed(3), claro ? .08 : .085).replace(')', ` / ${alfa})`));
  poner('--fondo', [null, c[0], `linear-gradient(135deg, ${c[0]}, ${c[1]})`,
    `linear-gradient(135deg, ${c[0]}, ${c[1]} 50%, ${c[2]})`][c.length]);
  // Bajo los menús ya está el tinte de la ventana: solo se añade lo que falte hasta su opacidad.
  const total = menus_iguales ? alfa : Math.max(alfa, opacidad_menus / 100);
  const falta = alfa < 1 ? ((total - alfa) / (1 - alfa)).toFixed(3) : 0;
  const m = t.puntos.map(p => color(p, luz.toFixed(3), claro ? .08 : .085).replace(')', ` / ${falta})`));
  poner('--menu', m.length > 1 ? `linear-gradient(135deg, ${m.join(', ')})` : m[0] ?? `rgb(${claro ? '246 246 250' : '10 11 16'} / ${falta})`);
  poner('--acento', c.length ? color(t.puntos[0], claro ? .56 : .84, claro ? .15 : .1) : acento);
  // Los mismos colores, vivos, para el icono de carga: con dos, el del medio es la mezcla.
  const v = t.puntos.map(p => color(p, claro ? .6 : .76, .17)), [v1, v2 = v1, v3] = v;
  poner('--tema-1', v1 ?? null);
  poner('--tema-2', v3 || !v1 ? v2 ?? null : `color-mix(in oklab, ${v1}, ${v2})`);
  poner('--tema-3', v3 ?? v2 ?? null);
  poner('--grano', String(t.grano / (PASOS - 1) * .22));
  if (claro !== claroEnviado) enviar('claro', { si: claroEnviado = claro });
  // Las páginas propias (la de PDF) van opacas: los tonos sin transparencia.
  const paleta = { claro, acento: getComputedStyle(raiz).getPropertyValue('--acento').trim(), tonos: t.puntos.map(p => color(p, luz.toFixed(3), claro ? .08 : .085)), vivos: v };
  const texto = JSON.stringify(paleta);
  if (texto !== paletaEnviada) { paletaEnviada = texto; enviar('paleta', paleta); }
}
sistemaClaro.addEventListener('change', () => { if (modo.cfg) tema(modo.cfg); });

function editorColor() {
  let t, opacidad, pagina = 0, moviendo = false;
  const ver = () => tema({ ...modo.cfg, tema: t, opacidad });
  const guardar = () => poner({ tema: t });
  const campo = el('div', { className: 'campo' }), modos = el('nav'), mas = el('nav');
  const armonizar = () => {
    const giros = ARMONIAS[t.puntos.length]?.[t.armonia];
    if (!giros) return;
    const { h, r } = polar(t.puntos[0]);
    giros.forEach((g, i) => { t.puntos[i + 1] = lugar(h + g, r); });
  };
  const cambiar = () => { armonizar(); pintarPuntos(); ver(); };
  const mover = (i, x, y) => {
    const { h, r } = polar([x, y]);
    t.puntos[i] = lugar(h, r);
    if (i) t.armonia = null;
    cambiar();
  };

  const puntos = [0, 1, 2].map(i => {
    const b = el('button', { className: i ? 'punto' : 'punto primero', ariaLabel: 'Color ' + (i + 1) });
    b.onkeydown = e => {
      const d = { ArrowLeft: [-.02, 0], ArrowRight: [.02, 0], ArrowUp: [0, -.02], ArrowDown: [0, .02] }[e.key];
      if (!d) return;
      e.preventDefault();
      mover(i, t.puntos[i][0] + d[0], t.puntos[i][1] + d[1]);
      guardar();
    };
    return b;
  });
  const pintarPuntos = () => {
    puntos.forEach((b, i) => {
      const p = t.puntos[i];
      b.hidden = !p;
      if (!p) return;
      b.style.setProperty('--x', p[0]);
      b.style.setProperty('--y', p[1]);
      b.style.setProperty('--c', color(p, t.luz));
    });
    sumar.disabled = t.puntos.length > 2;
    restar.disabled = !t.puntos.length;
    armonia.disabled = t.puntos.length < 2;
  };

  // Pulsar una zona vacía lleva ahí el color principal.
  let cual = 0;
  const seguir = e => { const r = campo.getBoundingClientRect(); mover(cual, (e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height); };
  campo.onpointerdown = e => {
    if (e.button || e.target.closest('nav button')) return;
    cual = Math.max(0, puntos.indexOf(e.target));
    moviendo = true;
    campo.setPointerCapture(e.pointerId);
    seguir(e);
  };
  campo.onpointermove = e => { if (moviendo) seguir(e); };
  campo.onpointerup = campo.onpointercancel = () => { if (moviendo) { moviendo = false; guardar(); } };

  for (const [valor, nombre, d] of MODOS) {
    const b = el('button', { role: 'radio', ariaLabel: nombre }, ...dibujo(d).childNodes);
    b.dataset.globo = nombre;
    b.onclick = () => { t.modo = valor; ver(); guardar(); };
    modos.append(b);
    alCambiar(c => { b.ariaChecked = c.tema.modo === valor; });
  }
  const sumar = botonIcono('', 'Añadir color', 'M12 5v14M5 12h14', () => {
    if (!t.puntos.length) t.puntos.push(lugar(230, .8));
    else { t.puntos.push([.5, .5]); t.armonia = 0; }
    cambiar(); guardar();
  });
  const restar = botonIcono('', 'Quitar color', 'M5 12h14', () => { t.puntos.pop(); cambiar(); guardar(); });
  const armonia = botonIcono('', 'Armonía', 'M12 4a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM6 14a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM18 14a3 3 0 1 0 0 6 3 3 0 0 0 0-6z', () => {
    t.armonia = ((t.armonia ?? -1) + 1) % 3;
    cambiar(); guardar();
  });
  // Coge de la pantalla el color que se está moviendo, o el principal.
  const gota = botonIcono('', 'Cuentagotas', GOTA, async () => {
    const c = await cogerColor('tema');
    if (!c) return;
    const [L, C, H] = aOklch(c);
    if (!t.puntos.length) t.puntos.push([.5, .5]);
    const i = Math.min(cual, t.puntos.length - 1);
    t.puntos[i] = lugar(H, Math.min(1, C / .11));
    t.luz = Math.min(.95, Math.max(.35, +L.toFixed(2)));
    if (i) t.armonia = null;
    cambiar();
    guardar();
  });
  mas.append(sumar, restar, armonia, gota);
  campo.append(modos, ...puntos, mas);

  const muestras = el('div');
  const pasar = n => {
    pagina = n;
    antes.disabled = !n;
    despues.disabled = n === LUCES.length - 1;
    muestras.replaceChildren(...PASTELES.map(([h, r], i) => {
      const b = el('button', { ariaLabel: `Pastel ${n * PASTELES.length + i + 1}` });
      b.style.setProperty('--c', color(lugar(h, r), LUCES[n]));
      b.onclick = () => { t.luz = LUCES[n]; t.puntos[0] = lugar(h, r); cambiar(); guardar(); };
      return b;
    }));
  };
  const antes = botonIcono('', 'Anteriores', 'M15 5l-7 7 7 7', () => pasar(pagina - 1));
  const despues = botonIcono('', 'Siguientes', 'M9 5l7 7-7 7', () => pasar(pagina + 1));

  // La onda crece con la opacidad.
  const nivel = el('input', { type: 'range', min: 0, max: 100, step: 1, ariaLabel: 'Opacidad' }), onda = el('div', { className: 'onda' });
  onda.innerHTML = '<svg viewBox="0 0 230 48" preserveAspectRatio="none"><path/></svg>'.repeat(2);
  onda.append(nivel);
  const ondular = () => {
    const alto = nivel.value / 100 * 11;
    let d = '';
    for (let x = 6; x <= 224; x += 3) d += `${d ? 'L' : 'M'}${x} ${(24 - Math.sin((x - 6) / 218 * Math.PI * 12) * alto).toFixed(1)}`;
    for (const p of onda.querySelectorAll('path')) p.setAttribute('d', d);
    onda.style.setProperty('--p', nivel.value + '%');
  };
  nivel.oninput = () => { opacidad = +nivel.value; ondular(); ver(); };
  nivel.onchange = () => poner({ opacidad });

  const rueda = el('div', { className: 'rueda', role: 'slider', tabIndex: 0, ariaLabel: 'Textura', ariaValueMin: 0, ariaValueMax: PASOS - 1 });
  for (let i = 0; i < PASOS; i++) { const m = el('i'); m.style.setProperty('--g', i * 360 / PASOS + 'deg'); rueda.append(m); }
  const girar = n => {
    t.grano = n;
    rueda.ariaValueNow = n;
    [...rueda.children].forEach((m, i) => { m.className = i === n ? 'aqui' : i < n ? 'si' : ''; });
  };
  const apuntar = e => {
    const r = rueda.getBoundingClientRect();
    const g = (Math.atan2(e.clientX - r.x - r.width / 2, r.y + r.height / 2 - e.clientY) * 180 / Math.PI + 360) % 360;
    const n = Math.round(g / 360 * PASOS) % PASOS;
    // Al pasar por arriba se queda en el tope en vez de saltar al otro extremo.
    if (e.type === 'pointerdown' || Math.abs(n - t.grano) < PASOS / 2) { girar(n); ver(); }
  };
  let girando = false;
  rueda.onpointerdown = e => { if (e.button) return; girando = true; rueda.setPointerCapture(e.pointerId); apuntar(e); };
  rueda.onpointermove = e => { if (girando) apuntar(e); };
  rueda.onpointerup = rueda.onpointercancel = () => { if (girando) { girando = false; guardar(); } };
  rueda.onkeydown = e => {
    const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    girar(Math.min(PASOS - 1, Math.max(0, t.grano + d))); ver(); guardar();
  };

  alCambiar(c => {
    if (moviendo || girando || nivel.matches(':active')) return;
    t = structuredClone(c.tema);
    opacidad = c.opacidad;
    nivel.value = opacidad ?? opacidadActual();
    ondular(); girar(t.grano); pintarPuntos();
  });
  pasar(Math.max(0, LUCES.indexOf(t.luz)));
  return el('div', { className: 'editor' }, campo, el('div', { className: 'pasteles' }, antes, muestras, despues), el('div', { className: 'mandos' }, onda, rueda));
}
