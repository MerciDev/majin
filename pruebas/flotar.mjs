// node pruebas/flotar.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha
import {abrir,w,listo} from './cdp.mjs';
const [exe,dir]=process.argv.slice(2);let mal=0;const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
const a=await abrir(exe,dir+'/d-fl','http://localhost:8123/video');
try{const b=await listo(a,'8123/video'),web=await a.web('8123/video');
const menu=()=>b(`principal.showPopover();principal.querySelector('[data-orden=flotar]').click();1`,2500);
await menu();ok('flota sin sonido',await web(`!!document.pictureInPictureElement`));await b.foto(dir+'/fl1.jpg');
await menu();ok('vuelve',!await web(`!!document.pictureInPictureElement`));
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: imagen en imagen');process.exit(mal?1:0);
