// Sincronización: la cuenta y los demás equipos.
let hojaNube = null, creaCuenta = false, avisoVisto = '', vistaNube = '', equipoAbierto = '';
const AVISOS_NUBE = {
  mal: 'Correo o contraseña incorrectos', corta: 'Mínimo 10 caracteres', correo: 'Correo no válido', existe: 'Ya hay una cuenta con ese correo', confirmar: 'Confirma el correo y entra',
  red: 'No se pudo conectar', muchas: 'Demasiados intentos', sesion: 'Sesión caducada', otra: 'Otro equipo usa otra contraseña', equipos: 'Máximo 10 equipos', grande: 'Demasiados datos',
};
const nube = (que, mas) => enviar('nube', { que, ...mas });

function hace(ms) {
  const s = (Date.now() - ms) / 1000, f = new Intl.RelativeTimeFormat('es', { numeric: 'auto', style: 'short' });
  return s < 90 ? 'Ahora' : s < 5400 ? f.format(-Math.round(s / 60), 'minute') : s < 129600 ? f.format(-Math.round(s / 3600), 'hour') : f.format(-Math.round(s / 86400), 'day');
}

const filaNube = (nombre, ...hijos) => el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, nombre), ...hijos);
const botonNube = (texto, fn) => { const b = el('button', { className: 'caja elegir' }, texto); b.onclick = fn; return b; };

// La misma mientras se escribe: repintar no la toca.
let formaAbierta = null;
function formaNube(tipo) {
  const n = modo.nube, crear = tipo === 'crear';
  if (formaAbierta?.tipo !== tipo) {
    const correo = entrada('Correo', { type: 'email', inputMode: 'email' }), c = secreta('Contraseña'), otra = secreta('Repetir contraseña');
    const f = forma('nube', () => {
      if (!tipo.startsWith('otra') && !exige(correo, correo.campo.checkValidity() && correo.campo.value.includes('@'))) return;
      if (!largo(c, crear ? 10 : 1) || (crear && !exige(otra, otra.campo.value === c.campo.value))) return;
      nube('entrar', { correo: correo.campo.value, clave: c.campo.value, crear });
    }, crear ? 'Crear cuenta' : 'Entrar', ...tipo.startsWith('otra') ? [] : [correo], c, ...crear ? [otra, el('small', {}, '10 caracteres o más. No se puede recuperar.')] : []);
    f.noValidate = true;
    formaAbierta = { tipo, f, claves: [c, otra] };
  }
  const { f, claves } = formaAbierta;
  f.classList.toggle('espera', n.ocupada);
  if (n.aviso === 'mal') for (const c of claves) c.campo.value = '';
  return f;
}

function pintarNube(ya) {
  if (!hojaNube?.isConnected) return;
  const n = modo.nube, estado = JSON.stringify(n);
  // Al volver a ponerla en la página, la forma pierde el cursor.
  const escribiendo = formaAbierta?.f.contains(document.activeElement) && document.activeElement;
  const seguir = () => { if (escribiendo?.isConnected) escribiendo.focus(); };
  vistaNube = estado;
  if (n.aviso !== avisoVisto) avisoVisto = '';
  const aviso = n.aviso && !avisoVisto && el('small', { className: 'aviso-nube' }, AVISOS_NUBE[n.aviso] ?? '');
  if (!n.aqui) return hojaNube.replaceChildren(filaNube('Estado', el('span', { className: 'dato' }, 'En la ventana principal')));
  if (!n.activa) {
    const modos = el('div', { className: 'vistas', role: 'tablist' }, ...[['Entrar', false], ['Crear cuenta', true]].map(([t, si]) => {
      const b = el('button', { role: 'tab', ariaSelected: si === creaCuenta }, t);
      b.onclick = () => { [creaCuenta, avisoVisto] = [si, n.aviso]; pintarNube(true); };
      return b;
    }));
    hojaNube.replaceChildren(modos, formaNube(creaCuenta ? 'crear' : 'entrar'), ...aviso ? [aviso] : []);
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
    const quitar = botonIcono('', 'Quitar equipo', PAPELERA, () => {
      if (!quitar.classList.toggle('seguro')) nube('quitar', { id: e.id });
    });
    return [filaNube(e.nombre ?? 'Equipo', el('span', { className: 'dato' }, e.hora ? hace(e.hora) : ''), b, quitar), lista];
  }).flat();
  hojaNube.replaceChildren(
    filaNube(n.nombre, el('span', { className: 'dato' }, 'Este equipo')),
    ...aviso ? [aviso] : [],
    ...['otra', 'mal', 'sesion'].includes(n.aviso) || (n.ocupada && formaAbierta?.f.isConnected) ? [formaNube('otra')] : [],
    ...equipos,
    filaNube('Contraseñas', ...n.claves === 'cerrada' ? [botonNube('Abrir caja fuerte', () => abrirSeccion(SECCIONES.findIndex(s => s[0] === 'Contraseñas')))] : [], llave),
    ...n.claves === 'pide' && !n.aviso ? [formaNube('otra')] : [],
    filaNube('Cuenta', el('span', { className: 'dato' }, n.correo), confirmarNube()));
  seguir();
  if (equipoAbierto) nube('equipo', { id: equipoAbierto });
}

function confirmarNube() {
  const b = botonNube('Cerrar sesión', () => {
    if (b.textContent !== 'Cerrar sesión') return nube('apagar');
    b.textContent = 'Pulsa otra vez para salir';
    setTimeout(() => { b.textContent = 'Cerrar sesión'; }, 4000);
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
  formaAbierta = null;
  nube('ver');
  setTimeout(() => pintarNube(true));
  return hojaNube;
}
