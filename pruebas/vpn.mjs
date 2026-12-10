// node pruebas/vpn.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha y descargas.test en hosts
import {abrir,w,listo} from './cdp.mjs';import fs from 'node:fs';import net from 'node:net';
const [exe,dir]=process.argv.slice(2);let mal=0;const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
const pais=async ip=>{try{return (await (await fetch('https://onionoo.torproject.org/details?search='+ip)).json()).relays?.[0]?.country}catch{return '?'}};
const a=await abrir(exe,dir+'/d-vpn','http://descargas.test:8123/a',{vpn:true});
try{const b=await listo(a,'descargas.test');
const motor=JSON.parse(fs.readFileSync(dir+'/d-vpn/motor.json','utf8'));ok('puerto propio',motor.vpn>0,motor.vpn);
const socks=()=>new Promise(res=>{const s=net.connect(motor.vpn,'127.0.0.1');let paso=0,todo=Buffer.alloc(0);s.on('error',e=>res('error '+e.message));setTimeout(()=>{s.destroy();res('tiempo '+paso+' '+todo.toString('hex').slice(0,40))},8000);
s.on('connect',()=>s.write(Buffer.from([5,1,0])));s.on('data',d=>{todo=Buffer.concat([todo,d]);if(paso===0&&todo.length>=2){paso=1;todo=Buffer.alloc(0);const h=Buffer.from('descargas.test');s.write(Buffer.concat([Buffer.from([5,1,0,3,h.length]),h,Buffer.from([0x1f,0xbb])]))}else if(paso===1&&todo.length>=10){paso=2;const r=todo[1];todo=Buffer.alloc(0);if(r)return res('respuesta '+r);s.write('GET /a HTTP/1.0\r\nHost: descargas.test\r\n\r\n')}else if(paso===2&&todo.includes('Prueba')){s.destroy();res('bien')}})});
console.log('socks',await socks());
const p=await a.web('descargas.test');console.log('conexiones',(await import('node:child_process')).execSync('netstat -an').toString().split('\n').filter(l=>l.includes(':'+motor.vpn)).length);console.log('pagina',await p(`location.href+' | '+document.title+' | '+document.body?.innerText.slice(0,120)`));ok('carga por el proxy',(await p(`document.title`))==='Prueba A');
ok('en el menú',await b(`!principal.querySelector('[data-orden=vpn]').hidden`));
// Por Tor, saliendo por Alemania.
const ver=async(espera)=>{for(let i=0;i<espera/5;i++){await w(5000);try{const t=await(await a.web('check.torproject.org'))(`document.body.innerText`);if(t.includes('IP'))return JSON.parse(t)}catch{}if(i%4===3)await b(`enviar('recargar');1`)}console.log('ve',JSON.stringify((await a.lista()).map(x=>x.url)));try{console.log('texto',await (await a.web('torproject'))(`location.href+' | '+document.body.innerText.slice(0,150)`))}catch(e){console.log('sin pagina',String(e).slice(0,100))}return {}};
await b(`enviar('ajuste',{valores:{vpn_salida:'tor:de'}});1`,500);await b(`enviar('ir',{texto:'https://check.torproject.org/api/ip'});1`);
let r=await ver(150);ok('sale por Tor',r.IsTor===true,JSON.stringify(r));ok('conectada',await b(`estadoVpnActual`)==='lista');
if(r.IP){const c=await pais(r.IP);ok('por Alemania',c==='de',c)}
await b(`verVpn();1`,600);await b.foto(dir+'/vpn1.jpg');await b(`panelVpn.hidePopover();1`);
await b(`enviar('ajuste',{valores:{vpn_salida:''}});1`,800);await b(`enviar('recargar');1`);
r=await ver(40);ok('apagada sale directa',r.IsTor===false,JSON.stringify(r));
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: vpn');process.exit(mal?1:0);
