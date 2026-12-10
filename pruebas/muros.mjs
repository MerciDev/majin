// node pruebas/muros.mjs <majin.exe> <carpeta temporal> — aviso de eldiario.es y anuncios de YouTube
import {abrir,w} from './cdp.mjs';const [exe,dir]=process.argv.slice(2);
let a=await abrir(exe,dir+'/d-ed','https://www.eldiario.es/');
const ver=`JSON.stringify({aviso:!!document.querySelector('#didomi-popup')?.checkVisibility(),consent:window.Didomi?.getUserStatus?.().purposes?.consent?.enabled?.length,euconsent:document.cookie.includes('euconsent'),y:(scrollTo(0,900),scrollY),titulares:[...document.querySelectorAll('h2')].filter(e=>e.checkVisibility()).length})`;
try{await w(12000);let y=await a.web('eldiario.es');console.log('portada',await y(ver,800));await y.foto(dir+'/ed.jpg');
const u=await y(`[...document.querySelectorAll('h2 a')].map(a=>a.href).find(h=>/eldiario\\.es\\/.*_1_\\d+\\.html/.test(h))`);await y(`location.href=${JSON.stringify(u)}`,10000);y=await a.web('eldiario.es');console.log('artículo',await y(ver));
const b=await a.barra();
for(const[v,n]of[['kJQP7kiw5Fk','a'],['JGwWNGJdvx8','b']]){await b(`enviar('ir',{texto:'https://www.youtube.com/watch?v=${v}'})`,9000);y=await a.web('youtube.com/watch');
console.log('YT',v,await y(`(async()=>{const h=await(await fetch(location.href)).text();return JSON.stringify({enHTML:(h.match(/"adPlacements"|"adSlots"|"playerAds"/g)||[]),enPagina:Object.keys(ytInitialPlayerResponse||{}).filter(k=>/^(ad|playerAds)/.test(k)),anuncio:movie_player.classList.contains('ad-showing'),estado:movie_player.getPlayerState(),t:movie_player.getCurrentTime(),aviso:!!document.querySelector('ytd-enforcement-message-view-model')})})()`));}
await y(`document.querySelector('[data-parte=sugerencias]').click()`,2500);await y(`document.querySelector('#related a[href*="/watch?v="]').click()`,8000,true);console.log('siguiente sin recargar',await y(`JSON.stringify({u:location.search,anuncio:movie_player.classList.contains('ad-showing'),claves:Object.keys(movie_player.getPlayerResponse()).filter(k=>/^(ad|playerAds)/.test(k)),estado:movie_player.getPlayerState(),t:movie_player.getCurrentTime()})`));
}catch(e){console.log(e)}console.log(await a.cerrar());process.exit(0);
