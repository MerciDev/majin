// node pruebas/parpadeo.mjs <majin.exe> <carpeta temporal> [prefijo fotos] — nada en blanco al abrir y cambiar de página
import {abrir,w} from './cdp.mjs';import http from 'node:http';import {spawn} from 'node:child_process';import {fileURLToPath} from 'node:url';const [exe,dir,pre='pa']=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
http.createServer(async(q,r)=>{if(q.url==='/nada'){r.statusCode=204;return r.end()}const c={'/a':'#0a5','/b':'#05a','/lenta':'#a50'}[q.url];if(!c){r.statusCode=404;return r.end()}await w(q.url==='/lenta'?700:50);r.setHeader('content-type','text/html');r.write('<!doctype html><title>'+q.url.slice(1)+'</title>'+' '.repeat(2000));await w(q.url==='/lenta'?900:250);r.end(`<body style="background:${c};font-size:40px">${'<p>texto</p>'.repeat(3000)}`)}).listen(9403);
const U='http://127.0.0.1:9403';const a=await abrir(exe,dir+'/d-pp',U+'/a',{saltar_dormidas:false});
const fotos=(n,f)=>new Promise(r=>spawn('pwsh',['-NoProfile','-File',fileURLToPath(new URL('foto.ps1',import.meta.url)),'-Id',a.pid,'-Salida',`${dir}/${pre}-${f}-`],{stdio:'inherit',env:{...process.env,FOTOS:n}}).on('exit',r));
const E=`$('espera')?.classList.contains('ver')`,G=`!!document.querySelector('.p.activa.cargando')`;
try{await w(5000);const b=await a.barra();ok('la primera se enseña',await b(E)===false);
let f=fotos(34,'abrir');await w(1000);await b(`enviar('abrir',{texto:'${U}/lenta'})`,700);ok('cargando a la vista',await b(E)&&await b(G));await f;await w(800);ok('y se quita al pintar',!await b(E)&&!await b(G));
await b(`enviar('abrir',{texto:'${U}/b'})`,2000);
const ir=(n,ms)=>b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.endsWith('/${n}')).id})`,ms);
await w(1500);f=fotos(26,'cambiar');await w(1000);for(const n of['a','b','a'])await ir(n,650);await f;
await b(`enviar('dormir',{id:modo.pestanas.find(p=>p.url.endsWith('/b')).id})`,600);f=fotos(26,'despertar');await w(1000);await ir('b',1800);await f;ok('despierta y se ve',!await b(E));
f=fotos(34,'ir');await w(1000);await b(`enviar('ir',{texto:'${U.replace('127.0.0.1','localhost')}/lenta'})`,400);ok('M en la pestaña en lugar del icono',await b(`getComputedStyle(document.querySelector('.p.cargando').firstChild).display==='none'`));await f;await b(`enviar('ir',{texto:'${U}/b'})`,1500);
await b(`enviar('abrir',{texto:'${U}/lenta'})`,150);await ir('a',900);ok('irse a media carga',!await b(E));await w(1500);await ir('lenta',500);
ok('y volver',!await b(E));await b(`enviar('ir',{texto:'http://127.0.0.1:1/'})`,3500);ok('un error también se enseña',!await b(E)&&!await b(G));await b(`enviar('abrir',{texto:'http://127.0.0.1:1/'})`,4000);ok('y en pestaña nueva',!await b(E)&&!await b(G));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
