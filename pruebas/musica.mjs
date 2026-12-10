// node pruebas/musica.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha
import {abrir,w,listo} from './cdp.mjs';
const [exe,dir]=process.argv.slice(2);let mal=0;const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
const a=await abrir(exe,dir+'/d-mu','http://localhost:8123/a',{musica:'ytmusic'});
const web=async()=>(await a.lista()).find(t=>t.type==='page'&&t.url.includes('music.youtube.com'));
try{const b=await listo(a,'8123/a');
await b(`enviar('musica');1`,8000);
ok('abre su web',!!await web());ok('abierta',await b(`modo.musica.abierta`));
ok('fuera de las pestañas',!await b(`modo.pestanas.some(p=>p.url.includes('music.youtube'))`));
ok('en el menú',await b(`principal.querySelector('[data-orden=musica] span').textContent`)==='Cerrar YouTube Music');
await b(`enviar('musica');1`,1500);ok('se cierra',!await b(`modo.musica.abierta`));ok('y sigue viva',!!await web());
// La pestaña de siempre vuelve delante y la música queda detrás.
await b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.endsWith('/a')).id});1`,800);ok('la pestaña sigue',!await b(`modo.musica.abierta`));
await b(`enviar('ajuste',{valores:{musica:'soundcloud'}});1`,6000);
ok('cambia de servicio',(await a.lista()).some(t=>t.url.includes('soundcloud.com')),JSON.stringify((await a.lista()).map(t=>t.url)));
// Spotify necesita Widevine; se apunta si el motor lo trae.
const p=await a.web('8123/a');
console.log('widevine',await p(`navigator.requestMediaKeySystemAccess('com.widevine.alpha',[{initDataTypes:['cenc'],audioCapabilities:[{contentType:'audio/mp4;codecs="mp4a.40.2"'}]}]).then(()=>'si',e=>'no '+e.name)`));
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: musica');process.exit(mal?1:0);
