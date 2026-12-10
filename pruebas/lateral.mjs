// node pruebas/lateral.mjs <majin.exe> <carpeta temporal> — los menús no sacan el panel lateral oculto
import {abrir,w} from './cdp.mjs';import http from 'node:http';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
http.createServer((q,r)=>{r.setHeader('content-type','text/html');r.end('<title>'+q.url+'</title><body style="background:#0a5">'+q.url)}).listen(9407);const U='http://127.0.0.1:9407';
const a=await abrir(exe,dir+'/d-la','',{arriba:true,ocultar:true,derecha:true});
try{await w(4500);const b=await a.barra();await b(`enviar('abrir',{texto:'${U}/a'})`,1800);await b(`enviar('ir',{texto:'${U}/b'})`,1800);
await b(`window.V=0;{const f=pintar;pintar=window.pintar=e=>{if(e.visible)V++;return f(e)}}`);
const borde=si=>b(`dispatchEvent(new MouseEvent('mousemove',{clientX:${si?'innerWidth-3':'400'},clientY:300,bubbles:true}))`,900);
ok('empieza oculto',await b(`!modo.visible`));
for(const [n,id,m] of[['tres puntos','puntos','principal'],['extensiones','abrir-sitio','sitio'],['ruta','ruta','recorrido']]){await b(`V=0;$('${id}').click()`,900,true);ok(n+' no lo saca',await b(`$('${m}').matches(':popover-open')&&!modo.visible&&!V`));await b(`$('${m}').hidePopover()`,500)}
await b(`V=0;enviar('ajustes')`,1200);ok('Ajustes no lo saca',await b(`!modo.visible&&!V`));
await b(`enviar('abrir',{texto:'${U}/c'})`,1800);await b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.endsWith('/b')).id})`,900);ok('abrir y cambiar de pestaña tampoco',await b(`!modo.visible&&!V`));
await b(`V=0;enviar('dormir',{id:modo.pestanas.find(p=>p.url.endsWith('/c')).id})`,500);await b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.endsWith('/c')).id})`,1500);ok('ni despertar una dormida',await b(`!modo.visible&&!V`));await b(`enviar('nueva')`,900);ok('ni una pestaña nueva',await b(`!modo.visible&&!V`));await b(`$('buscador').matches(':popover-open')&&$('buscador').hidePopover()`,400);
await b(`enviar('ajustes')`,900);await b.foto(dir+'/la1.jpg');const ancho=`$('pagina').getBoundingClientRect().right`;const f=await b(ancho);await borde(true);await b.foto(dir+'/la2.jpg');ok('en Ajustes asoma sin taparlos',await b(`modo.visible&&$('pagina').getBoundingClientRect().right<=$('panel').getBoundingClientRect().left`)&&f>1200);await borde(false);await b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.endsWith('/b')).id})`,900);
await borde(true);ok('el ratón en el borde sí',await b(`modo.visible`));
await b(`$('limite').click()`,500,true);await borde(false);ok('su propio menú lo mantiene',await b(`modo.visible&&$('limites').matches(':popover-open')`));await b(`$('limites').hidePopover()`,1000);ok('y al cerrarlo se esconde',await b(`!modo.visible`));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
