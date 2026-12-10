// node pruebas/emergente.mjs <majin.exe> <carpeta temporal>, con mac/prueba.py en marcha
import {abrir,w,listo} from './cdp.mjs';
const [exe,dir]=process.argv.slice(2);let mal=0;const ok=(n,v,x='')=>{console.log(v?'OK  ':'MAL ',n,x);if(!v)mal++};
const a=await abrir(exe,dir+'/d-em','http://localhost:8123/a');
const emergentes=async()=>(await a.lista()).filter(t=>t.type==='page'&&t.url.endsWith('/b'));
try{const b=await listo(a,'8123/a');const p=await a.web('8123/a');
for(const [n,cierra] of [['la propia web','window.close()'],['la página que la abrió',null]]){
  await p(`window.v=open('/b','v','width=420,height=320');1`,2500,true);
  const l=await emergentes();ok(n+': la crea Majin',l.length===1,l.length);
  const e=await a.web('8123/b');
  ok(n+': con los guiones de Majin',await e(`typeof window.ipc==='object'`));
  ok(n+': unida a su página',await e(`!!window.opener&&opener.location.pathname==='/a'`));
  ok(n+': se ve en la barra',await b(`!$('emergente').hidden`));
  await b.foto(dir+'/em-'+(cierra?1:2)+'.jpg');
  if(cierra)await e(cierra+';1',1500);else await p(`v.close();1`,1500);
  ok(n+': se cierra',(await emergentes()).length===0&&await p(`v.closed`));
  ok(n+': y deja la barra',await b(`$('emergente').hidden`));
}
// Ctrl+W y el botón de la barra la cierran a ella, no a la pestaña.
await p(`window.v=open('/b','v','width=420,height=320');1`,2500,true);
await b(`$('emergente').click();1`,1500);ok('el botón la cierra',(await emergentes()).length===0&&(await a.lista()).some(t=>t.url.endsWith('/a')));
}catch(e){console.log('ERROR',e);mal++}
await a.cerrar();console.log(mal?`MAL: ${mal}`:'bien: emergentes');process.exit(mal?1:0);
