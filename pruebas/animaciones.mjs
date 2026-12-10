import {spawn,execFileSync} from 'node:child_process';import fs from 'node:fs';
const [exe,dir,ms,fotos]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-an';fs.rmSync(d,{recursive:true,force:true});fs.mkdirSync(d);
fs.writeFileSync(d+'/config.json',JSON.stringify({ocultar:true,animacion_ms:+ms}));
const p=spawn(exe,['--datos',d,'https://example.com/','https://es.wikipedia.org/wiki/Vidrio'],{stdio:['ignore','ignore','pipe'],env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9397'}});
let log=[];p.stderr.on('data',x=>log.push(...String(x).split('\n').filter(l=>l.startsWith('F ')).map(l=>l.split(' ').slice(1).map(Number))));
const cdp=async(method,params)=>{const t=(await(await fetch('http://127.0.0.1:9397/json')).json()).find(t=>t.title==='Barra');const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);const v=await new Promise(r=>{s.onmessage=m=>r(JSON.parse(m.data).result);s.send(JSON.stringify({id:1,method,params}))});s.close();return v};
const js=async e=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:true});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);return r.result?.value};
const raton=(x,y)=>cdp('Input.dispatchMouseEvent',{type:'mouseMoved',x,y});
const cap=n=>execFileSync('pwsh',['-NoProfile','-File',dir+'/cap.ps1','-Id',String(p.pid),'-Salida',`${dir}/an${n}.jpg`]);
const cuadros=n=>{const g=log.map((f,i)=>i&&f[1]>log[i-1][1]?f[1]-log[i-1][1]:0).filter(Boolean);console.log(n,'fotogramas',log.length,'| medio',(g.reduce((a,b)=>a+b,0)/g.length).toFixed(1)+' ms','| peor',Math.max(...g).toFixed(1)+' ms');log=[]};
try{await w(10000);log=[];
if(!fotos){
 for(const n of [1,2,3]){await raton(3,300);await w(700);cuadros('abrir '+n);await raton(700,3);await w(1000);cuadros('cerrar '+n)}
 await js(`document.querySelector('[data-clave=ocultar]').click()`);await w(800);cuadros('fijar');
 console.log('filas tras abrir y cerrar:',await js(`enviar('nueva');new Promise(r=>setTimeout(()=>r(document.querySelectorAll('.p').length),700))`),await js(`enviar('cerrar',{id:3});new Promise(r=>setTimeout(()=>r(document.querySelectorAll('.p').length),700))`));
 await js(`document.querySelector('[data-clave=arriba]').click();new Promise(r=>setTimeout(r,700))`);console.log('clases:',await js('document.body.className'));
 await w(2000);log=[];console.log('reposo:',execFileSync('pwsh',['-NoProfile','-Command',`$q=Get-Process -Id ${p.pid};$a=$q.CPU;Start-Sleep 6;$q.Refresh();"{0:n1} ms de CPU en 6 s" -f (($q.CPU-$a)*1000)`],{encoding:'utf8'}).trim(),'| fotogramas',log.length);
}else{await raton(3,300);await w(200);cap(1);await w(+ms);await js(`$('ajustes').showPopover()`);await w(150);cap(2);}
}catch(e){console.log('ERROR',e)}
spawn('taskkill',['/PID',String(p.pid)]);await w(2500);process.exit(0);
