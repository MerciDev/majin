// node pruebas/menus.mjs <majin.exe> <carpeta temporal>
import {spawn,execFileSync} from 'node:child_process';import fs from 'node:fs';import {fileURLToPath} from 'node:url';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-mn';fs.rmSync(d,{recursive:true,force:true});
const p=spawn(exe,['--datos',d,'https://es.wikipedia.org/wiki/Vidrio'],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9394 --mute-audio'}});
const ok=(n,v)=>console.log(v?'OK  ':'MAL ',n);const cap=n=>execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL('cap.ps1',import.meta.url)),'-Id',String(p.pid),'-Salida',`${dir}/me${n}.jpg`]);
try{await w(8000);
const t=(await(await fetch('http://127.0.0.1:9394/json')).json()).find(t=>t.title==='Barra');const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);
let id=0;const esp={};s.onmessage=m=>{const o=JSON.parse(m.data);if(o.method==='Runtime.exceptionThrown')console.log('EXC',o.params.exceptionDetails.exception?.description??o.params.exceptionDetails.text);esp[o.id]?.(o.result)};
const cdp=(method,params={})=>new Promise(r=>{esp[++id]=r;s.send(JSON.stringify({id,method,params}))});await cdp('Runtime.enable');
const js=async(e,t=450)=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:true});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);await w(t);return r.result?.value};
await js(`const menu=n=>{const f=document.querySelectorAll('#espacios button[data-id]')[n],r=f.getBoundingClientRect();f.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:r.x+14,clientY:r.y+14}))};const op=t=>[...contexto.querySelectorAll('button')].find(b=>b.textContent===t).click();0`);
await js(`enviar('espacio',{que:'nuevo'})`,900);await js(`enviar('ir',{texto:'https://example.com/'})`,2500);await js(`enviar('espacio',{que:'nuevo'})`,900);await js(`enviar('ir',{texto:'https://example.org/'})`,2500);
ok('iconos centrados',await js(`(()=>{const b=[...document.querySelectorAll('#espacios button[data-id]')].map(x=>x.getBoundingClientRect()),r=$('espacios').getBoundingClientRect();return Math.abs((b[0].left+b.at(-1).right)/2-(r.left+r.right)/2)<1.5})()`));
await js(`menu(2);op('Cambiar color')`,600);ok('editor en el menú',await js(`!!contexto.querySelector('.editor')&&contexto.scrollWidth<=contexto.clientWidth`));
await js(`contexto.querySelectorAll('.pasteles div button')[6].click()`);await js(`contexto.hidePopover()`,500);
await js(`menu(0);op('Cambiar color')`,1500);ok('desde otro espacio, pasa a él y abre el editor',await js(`modo.espacio===modo.espacios[0].id&&contexto.matches(':popover-open')&&!!contexto.querySelector('.editor')`));ok('con el teclado en la barra',await js(`document.hasFocus()`));
await js(`contexto.querySelectorAll('.pasteles div button')[2].click()`);cap(2);await js(`contexto.hidePopover()`,500);
ok('cada uno con su color',await js(`JSON.stringify(modo.espacios.map(s=>s.tema.puntos.length))`)==='[1,0,1]'&&await js(`modo.espacios[0].tema.puntos[0][0]!==modo.espacios[2].tema.puntos[0][0]`));
ok('menú igual que la ventana',(await js(`document.documentElement.style.getPropertyValue('--menu')`)).includes('/ 0.000)'));
await js(`$('puntos').click()`);ok('recorta lo de debajo',(await js(`getComputedStyle($('panel')).clipPath`)).startsWith('path'));cap(3);await js(`principal.hidePopover()`);await js(`$('abrir-ajustes').click()`);cap(4);await js(`$('ajustes').hidePopover()`);
await js(`enviar('ajustes')`,700);await js(`abrirSeccion(1);0`);const fila=`document.querySelector('[aria-label="Opacidad de los menús"]').closest('.ajuste').hidden`;ok('opacidad propia oculta en automático',await js(fila));
await js(`document.querySelector('[aria-label="Menús como la ventana"]').click()`);ok('y visible al separarla',!await js(fila));ok('menú más denso',/\/ 0\.7/.test(await js(`document.documentElement.style.getPropertyValue('--menu')`)));
await js(`document.querySelector('[aria-label="Opacidad de los menús"]').scrollIntoView({block:'center'});$('puntos').click()`);cap(5);await js(`principal.hidePopover()`);
await js(`document.querySelector('[aria-label="Menús como la ventana"]').click()`);await js(`document.querySelector('#contenido').scrollTop=0;$('puntos').click()`);cap(6);
await js(`principal.hidePopover()`,600);ok('y lo devuelve al cerrar',await js(`getComputedStyle($('panel')).clipPath+getComputedStyle($('pagina')).clipPath`)==='nonenone');
await js(`$('limite').click()`);cap(1);
s.close();}catch(e){console.log('ERROR',e)}
spawn('taskkill',['/PID',String(p.pid)]);await w(2500);console.log('cerrado:',p.exitCode);process.exit(0);
