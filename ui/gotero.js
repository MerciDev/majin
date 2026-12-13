// Cuentagotas: coge un color de cualquier sitio de la pantalla y lo deja listo para copiar.
const gotero = $('gotero'), GOTA = 'M14.5 4.5l5 5M12 7l5 5-8 8H4v-5zM16 3l5 5-2 2-5-5z', MAC = /Mac/.test(navigator.platform);
let esperaColor = null, colorVisto = null;

const aRgb = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16));
function aHsl(c) {
  const [r, g, b] = aRgb(c).map(v => v / 255), M = Math.max(r, g, b), m = Math.min(r, g, b), d = M - m, l = (M + m) / 2;
  const s = d ? d / (1 - Math.abs(2 * l - 1)) : 0;
  const h = !d ? 0 : M === r ? 60 * (((g - b) / d) % 6) : M === g ? 60 * ((b - r) / d + 2) : 60 * ((r - g) / d + 4);
  return [Math.round((h + 360) % 360), Math.round(s * 100), Math.round(l * 100)];
}
// OKLCH, el mismo espacio que usa el tema.
function aOklch(c) {
  const [r, g, b] = aRgb(c).map(v => { v /= 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; });
  const [l, m, s] = [.4122214708 * r + .5363325363 * g + .0514459929 * b, .2119034982 * r + .6806995451 * g + .1073969566 * b, .0883024619 * r + .2817188376 * g + .6299787005 * b].map(Math.cbrt);
  const L = .2104542553 * l + .793617785 * m - .0040720468 * s, A = 1.9779984951 * l - 2.428592205 * m + .4505937099 * s, B = .0259040371 * l + .7827717662 * m - .808675766 * s;
  return [L, Math.hypot(A, B), (Math.atan2(B, A) * 180 / Math.PI + 360) % 360];
}
const formatos = c => {
  const [L, C, H] = aOklch(c);
  return [['HEX', c.toUpperCase()], ['RGB', `rgb(${aRgb(c).join(', ')})`], ['HSL', `hsl(${aHsl(c).map((v, i) => i ? v + '%' : v).join(', ')})`],
    ['OKLCH', `oklch(${(L * 100).toFixed(1)}% ${C.toFixed(3)} ${H.toFixed(0)})`]];
};

async function cogerColor(destino = 'panel') {
  let c = null;
  if (window.EyeDropper) {
    try { c = (await new EyeDropper().open()).sRGBHex; } catch (e) { window.errorGota = String(e); c = null; }
  } else {
    esperaColor?.(null);
    c = await new Promise(r => { esperaColor = r; enviar('cuentagotas'); });
  }
  if (!/^#[0-9a-f]{6}$/i.test(c ?? '')) return null;
  c = c.toLowerCase();
  if (destino === 'panel') {
    enviar('ajuste', { valores: { colores: [c, ...(modo.cfg.colores ?? []).filter(x => x !== c)].slice(0, 8) } });
    verColor(c);
  }
  return c;
}
function colorCogido(c) { esperaColor?.(c); esperaColor = null; }

function verColor(c) {
  colorVisto = c;
  const [L] = aOklch(c), muestra = el('div', { className: 'muestra' }, el('b', {}, c.toUpperCase()));
  muestra.style.setProperty('--c', c);
  muestra.style.color = L > .62 ? '#111' : '#fff';
  const codigos = formatos(c).map(([n, v]) => {
    const b = el('button', { className: 'codigo', ariaLabel: 'Copiar ' + n }, el('small', {}, n), el('span', {}, v), dibujar(COPIAR));
    b.onclick = () => { copiar(v); b.classList.add('copiado'); setTimeout(() => b.classList.remove('copiado'), 1200); };
    return b;
  });
  const recientes = el('div', { className: 'recientes' }, ...(modo.cfg.colores ?? []).map(x => {
    const b = el('button', { ariaLabel: x.toUpperCase() });
    b.dataset.globo = x.toUpperCase();
    b.style.setProperty('--c', x);
    if (x === c) b.ariaCurrent = 'true';
    b.onclick = () => verColor(x);
    return b;
  }));
  const otro = el('button', { className: 'otro' }, dibujar(GOTA), el('span', {}, 'Coger otro'));
  otro.onclick = () => { gotero.hidePopover(); setTimeout(() => cogerColor('panel'), 150); };
  gotero.replaceChildren(muestra, el('div', { className: 'codigos' }, ...codigos), recientes, otro);
  if (!gotero.matches(':popover-open')) gotero.showPopover();
  colocarArriba(gotero);
}

// Debajo de la dirección, o en la esquina si la barra está escondida.
function colocarArriba(f) {
  const r = $('campo').getBoundingClientRect(), seVe = modo.visible && r.width;
  f.style.top = (seVe ? r.bottom + 6 : 10) + 'px';
  f.style[modo.derecha ? 'right' : 'left'] = '10px';
  f.style[modo.derecha ? 'left' : 'right'] = 'auto';
  abrirHueco(f);
  recortarDebajo(f, 0);
}

// Atajos guardados como «ctrl+shift+KeyC»; en el Mac, Ctrl de Windows es ⌘.
const NOMBRES_TECLA = { Comma: ',', Period: '.', Minus: '-', Equal: '=', Slash: '/', Semicolon: ';', Quote: "'", BracketLeft: '[', BracketRight: ']', Backslash: '\\', Backquote: '`', Space: 'Espacio' };
const nombreTecla = k => NOMBRES_TECLA[k] ?? k.replace(/^(Key|Digit)/, '');
function textoCombo(t) {
  if (!t) return '';
  const p = t.split('+'), k = nombreTecla(p.pop());
  const m = MAC ? [['ctrl', '⌃'], ['alt', '⌥'], ['shift', '⇧'], ['meta', '⌘']] : [['ctrl', 'Ctrl'], ['alt', 'Alt'], ['shift', 'Mayús'], ['meta', 'Win']];
  return [...m.filter(([n]) => p.includes(n)).map(([, s]) => s), k].join(' ');
}
const OCUPADOS = ['KeyD', 'KeyO', 'KeyT', 'KeyW', 'KeyL', 'KeyB', 'Comma', 'KeyJ', 'KeyP', 'KeyF', 'KeyQ', 'KeyN', 'KeyC', 'KeyV', 'KeyX', 'KeyA', 'KeyZ', 'KeyY', 'KeyR', 'KeyH', 'KeyM', 'KeyS', 'Digit0', 'Minus', 'Equal']
  .flatMap(k => [k, 'shift+' + k]).map(k => (MAC ? 'meta+' : 'ctrl+') + k);
function comboDe(e) {
  if (!/^(Key[A-Z]|Digit\d|F\d\d?|Comma|Period|Minus|Equal|Slash|Semicolon|Quote|Bracket(Left|Right)|Backslash|Backquote|Space)$/.test(e.code)) return null;
  const m = [e.ctrlKey && 'ctrl', e.altKey && 'alt', e.shiftKey && 'shift', e.metaKey && 'meta'].filter(Boolean);
  if (!m.some(x => x !== 'shift') || (!MAC && e.metaKey)) return null;
  return [...m, e.code].join('+');
}

$('gotero-barra').append(dibujar(GOTA));
$('gotero-barra').onclick = () => cogerColor('panel');
addEventListener('resize', () => { for (const f of [gotero, $('vpn')]) if (f.matches(':popover-open')) colocarArriba(f); });
