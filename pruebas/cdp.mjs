import {spawn} from 'node:child_process';import fs from 'node:fs';export const w=ms=>new Promise(r=>setTimeout(r,ms));
export async function abrir(exe,d,url,cfg,sigue){if(!sigue){fs.rmSync(d,{recursive:true,force:true});fs.mkdirSync(d)}if(!sigue||cfg)fs.writeFileSync(d+'/config.json',JSON.stringify({derecha:false,arriba:false,...cfg}));
const p=spawn(exe,['--datos',d,...(url?[url]:[])],{stdio:['ignore','ignore','pipe'],env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9391 --mute-audio'}});
const log=[];p.stderr.on('data',x=>log.push(...String(x).split('\n').filter(Boolean)));
const lista=async()=>(await fetch('http://127.0.0.1:9391/json')).json();
const con=async t=>{const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);let i=0;const q={};s.onmessage=m=>{const o=JSON.parse(m.data);q[o.id]?.(o.result)};const cdp=(method,params={})=>new Promise((r,no)=>{q[++i]=r;setTimeout(()=>no(Error('sin respuesta '+method)),15000);s.send(JSON.stringify({id:i,method,params}))});
const js=async(e,t=200,g=false)=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:g});await w(t);return r.exceptionDetails?'EXC '+r.exceptionDetails.exception?.description:r.result?.value};js.cdp=cdp;js.foto=async f=>fs.writeFileSync(f,Buffer.from((await cdp('Page.captureScreenshot',{format:'jpeg',quality:50})).data,'base64'));return js};
return{log,pid:p.pid,lista,con,web:async u=>con((await lista()).find(t=>t.type==='page'&&t.url.includes(u))),barra:async()=>con((await lista()).find(t=>t.title==='Barra')),cerrar:async()=>{spawn('taskkill',['/PID',String(p.pid)]);await w(3500);return p.exitCode}}}

// Espera a que la barra esté lista y, si se pide, a que cargue esa web.
export async function listo(a,web,s=60){for(let i=0;i<s*4;i++){try{const b=await a.barra();if(await b(`!!modo.pestanas?.length`,0)&&(!web||(await a.lista()).some(t=>t.url.includes(web))))return await w(1500),b}catch{}await w(250)}throw Error('no arranca')}
