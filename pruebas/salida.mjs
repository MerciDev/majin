// node pruebas/salida.mjs <majin.exe> <carpeta temporal> — salir de pantalla completa
import {abrir,w} from './cdp.mjs';import {execFileSync} from 'node:child_process';import {fileURLToPath} from 'node:url';const [exe,dir]=process.argv.slice(2);const ok=(n,v,x='')=>console.log(v?'OK  ':'MAL ',n,x);
const ps=(f,...a)=>execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL(f,import.meta.url)),...a.map(String)]).toString().trim();
const a=await abrir(exe,dir+'/d-sa','https://example.com/');try{await w(5000);const b=await a.barra(),y=await a.web('example');
const M='JSON.stringify([innerWidth,innerHeight])',antes=await y(M),A=`$('salida').matches(':popover-open')`;
await b(`enviar('completa')`,1500);const c=await y(M);ok('entra y enseña cómo salir',c!==antes&&await b(A),c);ps('foto.ps1','-Id',a.pid,'-Salida',dir+'/sa');
await w(3500);console.log('     se esconde solo:',!await b(A));
await b(`ensenarSalida(true)`,500);await b(`$('salida').firstElementChild.click()`,1200);ok('el botón sale',await y(M)===antes&&!await b(A));
await b(`enviar('completa')`,1500);console.log('    ',ps('tecla.ps1','-Id',a.pid,'-Tecla',27));await w(1200);ok('Esc sale',await y(M)===antes);
await b(`enviar('completa')`,900);await b(`enviar('ajustes')`,1200);ok('cambiar de pestaña también sale',await b('innerWidth<screen.width'));
}catch(e){console.log(e)}ok('se cierra bien',await a.cerrar()===0);process.exit(0);
