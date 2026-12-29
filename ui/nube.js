// Sincronización: la carpeta de la nube, la contraseña y los demás equipos.
let hojaNube = null, vistaNube = '', equipoAbierto = '';
const AVISOS_NUBE = { mal: 'La contraseña no es la de los otros equipos', corta: 'Mínimo 10 caracteres', carpeta: 'No se puede usar la carpeta', bajando: 'Falta por bajar el archivo de otro equipo', otra: 'Otro equipo usa otra contraseña' };
const nube = (que, mas) => enviar('nube', { que, ...mas });

function hace(ms) {
  const s = (Date.now() - ms) / 1000, f = new Intl.RelativeTimeFormat('es', { numeric: 'auto', style: 'short' });
  return s < 90 ? 'Ahora' : s < 5400 ? f.format(-Math.round(s / 60), 'minute') : s < 129600 ? f.format(-Math.round(s / 3600), 'hour') : f.format(-Math.round(s / 86400), 'day');
}

const filaNube = (nombre, ...hijos) => el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, nombre), ...hijos);
const botonNube = (texto, fn) => { const b = el('button', { className: 'caja elegir' }, texto); b.onclick = fn; return b; };

function formaNube(boton) {
  const c = secreta('Contraseña'), f = forma('nube', () => largo(c, 1) && nube('entrar', { clave: c.campo.value }), boton, c);
  f.querySelector('.si').disabled = modo.nube.ocupada;
  return f;
}

function pintarNube(ya) {
  if (!hojaNube?.isConnected) return;
  const n = modo.nube, estado = JSON.stringify(n);
  // Repintar borraría la contraseña a medio escribir.
  if (!ya && estado === vistaNube) return;
  const antes = hojaNube.querySelector('input[type=password]'), escrita = antes?.value ?? '', escribiendo = antes === document.activeElement;
  const seguir = () => {
    const i = hojaNube.querySelector('input[type=password]');
    if (!i) return;
    i.value = n.aviso === 'mal' ? '' : escrita;
    if (escribiendo) i.focus();
  };
  vistaNube = estado;
  const aviso = n.aviso && el('small', { className: 'aviso-nube' }, AVISOS_NUBE[n.aviso] ?? '');
  const ruta = el('span', { className: 'ruta-carpeta' }, n.carpeta || 'Sin elegir');
  ruta.dataset.globo = n.carpeta || '';
  if (!n.aqui) return hojaNube.replaceChildren(filaNube('Estado', el('span', { className: 'dato' }, 'En la ventana principal')));
  if (!n.activa) {
    hojaNube.replaceChildren(
      filaNube('Carpeta', el('span', { className: 'controles-carpeta' }, ruta, botonNube('Cambiar', () => nube('carpeta')))),
      ...n.carpeta ? [formaNube(n.ocupada ? 'Conectando…' : 'Activar')] : [], ...aviso ? [aviso] : []);
    return seguir();
  }
  const llave = el('button', { role: 'switch', className: 'llave', ariaLabel: 'Contraseñas', ariaChecked: n.claves !== 'no' }, el('i'));
  llave.onclick = () => nube('claves', { si: n.claves === 'no' });
  const equipos = n.equipos.map(e => {
    const lista = el('div', { className: 'abiertas', hidden: true });
    lista.dataset.equipo = e.id;
    const b = botonNube(e.abiertas === 1 ? '1 pestaña' : `${e.abiertas} pestañas`, () => {
      equipoAbierto = lista.hidden ? e.id : '';
      for (const l of hojaNube.querySelectorAll('.abiertas')) l.hidden = true;
      if (equipoAbierto) nube('equipo', { id: e.id });
    });
    b.disabled = !e.abiertas;
    return [filaNube(e.nombre, el('span', { className: 'dato' }, hace(e.hora)), b), lista];
  }).flat();
  hojaNube.replaceChildren(
    filaNube(n.nombre, el('span', { className: 'dato' }, 'Este equipo')),
    ...aviso ? [aviso] : [],
    ...['otra', 'mal'].includes(n.aviso) ? [formaNube('Conectar')] : [],
    ...equipos,
    filaNube('Contraseñas', ...n.claves === 'cerrada' ? [botonNube('Abrir caja fuerte', () => abrirSeccion(SECCIONES.findIndex(s => s[0] === 'Contraseñas')))] : [], llave),
    ...n.claves === 'pide' && !n.aviso ? [formaNube('Confirmar')] : [],
    filaNube('Carpeta', ruta),
    filaNube('Sincronización', confirmarNube()));
  seguir();
  if (equipoAbierto) nube('equipo', { id: equipoAbierto });
}

function confirmarNube() {
  const b = botonNube('Desactivar', () => {
    if (b.textContent !== 'Desactivar') return nube('apagar');
    b.textContent = 'Pulsa otra vez para desactivar';
    setTimeout(() => { b.textContent = 'Desactivar'; }, 4000);
  });
  return b;
}

window.equipoLlega = (id, abiertas) => {
  const lista = [...hojaNube?.querySelectorAll('.abiertas') ?? []].find(l => l.dataset.equipo === id);
  if (!lista) return;
  lista.replaceChildren(...abiertas.map(p => {
    const b = el('button', {}, el('span', {}, p.titulo || p.url), el('small', {}, p.espacio ?? ''));
    b.dataset.globo = p.url;
    b.onclick = () => enviar('abrir', { texto: p.url });
    return b;
  }));
  lista.hidden = false;
};

function seccionNube() {
  hojaNube = el('div', { className: 'hoja-nube' });
  nube('ver');
  setTimeout(() => pintarNube(true));
  return hojaNube;
}
