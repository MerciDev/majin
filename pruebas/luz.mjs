// node pruebas/luz.mjs <majin.exe> <carpeta temporal> — desenfoque de la luz ambiental de YouTube
import {abrir,w} from './cdp.mjs';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
const a=await abrir(exe,dir+'/d-lu','https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=60',{yt_luz:true,yt_luz_fuerza:70,ocultar:true,arriba:true});
try{await w(15000);const b=await a.barra(),y=await a.web('youtube.com/watch');ok('reproduce',await y(`(()=>{const v=document.querySelector('#movie_player video');window.V=v;return !v.paused&&v.readyState>1})()`));
const C=`document.getElementById('majin-luz')`;
// Alfa media en el borde exterior, junto al vídeo y cambio entre píxeles vecinos (detalle)
const M=`(()=>{const c=${C},x=c.getContext('2d'),g=c.width/96,d=x.getImageData(0,0,c.width,c.height).data,al=(i,j)=>d[(Math.round(j*g)*c.width+Math.round(i*g))*4+3];return JSON.stringify({ancho:c.width,borde:al(0,34),cerca:al(13,34),medio:al(8,34)})})()`;
const R={};for(const n of[100,50,0]){await b(`poner({yt_luz_blur:${n}})`,1500);R[n]=JSON.parse(await y(M));console.log(n,JSON.stringify(R[n]));await y.foto(`${dir}/luz-${n}.jpg`)}
ok('menos desenfoque, más presencia',R[0].medio>R[50].medio&&R[50].medio>R[100].medio);ok('y más detalle',R[0].ancho>R[50].ancho&&R[50].ancho>R[100].ancho);ok('sin borde marcado',Object.values(R).every(r=>r.borde<20));
const t=`(async()=>{const q=()=>V.getVideoPlaybackQuality(),a=q(),t=performance.now();let n=0,m=0,u=t;await new Promise(r=>{const f=z=>{n++;m=Math.max(m,z-u);u=z;z-t>4000?r():requestAnimationFrame(f)};requestAnimationFrame(f)});const c=q();return JSON.stringify({fps:Math.round(n/4),peor:Math.round(m),perdidos:c.droppedVideoFrames-a.droppedVideoFrames,de:c.totalVideoFrames-a.totalVideoFrames})})()`;
console.log('a 0',await y(t));await b(`poner({yt_luz_blur:100})`,800);console.log('a 100',await y(t));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
