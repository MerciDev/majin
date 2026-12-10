// node pruebas/alternar-bloqueo.mjs <majin.exe> <carpeta temporal> — cambiar el bloqueador en una web no afecta a las demás
import {abrir,w} from './cdp.mjs';import fs from 'node:fs';import http from 'node:http';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v===true?'OK  ':'MAL ',n,x);
http.createServer((q,r)=>{r.setHeader('content-type','text/html');r.end(`<title>${q.url}</title><div id=AD_300 style="height:50px">x</div><p>hola`)}).listen(9413);
const A='http://127.0.0.1:9413/a',B='http://localhost:9413/b';const a=await abrir(exe,dir+'/d-al','',{saltar_dormidas:false,sin_bloqueo:['youtube.com']});
try{await w(6500);const b=await a.barra();await b(`enviar('abrir',{texto:'${B}'})`,2500);await b(`enviar('abrir',{texto:'${A}'})`,2500);const pa=await a.web('/a'),pb=await a.web('/b');
const red=`fetch('https://www.google-analytics.com/analytics.js?'+Math.random(),{mode:'no-cors'}).then(()=>'PASA',()=>'bloq')`,cos=`getComputedStyle(AD_300).display`;
ok('de entrada bloquea',await pb(red)==='bloq'&&await pb(cos)==='none',await pb(red)+' '+await pb(cos));
await pb(`window.H=[];window.T0=performance.now();(async()=>{for(;;){const t=Math.round(performance.now()-T0);H.push([t,await ${red},${cos}]);await new Promise(r=>setTimeout(r,60))}})()&&0`,300);
for(const n of['quitar','poner']){await pb(`H.length=0;T0=performance.now()`,0);await b(`enviar('bloqueo')`,5000);const h=JSON.parse(await pb(`JSON.stringify(H)`));const mal=h.filter(x=>x[1]!=='bloq'||x[2]!=='none');ok(n+' en otra web: esta sigue bloqueando',!mal.length,mal.length?`${mal.length}/${h.length} fallos, de ${mal[0]} a ${mal.at(-1)}`:'');
const p=await a.web('/a');const r=[await p(red),await p(cos)].join();ok('y en la suya cambia',r===(n==='quitar'?'PASA,block':'bloq,none'),r)}
await pb('location.reload()',2500);const q=await a.web('/b');ok('recargada, bien',await q(red)==='bloq'&&await q(cos)==='none');
for(let i=0;i<4;i++)await b(`enviar('bloqueo')`,120);await w(6000);let p=await a.web('/a');ok('cuatro cambios seguidos acaban bien',[await p(red),await p(cos)].join()==='bloq,none',[await p(red),await p(cos)].join()+' '+await b('JSON.stringify(modo.cfg.sin_bloqueo)'));
for(let i=0;i<3;i++)await b(`enviar('bloqueo')`,120);await w(6000);p=await a.web('/a');ok('y tres',[await p(red),await p(cos)].join()==='PASA,block',[await p(red),await p(cos)].join());
await b(`poner({bloqueo:false})`,4000);const gen=async()=>{const z=await a.web('/b');await z('location.reload()',2500);return (await a.web('/b'))(red)};ok('apagado general sin reiniciar',await gen()==='PASA');await b(`poner({bloqueo:true})`,4000);ok('encendido general',await gen()==='bloq');const marca=fs.readFileSync(dir+'/d-al/perfil/bloqueo.txt','utf8');ok('lo instalado es lo apuntado',marca.endsWith('youtube.com 127.0.0.1'),marca);
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
