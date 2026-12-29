// Panel de la página: acciones rápidas, extensiones y protección.
const PUZLE = 'M10 4a2 2 0 0 1 4 0v2h4v4h1a2 2 0 0 1 0 4h-1v5h-5v-1a2 2 0 0 0-4 0v1H5v-5h1a2 2 0 0 0 0-4H5V6h5z';
const PERMISOS = { history: 'Leer tu historial', cookies: 'Leer y cambiar cookies', tabs: 'Ver tus pestañas', downloads: 'Gestionar descargas', clipboardRead: 'Leer lo que copias', nativeMessaging: 'Hablar con programas de tu PC',
  webRequest: 'Ver el tráfico de las webs', management: 'Gestionar otras extensiones', proxy: 'Cambiar la conexión', privacy: 'Cambiar la privacidad', geolocation: 'Saber dónde estás', debugger: 'Controlar las páginas por completo', bookmarks: 'Leer tus marcadores' };
const sitio = $('sitio'), extension = (que, mas) => enviar('extension', { que, ...mas });
let extensiones = [], instalando = null;
const dibujar = d => dibujo(d).firstChild;
const figura = x => x.icono ? el('img', { alt: '', src: x.icono }) : dibujar(PUZLE);
const enTienda = () => /^https:\/\/chromewebstore\.google\.com\/detail\/(?:[^/?#]+\/)?([a-p]{32})(?:[/?#]|$)/.exec(urlActiva)?.[1];
const hecho = (b, d) => { const v = b.firstChild; v.replaceWith(dibujar(D.si)); setTimeout(() => b.firstChild.replaceWith(dibujar(d)), 1200); };

function copiar(t) {
  const a = el('textarea', { value: t });
  a.style.cssText = 'position: fixed; top: 0; opacity: 0';
  (document.querySelector(':popover-open') ?? document.body).append(a);
  a.select();
  document.execCommand('copy');
  a.remove();
}
const COPIAR = 'M9 9h11v11H9zM5 15H4V4h11v1';
const ENLACE = 'M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1', CAMARA = 'M4 8h4l2-3h4l2 3h4v11H4zM12 10a3 3 0 1 0 0 6 3 3 0 0 0 0-6z';
$('copiar').append(dibujar(COPIAR));
$('copiar').onclick = e => { copiar(urlActiva); hecho(e.currentTarget, COPIAR); };
const acciones = [
  botonIcono('', 'Copiar enlace', ENLACE, b => { copiar(urlActiva); hecho(b, ENLACE); }),
  botonIcono('', 'Capturar página', CAMARA, b => { enviar('capturar'); hecho(b, CAMARA); }),
  botonIcono('', 'Traducir página', 'M4 6h10M9 4v2M12 6c-1 4-4 7-8 8M6 9c1 2 4 4 6 5M12 20l4-10 4 10M13.5 17h5', () => { sitio.hidePopover(); enviar('traducir'); }),
  botonIcono('', 'Modo lectura', LIBRO, () => { sitio.hidePopover(); enviar('leer'); }),
  botonIcono('', 'Fijar pestaña', D.guardar, () => enviar('fijar', { id: activa })),
];
$('acciones').append(...acciones);
$('gestionar').onclick = () => { sitio.hidePopover(); seccion = SECCIONES.findIndex(s => s[0] === 'Extensiones'); if (hoja !== 'majin:ajustes') enviar('ajustes'); else abrirSeccion(seccion); };
$('mas-menu').onclick = () => { sitio.hidePopover(); $('puntos').click(); };

function tarjetaInstalar() {
  const c = el('div', { className: 'instalar' }), id = enTienda(), i = instalando;
  const boton = (t, f, si) => { const b = el('button', { className: si ? 'si' : '' }, t); b.onclick = f; return b; };
  if (i?.fase === 'bajando') c.append('Instalando…');
  else if (i?.fase === 'error') c.append('No se pudo instalar', el('div', {}, boton('Cerrar', () => extension('cancelar'))));
  else if (i?.fase === 'confirmar') {
    const todas = i.sitios.some(s => s === '<all_urls>' || /^(\*|https?):\/\/\*\//.test(s));
    const pide = [todas ? 'Leer y cambiar datos en todas las webs' : i.sitios.length && 'Leer y cambiar datos en ' + i.sitios.slice(0, 4).map(s => s.replace(/^.*?:\/\/(\*\.)?/, '').split('/')[0]).join(', ') + (i.sitios.length > 4 ? ` y ${i.sitios.length - 4} más` : ''),
      ...i.permisos.map(p => PERMISOS[p])].filter(Boolean);
    c.append(el('b', {}, figura(i), i.nombre), pide.length ? el('ul', {}, ...pide.map(p => el('li', {}, p))) : '', el('div', {}, boton('Cancelar', () => extension('cancelar')), boton('Añadir', () => extension('confirmar'), true)));
  } else if (id) {
    const ya = extensiones.some(x => x.id === id);
    c.append(el('div', {}, boton(ya ? 'Actualizar' : 'Añadir a Majin', () => extension('bajar', { id }), true)));
  }
  return c;
}
function pintarPanel() {
  const web = /^https?:/.test(urlActiva), p = modo.pestanas?.find(p => p.activa);
  acciones.forEach(b => { b.disabled = !web; });
  acciones[3].ariaPressed = !!p?.fija;
  $('abrir-sitio').classList.toggle('aviso', !!enTienda() || instalando?.fase === 'confirmar');
  for (const b of [$('bloqueo'), $('oscuro')]) b.querySelector('small').textContent = b.ariaPressed === 'true' ? 'Activado' : 'Desactivado';
  const segura = urlActiva.startsWith('https:');
  $('segura').replaceChildren(...(web ? [dibujar(segura ? CANDADO : 'M6 11h12v9H6zM8 11V8a4 4 0 0 1 7.5-2'), segura ? 'Segura' : 'No segura'] : []));
  const firma = JSON.stringify([urlActiva, instalando, extensiones.map(x => [x.id, x.activa, x.version])]);
  if (sitio.dataset.firma === firma) return;
  sitio.dataset.firma = firma;
  $('instalar').replaceChildren(...tarjetaInstalar().childNodes);
  $('rejilla').replaceChildren(...extensiones.filter(x => x.activa).map(x => {
    const b = el('button', { ariaLabel: x.nombre, disabled: !x.popup && !x.opciones }, figura(x));
    b.dataset.globo = x.nombre;
    b.onclick = () => {
      const r = $('abrir-sitio').getBoundingClientRect();
      sitio.hidePopover();
      extension(x.popup ? 'abrir' : 'opciones', { id: x.id, x: r.x, y: r.bottom + 8 });
    };
    return b;
  }), botonIcono('', 'Añadir extensión', D.mas, () => { sitio.hidePopover(); extension('tienda'); }));
  if (sitio.matches(':popover-open')) { abrirHueco(sitio); recortarDebajo(sitio, 0); }
}
function pintarExtensiones(lista, i) {
  [extensiones, instalando] = [lista, i];
  pintarPanel();
  for (const f of refrescos) f(modo.cfg);
}

function listaExtensiones() {
  const c = el('div'), firmado = { valor: '' };
  alCambiar(() => {
    const firma = JSON.stringify([instalando, extensiones]);
    if (firma === firmado.valor) return;
    firmado.valor = firma;
    const tienda = el('button', {}, 'Chrome Web Store'), carpeta = el('button', {}, 'Cargar carpeta');
    tienda.onclick = () => extension('tienda');
    carpeta.onclick = () => extension('carpeta');
    c.replaceChildren(...extensiones.map(x => {
      const llave = el('button', { role: 'switch', className: 'llave', ariaLabel: x.nombre, ariaChecked: x.activa }, el('i'));
      llave.onclick = () => extension('activar', { id: x.id });
      const f = el('div', { className: 'ajuste extension' }, figura(x), el('span', {}, x.nombre, el('small', {}, x.version)));
      if (x.opciones && x.activa) f.append(botonIcono('', 'Opciones', 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4', () => extension('opciones', { id: x.id })));
      if (x.tienda) f.append(botonIcono('', 'Actualizar', 'M20 12a8 8 0 1 1-2.5-5.8M20 3v5h-5', () => extension('bajar', { id: x.id })));
      f.append(botonIcono('', 'Quitar', PAPELERA, () => extension('quitar', { id: x.id })), llave);
      return f;
    }), instalando ? tarjetaInstalar() : '', el('div', { className: 'anadir' }, tienda, carpeta));
  });
  return c;
}
