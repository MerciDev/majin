import {spawn} from 'node:child_process';import fs from 'node:fs';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-ex';fs.rmSync(d,{recursive:true,force:true});
const p=spawn(exe,['--datos',d,'https://adblock.turtlecute.org/'],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9397 --mute-audio'}});
await w(30000);
try{const t=(await(await fetch('http://127.0.0.1:9397/json')).json()).find(t=>t.url.includes('turtlecute'));
const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);
const js=e=>new Promise(r=>{s.onmessage=m=>r(JSON.parse(m.data).result?.result?.value);s.send(JSON.stringify({id:1,method:'Runtime.evaluate',params:{expression:e,returnByValue:true,awaitPromise:true}}))});
fs.writeFileSync(dir+'/ex.txt',await js('document.body.innerText')||'');fs.writeFileSync(dir+'/ex.html',await js('document.documentElement.outerHTML')||'');
}catch(e){console.log('ERROR',e.message)}
spawn('taskkill',['/PID',String(p.pid)]);await w(2000);process.exit(0);
