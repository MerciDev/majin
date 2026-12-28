// Convierte las listas EasyList y HaGeZi en reglas declarativeNetRequest, en CSS que oculta los huecos
// y en la lista de sitios de anuncios que se abren en otra ventana, que mira Majin porque las reglas no tocan las pestañas.
// Uso: node bloqueo/generar.mjs, y volver a compilar.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';

const LISTAS = [
  'https://easylist.to/easylist/easylist.txt',
  'https://easylist.to/easylist/easyprivacy.txt',
  'https://easylist-downloads.adblockplus.org/easylistspanish.txt',
  'https://raw.githubusercontent.com/hagezi/dns-blocklists/main/adblock/pro.mini.txt',
];
const TIPOS = {
  script: 'script', image: 'image', stylesheet: 'stylesheet', font: 'font', media: 'media', object: 'object',
  xmlhttprequest: 'xmlhttprequest', subdocument: 'sub_frame', ping: 'ping', websocket: 'websocket', other: 'other',
};
const DOMINIO = /^[a-z0-9-]+(\.[a-z0-9-]+)+$/;

const dominios = { todo: new Set(), terceros: new Set(), emergentes: new Set() };
const reglas = new Map();
// Selectores válidos en cualquier web; se descartan los que alguna lista exceptúa por dar problemas.
const ocultar = new Set(), excepciones = new Set();
let omitidas = 0;

function convertir(linea) {
  const permitir = linea.startsWith('@@');
  let filtro = permitir ? linea.slice(2) : linea;
  let opciones = [];
  const i = filtro.lastIndexOf('$');
  if (i > 0 && /^[\w~,=.|*-]+$/.test(filtro.slice(i + 1))) {
    opciones = filtro.slice(i + 1).split(',');
    filtro = filtro.slice(0, i);
  }
  // De las de ventanas emergentes valen las de un sitio entero, en cualquier web.
  if (opciones.includes('popup')) {
    const d = /^\|\|([a-z0-9.-]+)\^?$/.exec(filtro)?.[1];
    if (permitir || !d || !DOMINIO.test(d) || opciones.some(o => o !== 'popup' && o !== 'third-party')) return false;
    return dominios.emergentes.add(d);
  }
  if (/^\/.*\/$/.test(filtro) || /[^\x21-\x7e]/.test(filtro) || filtro.startsWith('||*')) return false;
  const c = {}, si = [], no = [];
  for (const o of opciones) {
    const negada = o.startsWith('~'), n = negada ? o.slice(1) : o;
    if (n === 'third-party') c.domainType = negada ? 'firstParty' : 'thirdParty';
    else if (n === 'match-case') c.isUrlFilterCaseSensitive = true;
    else if (TIPOS[n]) (negada ? no : si).push(TIPOS[n]);
    else if (n.startsWith('domain=')) {
      const d = n.slice(7).toLowerCase().split('|');
      const dentro = d.filter(x => !x.startsWith('~')), fuera = d.filter(x => x.startsWith('~')).map(x => x.slice(1));
      const validos = dentro.filter(x => DOMINIO.test(x));
      if (dentro.length && !validos.length) return false;
      if (fuera.some(x => !DOMINIO.test(x))) return false;
      if (validos.length) c.initiatorDomains = validos;
      if (fuera.length) c.excludedInitiatorDomains = fuera;
    } else return false;
  }
  if (si.length) c.resourceTypes = si;
  else if (no.length) c.excludedResourceTypes = ['main_frame', ...no];
  const solo = /^\|\|([^/^*|]+)\^$/.exec(filtro)?.[1].toLowerCase();
  if (solo && DOMINIO.test(solo)) {
    const claves = Object.keys(c);
    if (!permitir && !claves.length) return dominios.todo.add(solo);
    if (!permitir && claves.length === 1 && c.domainType === 'thirdParty') return dominios.terceros.add(solo);
    c.requestDomains = [solo];
  } else {
    filtro = filtro.replace(/^\*+|\*+$/g, '');
    if (filtro) c.urlFilter = filtro;
    // Sin filtro ni dominios afectaría a toda la web.
    else if (!c.initiatorDomains) return false;
  }
  const r = { priority: permitir ? 2 : 1, action: { type: permitir ? 'allow' : 'block' }, condition: c };
  reglas.set(JSON.stringify(r), r);
  return true;
}

for (const url of LISTAS) {
  const texto = execFileSync('curl', ['-fsSL', '--compressed', url], { encoding: 'utf8', maxBuffer: 1 << 26 });
  const lineas = texto.split(/\r?\n/);
  if (!lineas[0].startsWith('[Adblock')) throw new Error(`${url}: no es una lista`);
  for (const l of lineas) {
    const hueco = /^##([.#][A-Za-z_-][\w-]*)$/.exec(l);
    if (hueco) ocultar.add(hueco[1]);
    const excepcion = /#@#(.+)$/.exec(l);
    if (excepcion) excepciones.add(excepcion[1]);
    if (!l || l[0] === '!' || l[0] === '[' || /#[@?$%]*#/.test(l)) continue;
    if (!convertir(l.trim())) omitidas++;
  }
}
// Sobra el dominio cuyo padre ya está bloqueado.
const cubierto = (d, s) => { for (let i = d.indexOf('.'); i > 0; i = d.indexOf('.', i + 1)) if (s.has(d.slice(i + 1))) return true; return false; };
const todo = [...dominios.todo].filter(d => !cubierto(d, dominios.todo));
const terceros = [...dominios.terceros].filter(d => !dominios.todo.has(d) && !cubierto(d, dominios.todo) && !cubierto(d, dominios.terceros));
const huecos = [...ocultar].filter(s => !excepciones.has(s));
const emergentes = [...dominios.emergentes].filter(d => !cubierto(d, dominios.todo) && !dominios.todo.has(d) && !cubierto(d, dominios.emergentes)).sort();
const salida = [
  { priority: 1, action: { type: 'block' }, condition: { requestDomains: todo } },
  { priority: 1, action: { type: 'block' }, condition: { requestDomains: terceros, domainType: 'thirdParty' } },
  ...reglas.values(),
].map((r, i) => ({ id: i + 1, ...r }));
const json = JSON.stringify(salida);
fs.writeFileSync(new URL('reglas.json', import.meta.url), json);
fs.writeFileSync(new URL('ocultar.css', import.meta.url), huecos.join(',') + '{display:none!important}');
fs.writeFileSync(new URL('emergentes.txt', import.meta.url), emergentes.join('\n') + '\n');
fs.writeFileSync(new URL('version.txt', import.meta.url), new Date().toISOString().slice(0, 19));
console.log({ dominios: todo.length + terceros.length, emergentes: emergentes.length, huecos: huecos.length, reglas: salida.length, omitidas, MB: +(json.length / 1e6).toFixed(1) });
