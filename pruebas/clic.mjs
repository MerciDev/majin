// node pruebas/clic.mjs <majin.exe> <carpeta temporal> — carga desde el clic en un enlace y ruta con la dirección arriba
import {abrir,w} from './cdp.mjs';import http from 'node:http';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
http.createServer(async(q,r)=>{const u=q.url;if(u==='/nada'){await w(600);r.statusCode=204;return r.end()}if(u==='/favicon.ico'){r.statusCode=404;return r.end()}if(u==='/lenta')await w(1500);if(u==='/media')await w(250);r.setHeader('content-type','text/html; charset=utf-8');
if(u==='/salto')return r.end(`<title>salto</title><script>location.replace('http://127.0.0.1:9406/lenta')</script>`);r.end(`<title>${u==='/'?'Resultados':u.slice(1)}</title><body style="background:#0a5">${u}`)}).listen(9406);
const A='http://localhost:9406',B='http://127.0.0.1:9406';const a=await abrir(exe,dir+'/d-cl','',{arriba:true,ocultar:true,derecha:true,saltar_dormidas:false});
try{await w(4500);const b=await a.barra();
await b(`window.T=[];new MutationObserver(()=>{const v=$('espera').classList.contains('ver');if(v!==T.at(-1)?.[0])T.push([v,Math.round(performance.now())])}).observe($('espera'),{attributes:true})`);
const clic=async(d,ms)=>{await b(`enviar('ir',{texto:'${A}/'})`,1800);await b(`T.length=0;window.T0=performance.now()`,0);const p=await a.web('localhost:9406');await p(`const e=document.createElement('a');e.href='${d}';document.body.append(e);e.click()`,ms,true);return JSON.parse(await b(`JSON.stringify(T.map(([v,t])=>[v,Math.round(t-T0)]))`,0))};
await b(`enviar('abrir',{texto:'${A}/'})`,2000);
let t=await clic(B+'/lenta',3000);ok('sale desde el clic, sin esperar a la web',t.length===2&&t[0][0]&&t[0][1]<350&&t[1][1]>1400,JSON.stringify(t));
ok('ruta a la vista con el panel oculto',await b(`(()=>{const r=tira.getBoundingClientRect(),s=getComputedStyle(tira);return modo.visible===false&&tira.checkVisibility({opacityProperty:true,visibilityProperty:true})&&r.bottom<=48&&r.width>60&&document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.closest('#ruta')===tira})()`),await b(`tira.innerText.replace(/\\n/g,' > ')+' '+JSON.stringify(tira.getBoundingClientRect())`));
await b.foto(dir+'/cl1.jpg');await b(`tira.click()`,600);await b.foto(dir+'/cl2.jpg');ok('se despliega',await b(`recorrido.matches(':popover-open')&&recorrido.children.length>=2`));await b(`recorrido.hidePopover()`,300);
t=await clic(B+'/media',1500);ok('una rápida no es un destello',t.length===2&&t[1][1]-t[0][1]>=400,JSON.stringify(t));
t=await clic(B+'/salto',3500);ok('con página intermedia no se destapa antes',t.length===2&&t[1][1]>1400,JSON.stringify(t));
t=await clic(B+'/nada',2000);ok('si no hay página nueva vuelve la anterior',t.length===2&&!t[1][0],JSON.stringify(t));
t=await clic('#abajo',1200);ok('un salto dentro de la página no la tapa',!t.length&&await b(`!modo.pestanas.find(p=>p.activa).cargando`),JSON.stringify(t));
t=await clic('http://127.0.0.1:1/',4000);ok('un error se enseña',!t.length||!t.at(-1)[0],JSON.stringify(t));
await b(`poner({arriba:false,ocultar:false})`,900);ok('y con la barra única vuelve al panel',await b(`tira.parentNode.id==='panel'&&tira.previousElementSibling.matches('header')`));
// Buscador de verdad
await b(`poner({arriba:true,ocultar:true})`,600);await b(`enviar('ir',{texto:'https://duckduckgo.com/?q=wikipedia+rust+lenguaje'})`,6000);await b(`T.length=0;T0=performance.now()`,0);const d=await a.web('duckduckgo.com');
const h=await d(`(()=>{const e=[...document.querySelectorAll('a[href^="http"]')].find(e=>/wikipedia\\.org\\/wiki/.test(e.href));e?.click();return e?.href+' '+e?.target})()`,4000,true);ok('DuckDuckGo a Wikipedia',await b(`T.length>=2&&T[0][0]&&!T.at(-1)[0]`),h+' '+await b(`JSON.stringify(T.map(([v,t])=>[v,Math.round(t-T0)]))+' '+tira.innerText.replace(/\\n/g,' > ')`));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
