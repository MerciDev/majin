// node pruebas/extensiones.mjs <majin.exe> <carpeta temporal>
import {spawn} from 'node:child_process';import fs from 'node:fs';import {fileURLToPath} from 'node:url';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-ex';fs.rmSync(d,{recursive:true,force:true});const ext=fileURLToPath(new URL('extension',import.meta.url));
const ok=(n,v)=>console.log(v?'OK  ':'MAL ',n);const lista=async()=>(await fetch('http://127.0.0.1:9391/json')).json();
const con=async t=>{const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);let i=0;const q={};s.onmessage=m=>{const o=JSON.parse(m.data);if(o.method==='Runtime.exceptionThrown')console.log('EXC',o.params.exceptionDetails.exception?.description??o.params.exceptionDetails.text);q[o.id]?.(o.result)};
const cdp=(method,params={})=>new Promise(r=>{q[++i]=r;s.send(JSON.stringify({id:i,method,params}))});await cdp('Runtime.enable');const js=async(e,t=450)=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:true});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);await w(t);return r.result?.value};js.foto=async f=>fs.writeFileSync(f,Buffer.from((await cdp('Page.captureScreenshot')).data,'base64'));return js};
async function abrir(...a){const p=spawn(exe,['--datos',d,...a],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9391 --mute-audio'}});await w(8000);
return {js:await con((await lista()).find(t=>t.title==='Barra')),cerrar:async()=>{spawn('taskkill',['/PID',String(p.pid)]);await w(3500);ok('se cierra bien',p.exitCode===0)}}}
const ANUNCIO=`fetch('https://ad.doubleclick.net/x',{mode:'no-cors'}).then(()=>'pasa',()=>'bloqueado')`;const pagina=async()=>con((await lista()).find(t=>t.url.startsWith('https://example.com')));
try{let a=await abrir('https://example.com/');
ok('el bloqueador sigue activo',await(await pagina())(ANUNCIO)==='bloqueado');
await a.js(`extension('carpeta',{ruta:${JSON.stringify(ext)}})`,700);ok('pide confirmación',await a.js(`instalando?.fase`)==='confirmar');
await a.js(`$('abrir-sitio').click()`,600);console.log('    ',await a.js(`$('instalar').innerText.replace(/\\n+/g,' · ')`));
await a.js(`$('instalar').querySelector('.si').click()`,1500);ok('instalada',await a.js(`extensiones.length===1&&!instalando`));const id=await a.js(`extensiones[0].id`);
await a.js(`sitio.hidePopover()`);const pg=await pagina();await pg('location.reload()',2500);ok('actúa en las webs',!!await(await pagina())('document.documentElement.dataset.ext'));
await a.js(`$('abrir-sitio').click()`,500);await a.js(`$('rejilla').querySelector('button').click()`,2000);const t=(await lista()).find(t=>t.url.includes('popup.html'));ok('abre su ventanita',!!t);
if(t){const v=await con(t);await v.foto(dir+'/vent.png');console.log('    ',await v(`document.body.dataset.url+' · '+document.body.dataset.titulo+' · '+innerWidth+'x'+innerHeight`));ok('ve la pestaña activa y puede leerla',await v('document.body.dataset.titulo')==='Example Domain');ok('tamaño justo',await v('innerWidth===280&&innerHeight<220'));
await v(`chrome.tabs.create({url:'https://example.org/'})`,2500).catch(()=>{});}
ok('sus enlaces van a una pestaña',await a.js(`urlActiva`)==='https://example.org/'&&!(await lista()).some(t=>t.url.includes('popup.html')));
await a.js(`enviar('activar',{id:modo.pestanas[0].id})`,600);await a.js(`$('abrir-sitio').click()`,400);await a.js(`$('rejilla').querySelector('button').click()`,1500);const habia=(await lista()).some(t=>t.url.includes('popup.html'));await a.js(`enviar('foco')`,900);ok('se cierra al pulsar fuera',habia&&!(await lista()).some(t=>t.url.includes('popup.html')));
await a.cerrar();a=await abrir('https://example.com/');ok('sigue al reabrir',await a.js(`extensiones.length`)===1&&!!await(await pagina())('document.documentElement.dataset.ext'));
await a.js(`$('abrir-sitio').click()`,400);await a.js(`$('gestionar').click()`,800);await a.js(`document.querySelector('.extension .llave').click()`,900);
await a.js(`enviar('activar',{id:modo.pestanas[0].id})`,400);await(await pagina())('location.reload()',2500);ok('desactivada no actúa',!await(await pagina())('document.documentElement.dataset.ext')&&await a.js(`$('rejilla').children.length`)===1);
await a.js(`extension('quitar',{id:'${id}'})`,900);ok('quitada, sin tocar tu carpeta',await a.js(`extensiones.length`)===0&&fs.existsSync(ext+'/manifest.json'));
await a.js(`enviar('ajuste',{valores:{bloqueo:false}})`);await a.cerrar();a=await abrir('https://example.com/');ok('bloqueador desactivado en Ajustes',await(await pagina())(ANUNCIO)!=='bloqueado');
await a.js(`enviar('ajuste',{valores:{bloqueo:true}})`);await a.cerrar();a=await abrir('https://example.com/');ok('y activado otra vez',await(await pagina())(ANUNCIO)==='bloqueado');
await a.js(`enviar('ir',{texto:'https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh'})`,5000);await a.js(`$('abrir-sitio').click()`,600);ok('botón en la tienda',(await a.js(`$('instalar').innerText`)).includes('Añadir a Majin'));await a.cerrar();
}catch(e){console.log('ERROR',e)}process.exit(0);
