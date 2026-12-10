// node pruebas/menu.mjs <majin.exe> <carpeta temporal>
import {spawn,execFileSync} from 'node:child_process';import fs from 'node:fs';import {fileURLToPath} from 'node:url';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-me';fs.rmSync(d,{recursive:true,force:true});
const p=spawn(exe,['--datos',d,'https://example.com/','https://es.wikipedia.org/wiki/Vidrio'],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9399 --mute-audio'}});
const ok=(n,v)=>console.log(v?'OK  ':'MAL ',n);const ps=(f,...a)=>execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL(f,import.meta.url)),'-Id',String(p.pid),...a],{encoding:'utf8'}).trim();
const cap=n=>ps('cap.ps1','-Salida',`${dir}/me${n}.jpg`);
try{await w(9000);
const t=(await(await fetch('http://127.0.0.1:9399/json')).json()).find(t=>t.title==='Barra');const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);
let id=0;const esp={};s.onmessage=m=>{const o=JSON.parse(m.data);if(o.method==='Runtime.exceptionThrown')console.log('EXC',o.params.exceptionDetails.exception?.description);esp[o.id]?.(o.result)};
const cdp=(method,params={})=>new Promise(r=>{esp[++id]=r;s.send(JSON.stringify({id,method,params}))});
const js=async(e,t=450)=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:true});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);await w(t);return r.result?.value};
const pulsa=o=>js(`principal.showPopover();principal.querySelector('[data-orden=${o}]').click()`,1500);
const total='modo.pestanas.length';
await cdp('Runtime.enable');
await js(`$('puntos').click()`);ok('abre',await js(`principal.matches(':popover-open')`));
console.log('    menú',await js(`JSON.stringify(principal.getBoundingClientRect())+' ventana '+innerWidth+'x'+innerHeight+' botones '+[...document.querySelectorAll('header nav button')].map(b=>Math.round(b.offsetWidth))`));cap(1);
await js(`$('zoom').querySelector('[aria-label=Ampliar]').click()`);ok('zoom 110',await js(`modo.zoom`)===110&&await js(`$('porcentaje').textContent`)==='110%');
await js(`$('porcentaje').click()`);ok('zoom 100',await js(`modo.zoom`)===100);
await js(`principal.hidePopover()`);cap(2);
const n=await js(total);await js(`enviar('cerrar',{id:modo.pestanas[0].id})`);await pulsa('reabrir');ok('reabre la cerrada',await js(total)===n&&await js(`urlActiva`)==='https://example.com/');
await js(`enviar('completa')`,900);ok('pantalla completa',await js(`innerWidth===screen.width&&innerHeight===screen.height`));await js(`enviar('completa')`,900);ok('y vuelve',await js(`innerWidth<screen.width`));
await js(`enviar('ajuste',{valores:{contraida:true,arriba:true}})`,700);await js(`$('puntos').click()`);cap(3);await js(`principal.hidePopover()`);
await pulsa('buscar');cap(4);
await pulsa('descargas');cap(5);
const base=ps('ventanas.ps1');console.log('    ventanas',base);
for(const o of ['inspeccionar','tareas','imprimir','guardar']){await pulsa(o);await w(1500);console.log('   ',o,'->',ps('ventanas.ps1'));if(o==='imprimir')cap(6)}
s.close();}catch(e){console.log('ERROR',e)}
execFileSync('taskkill',['/PID',String(p.pid),'/T','/F'],{stdio:'ignore'});await w(1000);process.exit(0);
