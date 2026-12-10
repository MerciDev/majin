// node pruebas/huecos.mjs <majin.exe> <carpeta temporal> <majin anterior> — perfil existente y webs sin anuncios
import {abrir,w} from './cdp.mjs';const [exe,dir,viejo]=process.argv.slice(2);const d=dir+'/d-hp';
const C=`JSON.stringify({cerradas:[...document.querySelectorAll('[style*="display: none !important"]')].length,cuales:[...document.querySelectorAll('[style*="display: none !important"]')].slice(0,4).map(e=>e.cloneNode().outerHTML.slice(0,110)),alto:document.documentElement.scrollHeight})`;
let a=await abrir(viejo,d,'https://www.eldiario.es/');await w(9000);console.log('anterior',await(await a.web('eldiario'))(C));await a.cerrar();
a=await abrir(exe,d,'https://www.eldiario.es/',null,true);try{await w(11000);console.log('nuevo, mismo perfil',await(await a.web('eldiario'))(C));const b=await a.barra();
for(const u of['https://es.wikipedia.org/wiki/Madrid','https://github.com/rust-lang/rust','https://www.amazon.es/','https://www.reddit.com/r/rust/','https://developer.mozilla.org/es/docs/Web/CSS']){await b(`enviar('ir',{texto:'${u}'})`,7000);console.log(u,await(await a.web(new URL(u).hostname))(C))}
}catch(e){console.log(e)}console.log(await a.cerrar());process.exit(0);
