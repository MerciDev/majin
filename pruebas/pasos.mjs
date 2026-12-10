// node pruebas/pasos.mjs <majin.exe> <carpeta temporal> — animación al cambiar de pestaña y de espacio
import {abrir,w} from './cdp.mjs';import {spawn} from 'node:child_process';import {fileURLToPath} from 'node:url';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
const a=await abrir(exe,dir+'/d-pa','https://es.wikipedia.org/wiki/Madrid');
const medir=n=>{const l=a.log.splice(0).filter(x=>x.startsWith('F ')).map(x=>+x.split(' ')[1]);const g=l.slice(1).map((x,i)=>x-l[i]).filter(x=>x>0);console.log('    ',n,'fotogramas',l.length,g.length?'medio '+(g.reduce((a,b)=>a+b)/g.length).toFixed(1)+' ms, peor '+Math.max(...g).toFixed(1):'')};
const fotos=(n,f)=>new Promise(r=>spawn('pwsh',['-NoProfile','-File',fileURLToPath(new URL('foto.ps1',import.meta.url)),'-Id',a.pid,'-Salida',dir+'/'+f],{stdio:'inherit',env:{...process.env,FOTOS:n}}).on('exit',r));
try{await w(6000);const b=await a.barra();await b(`enviar('abrir',{texto:'https://example.com/'})`,3500);medir('crear pestaña');const V=async u=>(await a.web(u))('document.hidden');
const ir=n=>b(`enviar('activar',{id:modo.pestanas[${n}].id})`,700);
for(const n of[0,1,0,1]){await ir(n);medir('pestaña '+n)}
ok('la anterior se esconde al acabar',await V('wikipedia')&&!await V('example'));
for(let i=0;i<6;i++)await b(`enviar('activar',{id:modo.pestanas[${i%2}].id})`,60);await w(700);medir('seis cambios seguidos');ok('y queda bien tras cambios rápidos',await V('wikipedia')&&!await V('example')&&await b(`!$('realce')&&!document.querySelector('.llega')`));
await b(`enviar('ajustes')`,700);medir('a Ajustes');ok('Ajustes a la vista',await V('example')&&await b(`!$('pagina').hidden`));await ir(0);medir('desde Ajustes');
await b(`enviar('espacio',{que:'nuevo'})`,1200);console.log('     espacios',await b('modo.espacios.length'));await b(`poner({tema:{...modo.cfg.tema,puntos:[[.2,.3]]}})`,300);await b(`buscador.hidePopover?.();enviar('abrir',{texto:'https://example.org/'})`,3500);a.log.length=0;
const esp=n=>b(`enviar('espacio',{que:'ir',id:modo.espacios[${n}].id})`,900);await esp(0);medir('espacio 0');await esp(1);medir('espacio 1');ok('sin restos',await b(`!document.querySelector('.saliente,#fondo-anterior,#realce')`));
await b(`poner({animacion_ms:1000})`,400);let f=fotos(14,'pe');await w(1100);await esp(0);await f;await w(800);f=fotos(14,'pt');await w(1100);await ir(1);await f;
await b(`poner({animacion_ms:0})`,400);await ir(0);ok('sin animación también cambia',!await V('wikipedia')&&await V('example.com'));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
