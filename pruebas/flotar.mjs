// node pruebas/flotar.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha
import {abrir,w} from './cdp.mjs';
const [exe,dir]=process.argv.slice(2);let mal=0;const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
const a=await abrir(exe,dir+'/d-fl','http://localhost:8123/video');await w(12000);
try{const b=await a.barra(),web=await a.web('8123/video');
ok('sale el botón',await b(`!mando.flotar.hidden&&!$('medio').hidden`),JSON.stringify(await b('modo.medio')));
await b(`mando.flotar.click();1`,2500);ok('flota',await web(`!!document.pictureInPictureElement`));ok('se marca',await b(`mando.flotar.ariaPressed`)==='true');await b.foto(dir+'/fl1.jpg');
await b(`mando.flotar.click();1`,2000);ok('vuelve',!await web(`!!document.pictureInPictureElement`));
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: imagen en imagen');process.exit(mal?1:0);
