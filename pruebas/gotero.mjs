// node pruebas/gotero.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha
import {abrir,w,listo} from './cdp.mjs';import {execFileSync} from 'node:child_process';import {fileURLToPath} from 'node:url';
const [exe,dir]=process.argv.slice(2);let mal=0;const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
// Un clic de verdad en la pantalla, que es lo que espera el cuentagotas.
const pulsar=(x,y)=>execFileSync('pwsh',['-NoProfile','-Command',`Add-Type 'using System.Runtime.InteropServices;public class R{[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);[DllImport("user32.dll")]public static extern void mouse_event(int f,int x,int y,int d,int e);}';[R]::SetCursorPos(${x},${y});Start-Sleep -m 300;[R]::mouse_event(2,0,0,0,0);[R]::mouse_event(4,0,0,0,0)`]);
const a=await abrir(exe,dir+'/d-go','http://localhost:8123/a');
try{const b=await listo(a,'8123/a');
ok('escondido en la barra',await b(`$('gotero-barra').hidden`));
await b(`enviar('ajuste',{valores:{cuentagotas_barra:true}});1`,800);ok('en la barra si se pide',!await b(`$('gotero-barra').hidden`));
await b(`enviar('ajustes');1`,2500);
const grabar=`[...document.querySelectorAll('.grabar')][0]`;
await b(`${grabar}.click();dispatchEvent(new KeyboardEvent('keydown',{code:'KeyT',key:'t',ctrlKey:true,bubbles:true}));1`,500);ok('no deja uno ocupado',await b(`${grabar}.textContent`)==='En uso');
await b(`dispatchEvent(new KeyboardEvent('keydown',{code:'KeyK',key:'k',ctrlKey:true,altKey:true,bubbles:true}));1`,900);
ok('graba el atajo',await b(`modo.cfg.cuentagotas_atajo`)==='ctrl+alt+KeyK',await b(`modo.cfg.cuentagotas_atajo`));ok('lo enseña',await b(`${grabar}.textContent`)==='Ctrl Alt K');
ok('y en el menú',await b(`principal.querySelector('[data-orden=gotero] kbd').textContent`)==='Ctrl Alt K');
await b.foto(dir+'/go1.jpg');
await b(`enviar('activar',{id:modo.pestanas.find(p=>p.url.endsWith('/a')).id});1`,1500);
const [x,y]=await b(`[screenX+modo.ancho+420,screenY+420]`);
await b(`enviar('gotero');1`,1200);try{execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL('cap.ps1',import.meta.url)),'-Id',String(a.pid),'-Salida',dir+'/go-capa.jpg'])}catch(e){console.log('cap',String(e).slice(0,200))}
console.log('antes',x,y,await b(`String(!!esperaColor)+' '+(window.errorGota||'')`));pulsar(x,y);await w(1500);console.log('despues',await b(`String(!!esperaColor)+' '+JSON.stringify(modo.cfg.colores)`));
const c=await b(`modo.cfg.colores?.[0]`);ok('coge el color de la página',c==='#cfe8ff',c);ok('y lo enseña',await b(`gotero.matches(':popover-open')&&gotero.querySelector('.codigo span').textContent`)==='#CFE8FF');
await b.foto(dir+'/go2.jpg');
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: cuentagotas');process.exit(mal?1:0);
