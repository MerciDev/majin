import {spawn,execFileSync} from 'node:child_process';import fs from 'node:fs';
const [antes,ahora,dir,medir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-act';fs.rmSync(d,{recursive:true,force:true});fs.mkdirSync(d);
fs.writeFileSync(d+'/config.json',JSON.stringify({sin_bloqueo:['youtube.com','127.0.0.1','localhost']}));
for(const [n,exe] of [['antes',antes],['ahora',ahora]]){
const p=spawn(exe,['--datos',d,'--sin-limites','https://www.marca.com/','https://www.20minutos.es/','https://www.theguardian.com/international','https://example.com/'],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9397 --mute-audio'}});
await w(35000);
const l=(await(await fetch('http://127.0.0.1:9397/json')).json());
const js=async(q,e)=>{const t=l.find(t=>t.url.includes(q));const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);const v=await new Promise(r=>{s.onmessage=m=>r(JSON.parse(m.data).result?.result?.value);s.send(JSON.stringify({id:1,method:'Runtime.evaluate',params:{expression:e,returnByValue:true,awaitPromise:true}}))});s.close();return v};
console.log(n,execFileSync('pwsh',['-NoProfile','-Command',`$m=& '${medir}' -Id ${p.pid}; "$($m.ActivaMB) MB activa, $($m.ReservadaMB) reservada"`],{encoding:'utf8'}).trim(),'| Pinterest:',await js('example.com',`fetch('https://trk.pinterest.com/',{mode:'no-cors'}).then(()=>'pasa',()=>'bloqueado')`),'| texto:',await js('marca.com','document.body.innerText.length'),await js('20minutos','document.body.innerText.length'),await js('theguardian','document.body.innerText.length'));
await new Promise(r=>{p.on('exit',r);spawn('taskkill',['/PID',String(p.pid)]);setTimeout(r,8000)});await w(2500)}
process.exit(0);
