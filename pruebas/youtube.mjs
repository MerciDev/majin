// node pruebas/youtube.mjs <majin.exe> <carpeta temporal>
import {spawn} from 'node:child_process';import fs from 'node:fs';
const [exe,dir]=process.argv.slice(2);const w=ms=>new Promise(r=>setTimeout(r,ms));const d=dir+'/d-yt';fs.rmSync(d,{recursive:true,force:true});fs.mkdirSync(d);fs.writeFileSync(d+'/config.json','{"yt_calidad":"large","yt_pausa_s":5}');
const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);const lista=async()=>(await fetch('http://127.0.0.1:9391/json')).json();
const con=async t=>{const s=new WebSocket(t.webSocketDebuggerUrl);await new Promise(r=>s.onopen=r);let i=0;const q={};s.onmessage=m=>{const o=JSON.parse(m.data);q[o.id]?.(o.result)};const cdp=(method,params={})=>new Promise((r,no)=>{q[++i]=r;setTimeout(()=>no(Error('sin respuesta')),15000);s.send(JSON.stringify({id:i,method,params}))});
const js=async(e,t=300,g=false)=>{const r=await cdp('Runtime.evaluate',{expression:e,returnByValue:true,awaitPromise:true,userGesture:g});if(r.exceptionDetails)console.log('EXC',r.exceptionDetails.exception?.description);await w(t);return r.result?.value};js.foto=async f=>fs.writeFileSync(f,Buffer.from((await cdp('Page.captureScreenshot',{format:'jpeg',quality:55})).data,'base64'));return js};
const V='aqz-KE-bpKQ',P=`document.getElementById('movie_player')`;
const p=spawn(exe,['--datos',d,'https://www.youtube.com/watch?v='+V],{stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=9391 --mute-audio'}});
try{await w(13000);const yt=async()=>con((await lista()).find(t=>t.url.includes('youtube.com/watch')));
const b=await con((await lista()).find(t=>t.title==='Barra'));let y=await yt();
const est=async()=>JSON.parse(await y(`(()=>{const p=${P},v=document.querySelector('#movie_player video');return JSON.stringify({oculta:document.hidden,estado:p.getPlayerState(),t:+v.currentTime.toFixed(1),q:p.getPlaybackQuality(),pref:p.getPreferredQuality(),alto:v.videoHeight,fr:v.getVideoPlaybackQuality().totalVideoFrames,ls:(localStorage['yt-player-quality']||'').match(/quality\\\\":(\\d+)/)?.[1]??null})})()`,0));
const ve=s=>y(`[...document.querySelectorAll('${s}')].some(e=>e.checkVisibility())`,0);const minis=()=>y(`performance.getEntriesByType('resource').filter(r=>/i\\.ytimg\\.com\\/(vi|an_vi)/.test(r.name)).length`,0);
ok('página normal, sin pantalla completa',await y(`location.pathname==='/watch'&&!document.fullscreenElement&&!!document.querySelector('ytd-masthead')?.checkVisibility()`));
let e=await est();ok('se reproduce sola',e.estado===1,JSON.stringify(e));
ok('sin descripción, comentarios ni sugerencias',!await ve('ytd-watch-metadata #description')&&!await ve('ytd-comments')&&!await ve('ytd-watch-flexy #related'));
console.log('     comentarios cargados:',await y(`document.querySelectorAll('ytd-comment-thread-renderer').length`),'· miniaturas pedidas:',await minis(),'· RAM',await b('modo.ram'));
ok('sin barra horizontal',await y('document.documentElement.scrollWidth<=document.documentElement.clientWidth'));await y.foto(dir+'/yt1.jpg');
for(const[k,s]of[['descripcion','ytd-watch-metadata #description'],['sugerencias','ytd-watch-flexy #related'],['comentarios','ytd-comments']]){await y(`document.querySelector('[data-parte=${k}]').click()`,1500);ok('botón '+k,await ve(s))}
await y(`document.querySelector('ytd-comments').scrollIntoView()`,4000);console.log('     comentarios cargados:',await y(`document.querySelectorAll('ytd-comment-thread-renderer').length`),'· miniaturas pedidas:',await minis(),'· RAM',await b('modo.ram'));
await y('scrollTo(0,0)',500);await y.foto(dir+'/yt2.jpg');
await y(`${P}.setPlaybackQualityRange('hd1080','hd1080')`,4000);const antes=await est();ok('1080p a la vista',antes.alto===1080,JSON.stringify(antes));
await b(`enviar('ajustes')`,1500);const f0=await est();await w(1000);const f1=await est();console.log('     fotogramas de fondo en 1 s:',f1.fr-f0.fr,'oculta',f1.oculta);
await w(5000);const f=await est();await w(2000);const f2=await est();ok('de fondo suena con la imagen al mínimo',f.oculta&&f.q==='tiny'&&f2.t>f.t&&f2.estado===1,JSON.stringify(f2)+' fotogramas/2 s '+(f2.fr-f.fr));ok('tu calidad guardada no cambia',f.ls===antes.ls);
await b(`enviar('activar',{id:modo.pestanas[0].id})`,1500);const v=await est();ok('al volver, igual que estaba',v.alto===1080&&v.pref==='hd1080'&&v.estado===1&&v.t>f2.t&&await ve('ytd-comments')&&v.ls===antes.ls,JSON.stringify(v));
await y(`${P}.setPlaybackQualityRange('auto','auto')`,3000);await b(`enviar('ajustes')`,6000);const a=await est();await b(`enviar('activar',{id:modo.pestanas[0].id})`,11000);const a2=await est();ok('en automática vuelve a automática',a.q==='tiny'&&a2.pref==='auto'&&a2.alto>=360,JSON.stringify(a2));
await y(`${P}.pauseVideo()`,1000);const z=await est();await b(`enviar('ajustes')`,12000);ok('en pausa se duerme',!(await lista()).some(t=>t.url.includes('youtube.com/watch')));
await b(`enviar('activar',{id:modo.pestanas[0].id})`,10000);y=await yt();const n0=await est();await w(1500);ok('despierta en pausa',n0.estado!==1&&(await est()).t===n0.t,JSON.stringify(n0));await y(`${P}.playVideo()`,2500,true);const n=await est();ok('y sigue en su segundo',n.estado===1&&Math.abs(n.t-z.t)<5,JSON.stringify([z.t,n]));
await b(`enviar('ir',{texto:'https://www.youtube.com/watch?v=jNQXAC9IVRw'})`,9000);const o=await est();ok('otro vídeo en la misma pestaña se reproduce',[1,0].includes(o.estado)&&!await ve('ytd-comments'),JSON.stringify(o));
}catch(e){console.log('ERROR',e)}spawn('taskkill',['/PID',String(p.pid)]);await w(3500);console.log('salida',p.exitCode);process.exit(0);
