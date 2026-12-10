// node pruebas/ajustes.mjs <majin.exe> <carpeta temporal>
import {spawn,execFileSync} from 'node:child_process';import fs from 'node:fs';import {fileURLToPath} from 'node:url';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-aj';fs.rmSync(d,{recursive:true,force:true});
const p=spawn(exe,['--datos',d,'https://example.com/'],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9398 --mute-audio'}});
const cfg=()=>JSON.parse(fs.readFileSync(d+'/config.json','utf8'));
const ok=(n,v)=>console.log(v?'OK  ':'MAL ',n);
try{await w(6000);
const t=(await(await fetch('http://127.0.0.1:9398/json')).json()).find(t=>t.title==='Barra');const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);
let id=0;const esp={};s.onmessage=m=>{const o=JSON.parse(m.data);if(o.method==='Runtime.exceptionThrown')console.log('EXC',o.params.exceptionDetails.exception?.description);esp[o.id]?.(o.result)};
const cdp=(method,params={})=>new Promise(r=>{esp[++id]=r;s.send(JSON.stringify({id,method,params}))});
const js=async e=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:true});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);await w(350);return r.result?.value};
const cap=n=>execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL('cap.ps1',import.meta.url)),'-Id',String(p.pid),'-Salida',`${dir}/aj${n}.jpg`]);
await cdp('Runtime.enable');
await js(`$('ajustes').showPopover();$('todos').click()`);
ok('abre la página',await js(`!$('pagina').hidden`));
for(let i=0;i<7;i++){const n=await js(`abrirSeccion(${i});document.querySelectorAll('#contenido .ajuste, #contenido .disenos, #contenido textarea').length`);ok('sección '+i+' con '+n+' filas',n>0);
 ok('  sin desbordes',await js(`$('contenido').scrollWidth<=$('contenido').clientWidth`));}
await js(`abrirSeccion(0)`);cap(1);
await js(`(()=>{const i=document.querySelector('[aria-label="Límite de memoria"]');i.value='1,5';i.onchange()})()`);ok('límite 1,5 GB',cfg().ram_mb===1500);
await js(`(()=>{const i=document.querySelector('[aria-label="Límite de memoria"]');i.value='abc';i.onchange()})()`);ok('rechaza texto',cfg().ram_mb===1500);
await js(`document.querySelector('[aria-label="Aceleración gráfica"]').click()`);ok('avisa de reinicio',cfg().gpu===false&&await js(`[...document.querySelectorAll('.nombre small')].some(x=>!x.hidden)`));
await js(`abrirSeccion(3);document.querySelector('#op-buscador').showPopover()`);await w(300);cap(2);
await js(`document.querySelectorAll('#op-buscador button')[1].click()`);ok('buscador Google',cfg().buscador.includes('google'));
await js(`abrirSeccion(4);(()=>{const i=document.querySelector('[aria-label="Sitios guardados"]');i.value='https://www.ejemplo.es/x';i.onkeydown({key:'Enter'})})()`);ok('añade sitio',cfg().conservar.includes('ejemplo.es'));
await js(`abrirSeccion(1);(()=>{const i=document.querySelector('[aria-label="Ancho"]');i.value=300;i.onchange()})()`);ok('ancho 300',cfg().ancho===300);cap(3);
await js(`document.querySelectorAll('.disenos button')[2].click()`);await w(500);ok('contraída',cfg().contraida&&cfg().arriba);cap(4);
await js(`document.querySelectorAll('.disenos button')[0].click()`);ok('vuelve a única',!cfg().contraida&&!cfg().arriba);
await js(`abrirSeccion(6);(()=>{const t=document.querySelector('#contenido textarea');t.value=':root{--radio:4px}';t.oninput()})()`);await w(700);ok('guarda CSS',fs.readFileSync(d+'/estilo.css','utf8').includes('4px'));
await js(`enviar('activar',{id:modo.pestanas.find(p=>p.url.includes('example')).id})`);ok('al cambiar de pestaña se quita',await js(`$('pagina').hidden`));
s.close();}catch(e){console.log('ERROR',e)}
spawn('taskkill',['/PID',String(p.pid)]);await w(2500);console.log('cerrado:',p.exitCode);process.exit(0);
