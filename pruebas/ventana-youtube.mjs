// node pruebas/ventana-youtube.mjs <majin.exe> <carpeta temporal> — pantalla completa de YouTube dentro de la ventana
import {abrir,w} from './cdp.mjs';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
const a=await abrir(exe,dir+'/d-ve','https://www.youtube.com/watch?v=aqz-KE-bpKQ');try{await w(9000);const y=await a.web('youtube.com'),b=await a.barra();
const M=`JSON.stringify([innerWidth,innerHeight,!!document.fullscreenElement])`,V='JSON.stringify([innerWidth,innerHeight,screen.width,screen.height])';
const [vw,vh,sw,sh]=JSON.parse(await b(V)),antes=JSON.parse(await y(M));await y(`document.querySelector('.ytp-fullscreen-button').click()`,2000,true);
const d=JSON.parse(await y(M)),v=JSON.parse(await b(V));ok('llena la ventana, sin bordes',d[2]&&d[0]===vw&&d[1]===vh,JSON.stringify({antes,d}));ok('y la ventana no cambia de tamaño',v[0]===vw&&v[1]===vh&&vw<sw,JSON.stringify([vw,vh,sw,sh]));
await y.foto(dir+'/ve.jpg');
await b(`enviar('completa')`,1500);const f=JSON.parse(await y(M));ok('F11 sigue llenando el monitor',f[0]===sw&&f[1]===sh,JSON.stringify(f));
await y(`document.exitFullscreen()`,2000);ok('al salir, todo como estaba',await y(M)===JSON.stringify(antes)&&await b(V)===JSON.stringify([vw,vh,sw,sh]),await y(M));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
