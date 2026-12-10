// node pruebas/descargas.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha
import {abrir,w} from './cdp.mjs';import fs from 'node:fs';import os from 'node:os';import {createHash} from 'node:crypto';
const [exe,dir]=process.argv.slice(2),d=dir+'/d-ba',bajadas=os.homedir()+'/Downloads/';let mal=0;
const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
const hasta=async(f,s=40)=>{for(let i=0;i<s*4;i++){if(await f())return true;await w(250)}return false};
const huella=f=>createHash('sha256').update(fs.readFileSync(f)).digest('hex'),buena=createHash('sha256').update(Buffer.alloc(12e6,Buffer.from(Array.from({length:251},(_,i)=>i)))).digest('hex');
let a=await abrir(exe,d,null);await w(14000);let b=await a.barra();
const lista=()=>b('listaBajadas'),pulsa=(n,i=0)=>b(`$('lista-bajadas').children[${i}].querySelector('[aria-label="${n}"]').click()`,900),seVe=()=>b(`getComputedStyle(verBajadas).visibility==='visible'`);
try{
await b(`enviar('abrir',{texto:'http://localhost:8123/a'});1`,3500);
console.log('    pestañas',JSON.stringify(await b(`modo.pestanas.map(p=>p.url)`)));
ok('escondido sin descargas',!await seVe());
const blancas=(await a.lista()).filter(t=>t.type==='page'&&t.url==='about:blank').length;const web=async()=>a.web('localhost:8123/a');const baja=async()=>(await web())(`const e=document.createElement('a');e.href='http://descargas.test:8123/grande';document.body.append(e);e.click();1`,2500,true);
await baja();let l=await lista();ok('empieza',l.length===1&&l[0].estado==='baja'&&l[0].total===12e6&&l[0].hechos>0&&l[0].ritmo>0,JSON.stringify(l));ok('aparece el botón',await seVe());
await b.foto(dir+'/ba1.jpg');await b(`abrirDescargas()`,900);await b.foto(dir+'/ba2.jpg');ok('detalle',/de 12 MB · .*\/s · /.test(await b(`$('lista-bajadas').querySelector('small').textContent`)),await b(`$('lista-bajadas').querySelector('small').textContent`));
await pulsa('Pausar');const h=(await lista())[0];await w(2000);l=await lista();ok('pausa',l[0].estado==='pausa'&&l[0].hechos===h.hechos,JSON.stringify(l[0]));
await pulsa('Seguir');ok('sigue',(await lista())[0].estado==='baja');
await b(`bajadas.hidePopover()`);const u=await b(`modo.pestanas.find(p=>p.url.endsWith('/a')).id`);await b(`enviar('abrir',{texto:'http://localhost:8123/b'});1`,1200);await b(`enviar('cerrar',{id:${u}});1`,1200);
ok('pestaña cerrada',!await b(`modo.pestanas.some(p=>p.url.endsWith('/a'))`));
ok('acaba sin su pestaña',await hasta(async()=>(await lista())[0].estado==='lista'),JSON.stringify((await lista())[0]));
const f=bajadas+(await lista())[0].nombre;ok('archivo entero',huella(f)===buena);ok('marcado como de internet',fs.existsSync(f+':Zone.Identifier'));
await w(800);ok('sin páginas escondidas',(await a.lista()).filter(t=>t.type==='page'&&t.url==='about:blank').length===blancas,JSON.stringify((await a.lista()).map(t=>t.url.slice(0,40))));
ok('avisa al acabar',await b(`verBajadas.classList.contains('hecha')`));await b(`abrirDescargas()`,700);await b.foto(dir+'/ba3.jpg');await b(`bajadas.hidePopover()`,700);ok('vuelve a esconderse',!await seVe());
await b(`enviar('abrir',{texto:'http://localhost:8123/a'});1`,3000);await baja();const otra=bajadas+(await lista())[0].nombre;
await b(`abrirDescargas()`,700);await pulsa('Cancelar');ok('cancela',(await lista())[0].estado==='cancelada'&&!fs.existsSync(otra),JSON.stringify((await lista())[0]));
const n=await b(`modo.pestanas.length`);await pulsa('Reintentar');await w(2500);l=await lista();ok('reintenta',l.length===2&&l[0].estado==='baja'&&l[0].hechos>0&&await b(`modo.pestanas.length`)===n,JSON.stringify(l.map(d=>d.estado)));
console.log('    al cerrar',await a.cerrar());await w(2000);
a=await abrir(exe,d,null,null,true);await w(9000);b=await a.barra();await b(`abrirDescargas()`,900);l=await lista();
ok('recuerda la lista',l.map(d=>d.estado).join()==='fallo,lista',JSON.stringify(l.map(d=>d.estado)));await b.foto(dir+'/ba4.jpg');
await pulsa('Reintentar');await w(2500);ok('reintenta tras reabrir',(await lista())[0].estado==='baja');
ok('y acaba',await hasta(async()=>(await lista())[0].estado==='lista')&&huella(bajadas+(await lista())[0].nombre)===buena);
await b(`$('limpiar-bajadas').click()`,900);ok('limpia sin borrar archivos',(await lista()).length===0&&fs.existsSync(f));
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: descargas');process.exit(mal?1:0);
