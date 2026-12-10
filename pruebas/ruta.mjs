// node pruebas/ruta.mjs <majin.exe> <carpeta temporal> — ruta seguida en una pestaña
import {abrir,w} from './cdp.mjs';import http from 'node:http';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
const T={'/':'Portada','/deportes':'Deportes','/deportes/futbol':'Fútbol','/gol':'El gol del año en la última jornada de liga'};http.createServer((q,r)=>{if(!T[q.url]){r.statusCode=404;return r.end()}r.setHeader('content-type','text/html; charset=utf-8');r.end(`<title>${T[q.url]} - Diario</title>${q.url}`)}).listen(9405);
const U='http://127.0.0.1:9405';let a=await abrir(exe,dir+'/d-ru','',{});const R=`JSON.stringify([modo.ruta.pasos.map(p=>corto(p)),modo.ruta.actual])`;
try{await w(4500);let b=await a.barra();await b(`enviar('abrir',{texto:'${U}/'})`,2000);
const pag=async(e,u)=>{const y=await a.web(u);await y(e,1300)};
await pag(`location.href='/deportes'`,'9405');await pag(`location.href='/deportes/futbol'`,'9405');await pag(`location.href='/gol'`,'9405');
let r=await b(R);ok('sigue los pasos',r===JSON.stringify([['Portada','Deportes','Fútbol',T['/gol']],3]),r);
await b(`$('ruta').click()`,600);await b.foto(dir+'/ru.jpg');await b(`recorrido.children[1].click()`,1500);r=await b(R);ok('salta a un paso y conserva los demás',r.endsWith(',1]')&&r.includes('gol')&&await b(`urlActiva.endsWith('/deportes')`),r);
await b(`$('ruta').click()`,600);await b(`recorrido.children[3].click()`,1500);ok('y hacia delante',(await b(R)).endsWith(',3]'));
await pag(`history.pushState({},'','/gol?foto=2');document.title='Foto 2 - Diario'`,'9405');ok('también sin recargar (tipo YouTube)',(await b(R)).includes('Foto 2'));
await b(`enviar('ajustes')`,700);const id=await b(`modo.pestanas.find(p=>p.url.includes('9405')).id`);await b(`enviar('dormir',{id:${id}})`,500);await b(`enviar('activar',{id:${id}})`,2000);r=await b(R);ok('se conserva al dormir',JSON.parse(r)[0].length===5&&JSON.parse(r)[1]===4,r);
await a.cerrar();a=await abrir(exe,dir+'/d-ru','',null,true);await w(5000);b=await a.barra();r=await b(R);ok('y al reabrir Majin',JSON.parse(r)[0].length===5,r);
await b(`$('ruta').click()`,500);await b(`recorrido.children[0].click()`,1500);ok('volver a un paso de antes',await b(`urlActiva`)===U+'/',await b(R));
await b(`poner({ver_ruta:false})`,400);ok('se puede ocultar',await b(`$('ruta').hidden`));await b(`poner({ver_ruta:true})`,300);
await b(`enviar('olvidar_visita')`,400);ok('borrar el historial borra lo guardado',!(await b(R)).includes('Foto'),await b(R));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
