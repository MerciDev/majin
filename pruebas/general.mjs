import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
const [exe, dir] = process.argv.slice(2);
const espera = ms => new Promise(r => setTimeout(r, ms));
const PUERTO = 9377;
const env = { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PUERTO}` };
const datos = path.join(dir, 'd-prueba');
fs.rmSync(datos, { recursive: true, force: true });
fs.mkdirSync(datos, { recursive: true });
const cfg = { max_vivas: 3, minutos: 10, ram_mb: 4000 };
fs.writeFileSync(path.join(datos, 'config.json'), JSON.stringify(cfg));
const srv = http.createServer((q, r) => {
  r.setHeader('content-type', 'text/html');
  r.end(`<title>P ${q.url}</title><input id=i><a id=a target=_blank href="/enlace">x</a><script>window.m=new Uint8Array(8e7).fill(7)</script>`);
}).listen(0, '127.0.0.1');
await espera(100);
const base = `http://127.0.0.1:${srv.address().port}`;

const lista = async () => (await fetch(`http://127.0.0.1:${PUERTO}/json`)).json();
async function cdp(t, metodo, params = {}) {
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  const r = await new Promise(r => { ws.onmessage = m => r(JSON.parse(m.data)); ws.send(JSON.stringify({ id: 1, method: metodo, params })); });
  ws.close();
  return r.result;
}
const js = async (t, e) => (await cdp(t, 'Runtime.evaluate', { expression: e, returnByValue: true, userGesture: true })).result?.value;
const barra = async () => (await lista()).find(t => t.title === 'Barra');
const filas = async () => JSON.parse(await js(await barra(), `JSON.stringify([...filas].map(([id,f])=>({id,c:f.className,t:f.children[1].textContent})))`));
const orden = async o => { await js(await barra(), `enviar(${JSON.stringify(o.op)}, ${JSON.stringify(o)})`); await espera(1500); };
const paginas = async () => (await lista()).filter(t => t.type === 'page' && t.url.startsWith(base)).map(t => t.url.replace(base, '')).sort();
let fallos = 0;
const ok = (n, c, d) => { if (!c) fallos++; console.log(c ? 'OK   ' : 'FALLO', n, c ? '' : JSON.stringify(d)); };
const abrir = () => spawn(exe, ['--datos', datos], { env, stdio: ['ignore','ignore','inherit'] });
const cerrar = p => new Promise(r => { p.on('exit', r); spawn('taskkill', ['/PID', String(p.pid)]); setTimeout(() => r('timeout'), 8000); });

let p = abrir();
try {
  await espera(5000);
  let f = await filas();
  ok('arranca con una pestaña vacía', f.length === 1 && f[0].t === 'Nueva pestaña', f);
  await orden({ op: 'ir', texto: base + '/1' });
  ok('navega', (await paginas()).join() === '/1', await paginas());
  const t1 = (await lista()).find(t => t.url === base + '/1');
  await js(t1, `document.getElementById('i').focus()`);
  await cdp(t1, 'Input.insertText', { text: 'hola' });
  for (const n of [2, 3, 4, 5]) { await orden({ op: 'nueva' }); await orden({ op: 'ir', texto: `${base}/${n}` }); }
  await espera(4000);
  ok('tope de 3 vivas y respeta formulario', (await paginas()).join() === '/1,/4,/5', await paginas());
  f = await filas();
  ok('marca dormidas 2 y 3', f.filter(x => x.c.includes('dormida')).map(x => x.t).join() === 'P /2,P /3', f);
  await orden({ op: 'activar', id: f[1].id });
  ok('despierta al activar', (await paginas()).includes('/2'), await paginas());
  const t2 = (await lista()).find(t => t.url === base + '/2');
  await js(t2, `document.getElementById('a').click()`); await espera(2500);
  ok('enlace _blank abre pestaña', (await filas()).at(-1).t === 'P /enlace', await filas());
  f = await filas();
  await orden({ op: 'fijar', id: f[4].id });
  await orden({ op: 'cerrar', id: f.at(-1).id });
  ok('cierra', (await filas()).length === 5, await filas());
  await orden({ op: 'limite', mb: 1500 });
  ok('guarda límite', JSON.parse(fs.readFileSync(path.join(datos, 'config.json'))).ram_mb === 1500);
  ok('medidor', /\d+ MB|GB/.test(await js(await barra(), `$('ram').textContent`)), 0);
  console.log('RAM en la barra:', await js(await barra(), `$('ram').textContent`));
  // Una web no puede dar órdenes al navegador.
  const w = (await lista()).find(t => t.url.startsWith(base));
  await js(w, `window.ipc.postMessage(JSON.stringify({op:'nueva'}))`); await espera(1000);
  ok('web sin acceso a órdenes', (await filas()).length === 5, await filas());
  const img = await cdp(await barra(), 'Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(dir, 'barra.png'), Buffer.from(img.data, 'base64'));
  await espera(3500);
  const r = await cerrar(p);
  ok('cierre limpio', r === 0, r);
  await espera(2000);
  p = abrir();
  await espera(5000);
  f = await filas();
  ok('restaura 5 y solo carga 1', f.length === 5 && (await paginas()).length === 1, [f, await paginas()]);
  ok('restaura la fijada', f.filter(x => x.c.includes('fija')).length === 1, f);
  await orden({ op: 'limite', mb: 120 });
  for (const x of f.slice(0, 3)) await orden({ op: 'activar', id: x.id });
  console.log("RAM antes:", await js(await barra(), `$("ram").textContent`)); await espera(12000); console.log("RAM tras:", await js(await barra(), `$("ram").textContent`));
  ok('límite de RAM deja la activa y la fijada', (await paginas()).join() === '/3,/5', await paginas());
} catch (e) { fallos++; console.log('ERROR', e); }
await cerrar(p);
srv.close(); srv.closeAllConnections();
console.log('fallos:', fallos);
process.exit(0);
