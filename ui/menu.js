// Menú principal. Cada fila: [orden, nombre, icono, atajo, necesita página].
const LIBRO = 'M12 6c-2-1.5-5-2-8-2v14c3 0 6 .5 8 2 2-1.5 5-2 8-2V4c-3 0-6 .5-8 2zM12 6v14';
const MENU = [
  ['version', 'Nueva versión', 'M12 20V8M7 12l5-5 5 5M5 4h14'],
  ['nueva', 'Nueva pestaña', 'M4 5h16v14H4zM12 9v6M9 12h6', 'Ctrl+T'],
  ['ventana', 'Nueva ventana', 'M4 8h12v11H4zM8 8V5h12v11h-4', 'Ctrl+Mayús+N'],
  ['privada', 'Nueva ventana privada', 'M3 11h18M5 11l2-6h10l2 6M8 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM16 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM10.5 15.5h3', 'Ctrl+Mayús+P'],
  ['reabrir', 'Reabrir pestaña cerrada', 'M4 12a8 8 0 1 0 2.5-5.8M4 3v5h5M12 8v4l3 2', 'Ctrl+Mayús+T'],
  ['carpeta', 'Nueva carpeta', D.carpeta],
  ['espacio', 'Nuevo espacio', ICONOS[9]],
  ['lateral', 'Ocultar lateral', 'M4 5h16v14H4zM9 5v14', 'Ctrl+B'],
  null,
  ['historial', 'Historial', 'M4 12a8 8 0 1 0 2.5-5.8M4 3v5h5M12 8v4l3 2', 'Ctrl+H'],
  ['marcadores', 'Marcadores', 'M7 4h10v16l-5-4-5 4z', 'Ctrl+Mayús+O'],
  ['descargas', 'Descargas', 'M12 4v11M7 11l5 5 5-5M5 20h14', 'Ctrl+J'],
  ['nota', 'Notas', 'M5 4h14v11l-5 5H5zM14 20v-5h5M9 9h6M9 13h3'],
  ['imprimir', 'Imprimir', 'M7 9V4h10v5M7 17H4V9h16v8h-3M7 14h10v6H7z', 'Ctrl+P', true],
  ['guardar', 'Guardar página', 'M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6', '', true],
  ['traducir', 'Traducir página', 'M4 6h10M9 4v2M12 6c-1 4-4 7-8 8M6 9c1 2 4 4 6 5M12 20l4-10 4 10M13.5 17h5', '', true],
  ['leer', 'Modo lectura', LIBRO, 'F9', true],
  ['buscar', 'Buscar en la página', 'M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20', 'Ctrl+F', true],
  ['en_pestanas', 'Buscar en las pestañas', 'M4 5h16M4 10h7M4 15h5M15 10a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM18 17l3 3', 'Ctrl+Mayús+F'],
  ['musica', 'Música', 'M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z'],
  ['pdf', 'PDF', 'M6 3h8l4 4v14H6zM14 3v4h4M9 13h6M9 17h4'],
  ['vpn', 'VPN', 'M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6z'],
  ['gotero', 'Cuentagotas', 'M14.5 4.5l5 5M12 7l5 5-8 8H4v-5zM16 3l5 5-2 2-5-5z'],
  ['flotar', 'Imagen en imagen', 'M3 5h18v14H3zM12 12h6v4.5h-6z', '', true],
  null, 'zoom', null,
  ['ajustes', 'Ajustes', 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4', 'Ctrl+,'],
  ['inspeccionar', 'Herramientas de desarrollo', 'M8 8l-4 4 4 4M16 8l4 4-4 4M13 5l-2 14', '', true],
  ['tareas', 'Administrador de tareas', 'M4 13h4l2-7 4 12 2-5h4', '', true],
  null,
  ['salir', 'Salir', 'M7 7l10 10M17 7L7 17', 'Ctrl+Mayús+Q'],
];
const principal = $('principal');
for (const f of MENU) {
  if (!f) { principal.append(el('hr')); continue; }
  if (f === 'zoom') {
    const boton = (nombre, d, op, mas) => { const b = botonIcono('', nombre, d, () => enviar(op, mas)); b.dataset.pagina = ''; return b; };
    const p = el('button', { id: 'porcentaje', ariaLabel: 'Restablecer zoom' });
    p.dataset.pagina = '';
    p.onclick = () => enviar('zoom', { paso: 0 });
    const completa = botonIcono('', 'Pantalla completa', 'M14 4h6v6M20 4l-6 6M10 20H4v-6M4 20l6-6', () => { principal.hidePopover(); enviar('completa'); });
    principal.append(el('div', { id: 'zoom' }, el('span', {}, 'Zoom'), boton('Reducir', 'M6 12h12', 'zoom', { paso: -1 }), p, boton('Ampliar', 'M12 6v12M6 12h12', 'zoom', { paso: 1 }), el('i'), completa));
    continue;
  }
  const [op, nombre, d, atajo, pagina] = f;
  const b = el('button', { role: 'menuitem' }, ...dibujo(d).childNodes, el('span', {}, nombre), el('kbd', {}, atajo ?? ''));
  if (pagina) b.dataset.pagina = '';
  b.dataset.orden = op;
  b.onclick = () => { principal.hidePopover(); op === 'carpeta' ? nuevaCarpeta() : op === 'espacio' ? nuevoEspacio() : op === 'vpn' ? verVpn() : op === 'version' ? verVersion() : enviar(op); };
  principal.append(b);
}
function pintarMenu(e) {
  principal.querySelector('[data-orden=musica] span').textContent = e.musica.abierta ? 'Cerrar ' + e.musica.nombre : e.musica.nombre;
  const vpn = principal.querySelector('[data-orden=vpn]');
  vpn.hidden = !modo.inicial.vpn;
  vpn.querySelector('kbd').textContent = nombreSalida(e.cfg.vpn_salida);
  principal.querySelector('[data-orden=gotero] kbd').textContent = textoCombo(e.cfg.cuentagotas_atajo);
  principal.querySelector('[data-orden=lateral] span').textContent = e.cfg.ocultar ? 'Fijar lateral' : 'Ocultar lateral';
  const nueva = ['disponible', 'bajando', 'lista'].includes(e.version.estado);
  principal.querySelector('[data-orden=version]').hidden = !nueva;
  principal.querySelector('[data-orden=version] span').textContent = e.version.estado === 'lista' ? 'Reiniciar para actualizar' : 'Nueva versión';
  $('puntos').classList.toggle('nueva', nueva);
  for (const b of principal.querySelectorAll('[data-pagina]')) b.disabled = e.zoom === null;
  principal.querySelector('[data-orden=reabrir]').disabled = !e.reabrir;
  $('porcentaje').textContent = (e.zoom ?? 100) + '%';
}
