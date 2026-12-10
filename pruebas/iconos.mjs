// node pruebas/iconos.mjs <majin.exe> <carpeta temporal> — iconos al abrir, al reabrir y sin icono
import {abrir,w} from './cdp.mjs';import http from 'node:http';import fs from 'node:fs';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
http.createServer((q,r)=>{if(q.url!=='/'){r.statusCode=404;return r.end()}r.setHeader('content-type','text/html');r.end('<title>Sin icono</title>hola')}).listen(9402);
const us=['https://es.wikipedia.org/wiki/Madrid','https://github.com/','https://developer.mozilla.org/es/','https://elpais.com/','https://www.marca.com/','https://www.google.com/','https://www.reddit.com/','https://www.amazon.es/','https://www.twitch.tv/','http://127.0.0.1:9402/'];
const L=`JSON.stringify(modo.pestanas.filter(p=>p.url).map(p=>{const i=filas.get(p.id).firstChild;return [p.url.slice(0,32),i.localName==='img'&&i.naturalWidth?i.src.length:i.textContent,p.viva]}))`;
const foto=async(b,f)=>b.foto(f);
let a=await abrir(exe,dir+'/d-ic','',{max_vivas:3});try{await w(5000);let b=await a.barra();
for(const u of us)await b(`enviar('abrir',{texto:'${u}'})`,4500);await w(2500);const l=JSON.parse(await b(L));for(const x of l)console.log('    ',x.join('  '));
ok('cada web con su icono',l.slice(0,9).every(x=>x[1]>50)&&new Set(l.slice(0,9).map(x=>x[1])).size>7);ok('sin icono, la inicial',l[9][1]==='1',l[9][1]);
await a.cerrar();a=await abrir(exe,dir+'/d-ic','',null,true);await w(5000);b=await a.barra();const m=JSON.parse(await b(L));ok('al reabrir, dormidas y con icono',m.slice(0,9).every((x,i)=>x[1]===l[i][1]),'vivas '+m.filter(x=>x[2]).length);
await b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.includes('github')).id})`,4000);await b(`enviar('ir',{texto:'http://127.0.0.1:9402/'})`,3500);ok('al ir a otra web no arrastra el anterior',JSON.parse(await b(L)).filter(x=>x[0].includes('9402')).every(x=>x[1]==='1'));
await b(`enviar('ajustes')`,1200);await b.foto(dir+'/ic.jpg');
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
