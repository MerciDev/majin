import {spawn,execFileSync} from 'node:child_process';import fs from 'node:fs';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-modos';fs.rmSync(d,{recursive:true,force:true});
const p=spawn(exe,['--datos',d,'https://example.com/','https://es.wikipedia.org/wiki/Vidrio'],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9397'}});
const cdp=async(method,params)=>{const t=(await(await fetch('http://127.0.0.1:9397/json')).json()).find(t=>t.title==='Barra');const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);const v=await new Promise(r=>{s.onmessage=m=>r(JSON.parse(m.data).result);s.send(JSON.stringify({id:1,method,params}))});s.close();return v};
const js=async e=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,userGesture:true});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);return r.result?.value};
const cap=n=>execFileSync('pwsh',['-NoProfile','-File',dir+'/cap.ps1','-Id',String(p.pid),'-Salida',`${dir}/m${n}.jpg`]);
const raton=(x,y)=>cdp('Input.dispatchMouseEvent',{type:'mouseMoved',x,y});
const ok=(n,c,x)=>console.log(c?'OK   ':'FALLO',n,c?'':JSON.stringify(x));
try{
await w(10000);
await js(`$('limites').showPopover();$('gb').value='2,75';$('gb').focus()`);await w(300);
console.log('centros Y pie:',await js(`[...document.querySelectorAll('footer > *')].map(e=>{const r=e.getBoundingClientRect();return r.top+r.height/2}).join()`));
cap(1);
await js(`$('gb').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}))`);await w(700);
ok('GB a medida',await js(`$('limite').firstChild.textContent+modo.limite`)==='2,8 GB2750'||await js('modo.limite')===2750,await js('modo.limite'));
console.log('muestra',await js(`$('limite').firstChild.textContent`));
for(const v of ['abc','0','-3','','9999']){await js(`$('gb').value='${v}';$('gb').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}))`);ok('rechaza '+v,await js(`otro.className.includes('mal')&&modo.limite===2750`))}
await js(`$('ajustes').showPopover()`);
for(const k of ['derecha','arriba']){await js(`document.querySelector('[data-clave=${k}]').click()`);await w(600)}
cap(2);
await js(`$('ajustes').hidePopover();document.querySelector('[data-clave=derecha]').click()`);await w(400);await js(`document.querySelector('[data-clave=arriba]').click()`);await w(400);
await js(`document.activeElement.blur();document.querySelector('[data-clave=ocultar]').click()`);await w(400);await raton(600,3);await w(900);
ok('se oculta',await js('modo.visible')===false,await js('JSON.stringify([modo.visible,dentro,document.activeElement.id])'));cap(3);
await raton(3,300);await w(700);ok('asoma en el borde',await js('modo.visible')===true);cap(4);
await raton(120,300);await w(600);ok('sigue a la vista dentro',await js('modo.visible')===true);
await raton(700,4);await w(900);ok('se vuelve a ocultar',await js('modo.visible')===false);
const c=JSON.parse(fs.readFileSync(d+'/config.json'));ok('guarda ajustes',c.ocultar&&!c.derecha&&!c.arriba&&c.ram_mb===2750,c);
}catch(e){console.log('ERROR',e)}
spawn('taskkill',['/PID',String(p.pid)]);await w(3000);process.exit(0);
