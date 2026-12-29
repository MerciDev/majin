// Contraseñas: el menú de los campos y la sección de Ajustes. Aquí solo llega una contraseña al pedir verla.
const llavero = $('llavero'), clave = (que, mas) => enviar('clave', { que, ...mas });
const OJO = 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z', DADO = 'M20 12a8 8 0 1 1-2.5-5.8M20 3v5h-5', PERSONA = 'M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c0-4 3.5-6 8-6s8 2 8 6';
const LLAVE = 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 12l9-9M16 7l3 3', CERROJO = 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3';
const CON_LLAVE = 'M9 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM2 20c0-4 3-6 7-6 1.5 0 2.8.3 4 .8M18 11a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM18 16v5M18 19h2', APARATO = 'M7 3h10v18H7zM11 18h2';
let cuentas = [], aqui = null, origenClaves = '', campoClaves = null, editando = null, conMaestra = false, creando = false, hojaClaves = null, pidiendo = null, caja = {}, accesos = [], pideAcceso = false;

// Campo con botones a la derecha.
const entrada = (nombre, props = {}, ...botones) => {
  const i = el('input', { placeholder: nombre, ariaLabel: nombre, autocomplete: 'off', spellcheck: false, ...props }), c = el('label', { className: 'caja' }, i, ...botones);
  i.oninput = () => c.classList.remove('mal');
  return Object.assign(c, { campo: i });
};
const secreta = (nombre, ...b) => entrada(nombre, { type: 'password', autocomplete: 'new-password' }, ...b);
const forma = (clase, accion, boton, ...hijos) => {
  const f = el('form', { className: 'forma ' + clase }, ...hijos, el('button', { className: 'si' }, boton));
  f.onsubmit = e => { e.preventDefault(); accion(f); };
  return f;
};
const exige = (c, bien) => { c.classList.toggle('mal', !bien); if (!bien) c.campo.focus(); return bien; };
const largo = (c, n) => exige(c, [...c.campo.value].length >= n);

// Contraseña nueva: se puede generar y ver.
function campoClave(uid) {
  const c = secreta(uid ? '••••••••' : 'Contraseña',
    botonIcono('', 'Ver', OJO, () => {
      if (c.campo.type === 'text') c.campo.type = 'password';
      else if (uid && !c.campo.value) { pidiendo = c; clave('ver', { uid }); } else c.campo.type = 'text';
    }),
    botonIcono('', 'Generar', DADO, () => { pidiendo = c; clave('generar'); }));
  c.campo.ariaLabel = 'Contraseña';
  c.campo.addEventListener('input', () => { c.cambiada = true; });
  return c;
}

function formaCrear() {
  const a = secreta('Contraseña maestra'), b = secreta('Repetir');
  return forma('', f => {
    if (!largo(a, 10) || !exige(b, a.campo.value === b.campo.value)) return;
    f.classList.add('espera');
    clave('crear', { maestra: a.campo.value });
  }, 'Crear', a, b, el('small', {}, '10 caracteres o más. No se puede recuperar.'));
}

function formaAbrir() {
  const pin = caja.pin && !conMaestra, c = secreta(pin ? 'PIN' : 'Contraseña maestra'), aviso = el('small', { className: 'aviso' });
  const f = forma('abrir', () => {
    if (!largo(c, 1)) return;
    f.classList.add('espera');
    clave(pin ? 'pin' : 'abrir', pin ? { pin: c.campo.value } : { maestra: c.campo.value });
  }, 'Desbloquear', c, aviso);
  if (caja.pin) {
    const otra = el('button', { type: 'button' }, pin ? 'Usar contraseña maestra' : 'Usar PIN');
    otra.onclick = () => { conMaestra = !conMaestra; pintarClaves(true); };
    f.append(otra);
  }
  return f;
}

const ficha = (c, ...botones) => el('div', { className: 'ajuste cuenta' }, dibujar(LLAVE), el('span', {}, c.nombre, el('small', {}, c.usuario || 'Sin usuario')), ...botones);

// Menú junto al campo.
function pintarLlavero() {
  if (!llavero.matches(':popover-open')) return;
  const titulo = el('h3', {}, el('span', {}, (pideAcceso ? 'Clave de acceso · ' : '') + anfitrion(origenClaves)));
  const fila = (icono, nombre, detalle, accion) => {
    const b = el('button', { className: 'fila' }, dibujar(icono), el('span', {}, nombre, detalle ? el('small', {}, detalle) : ''));
    b.onclick = accion;
    return b;
  };
  const conAcceso = accesos.map(a => fila(CON_LLAVE, a.usuario || a.nombre, pideAcceso ? a.nombre : 'Clave de acceso', () => { clave('acceso', { uid: a.uid, id: a.id }); llavero.hidePopover(); }));
  const otro = fila(APARATO, 'Usar otro dispositivo', '', () => { clave('acceso_otro'); llavero.hidePopover(); });
  let cuerpo;
  if (!caja.hay) cuerpo = [formaCrear()];
  else if (!caja.abierta) cuerpo = [formaAbrir(), pideAcceso ? otro : ''];
  else if (pideAcceso) cuerpo = [...(conAcceso.length ? conAcceso : [el('p', {}, 'Cargando…')]), otro];
  else if (creando) {
    const u = entrada('Usuario'), k = campoClave();
    cuerpo = [forma('', () => { if (!largo(k, 1)) return; clave('guardar', { aqui: true, usuario: u.campo.value, clave: k.campo.value }); llavero.hidePopover(); }, 'Guardar y rellenar', u, k)];
  } else {
    titulo.append(botonIcono('', 'Bloquear', CERROJO, () => { clave('cerrar'); llavero.hidePopover(); }));
    const nueva = el('button', { className: 'fila' }, dibujar(D.mas), el('span', {}, 'Añadir cuenta'));
    nueva.onclick = () => { creando = true; pintarLlavero(); };
    cuerpo = [...conAcceso, ...(aqui || []).map(c => {
      const b = el('button', { className: 'fila' }, dibujar(LLAVE), el('span', {}, c.usuario || c.nombre, el('small', {}, c.nombre)));
      b.onclick = () => { clave('rellenar', { uid: c.uid }); llavero.hidePopover(); };
      return b;
    }), nueva];
  }
  llavero.replaceChildren(titulo, ...cuerpo);
  // Para desbloquear va pegado a la dirección, donde una web no puede dibujar.
  // Bloqueado sale a la derecha, debajo del botón de contraseñas, como su panel.
  const d = $('campo').getBoundingClientRect(), [x, y, , h] = caja.abierta && campoClaves || [d.right - 280, d.y, 0, d.height + 2], alto = llavero.offsetHeight;
  llavero.style.left = Math.max(8, Math.min(x, innerWidth - 288)) + 'px';
  llavero.style.top = Math.max(8, y + h + 4 + alto > innerHeight - 8 && y - alto - 4 > 8 ? y - alto - 4 : Math.min(y + h + 4, innerHeight - alto - 8)) + 'px';
  abrirHueco(llavero);
  recortarDebajo(llavero, 0);
  (llavero.querySelector('input') || llavero.querySelector('.fila'))?.focus();
}
llavero.addEventListener('toggle', e => { if (e.newState === 'closed') { llavero.replaceChildren(); pidiendo = null; creando = pideAcceso = false; accesos = []; clave('suelta'); } });

// Sección de Ajustes.
function editorCuenta(c) {
  const n = entrada('Nombre', { value: c.nombre || '' }), w = entrada('Web', { value: (c.webs || []).join(', ') }), k = campoClave(c.uid);
  const u = entrada('Usuario', { value: c.usuario || '' });
  const f = forma('editor-cuenta', () => {
    const webs = w.campo.value.split(/[\s,]+/).filter(Boolean).map(t => { try { const o = new URL(/^[a-z]+:\/\//i.test(t) ? t : 'https://' + t); return /^https?:$/.test(o.protocol) && o.hostname ? o.origin : null; } catch { return null; } });
    if (!exige(w, webs.every(Boolean)) || (!c.uid && !largo(k, 1))) return;
    clave('guardar', { uid: c.uid || '', nombre: n.campo.value, webs, usuario: u.campo.value, ...(k.cambiada && k.campo.value ? { clave: k.campo.value } : {}) });
    editando = null;
  }, 'Guardar', n, w, u, k);
  const no = el('button', { type: 'button' }, 'Cancelar');
  no.onclick = () => { editando = null; pintarClaves(true); };
  f.append(no);
  if (c.uid && !c.bw) {
    const b = el('button', { type: 'button', className: 'peligro' }, 'Borrar');
    b.onclick = () => { if (b.textContent === 'Borrar') { b.textContent = 'Pulsa otra vez para borrar'; return; } clave('borrar', { uid: c.uid }); editando = null; };
    f.append(b);
  }
  return f;
}

// Filas que piden la contraseña maestra para cambiar algo.
function filaSegura(nombre, boton, abrir) {
  const b = el('button', { className: 'caja elegir' }, boton), f = el('div', {}, el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, nombre), b));
  b.onclick = () => { if (f.children[1]) f.children[1].remove(); else { const x = abrir(); if (x) { f.append(x); x.querySelector('input').focus(); } } };
  return f;
}

function pintarHoja() {
  if (!hojaClaves?.isConnected) return;
  if (!caja.hay) return hojaClaves.replaceChildren(formaCrear());
  if (!caja.abierta) return hojaClaves.replaceChildren(formaAbrir());
  const busca = entrada('Buscar'), lista = el('div', { className: 'lista-cuentas' }), mas = el('button', {}, dibujar(D.mas), 'Añadir');
  const ver = () => {
    const t = busca.campo.value.trim().toLowerCase();
    lista.replaceChildren(editando === '' ? editorCuenta({}) : '', ...cuentas.filter(c => !t || [c.nombre, c.usuario, ...c.webs].join(' ').toLowerCase().includes(t)).map(c => {
      if (editando === c.uid) return editorCuenta(c);
      return ficha(c, c.bw ? el('em', {}, 'Bitwarden') : '',
        botonIcono('', 'Copiar usuario', PERSONA, b => { clave('copiar', { uid: c.uid, campo: 'usuario' }); hecho(b, PERSONA); }),
        botonIcono('', 'Copiar contraseña', COPIAR, b => { clave('copiar', { uid: c.uid, campo: 'clave' }); hecho(b, COPIAR); }),
        botonIcono('', 'Editar', D.lapiz, () => { editando = c.uid; ver(); lista.querySelector('input')?.focus(); }));
    }), cuentas.length || editando === '' ? '' : el('p', {}, 'Sin cuentas'));
  };
  busca.campo.addEventListener('input', ver);
  mas.onclick = () => { editando = ''; ver(); lista.querySelector('input').focus(); };
  ver();
  const bloquear = el('button', { className: 'caja elegir' }, 'Bloquear', dibujar(CERROJO));
  bloquear.onclick = () => clave('cerrar');
  hojaClaves.replaceChildren(el('div', { className: 'buscar' }, busca, mas), lista,
    filaImportarClaves(),
    filaSegura('PIN', caja.pin ? 'Quitar' : 'Poner', () => {
      if (caja.pin) return clave('quitar_pin');
      const m = secreta('Contraseña maestra'), p = secreta('PIN'), q = secreta('Repetir PIN');
      return forma('', f => { if (largo(m, 1) && largo(p, 4) && exige(q, p.campo.value === q.campo.value)) { f.classList.add('espera'); clave('poner_pin', { maestra: m.campo.value, pin: p.campo.value }); } }, 'Guardar', m, p, q);
    }),
    filaSegura('Contraseña maestra', 'Cambiar', () => {
      const m = secreta('Actual'), p = secreta('Nueva'), q = secreta('Repetir');
      return forma('', f => { if (largo(m, 1) && largo(p, 10) && exige(q, p.campo.value === q.campo.value)) { f.classList.add('espera'); clave('cambiar', { maestra: m.campo.value, nueva: p.campo.value }); } }, 'Guardar', m, p, q);
    }),
    el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, 'Caja fuerte'), bloquear));
}
function seccionClaves() {
  hojaClaves = el('div', { className: 'claves' });
  editando = null;
  setTimeout(() => { clave('lista'); pintarHoja(); });
  return hojaClaves;
}

// Conexión con Bitwarden.
const AVISOS_BW = { mal: 'Datos incorrectos', paso: 'Verificación no compatible', formato: 'Cuenta no compatible', red: 'Sin conexión', servidor: 'Servidor no válido', caducada: 'Sesión caducada', falta: 'Hay cuentas sin subir', cambio: 'No se pudo guardar el cambio' };
const CODIGOS = { 0: 'Código de la aplicación', 1: 'Código del correo', 9: 'Código del correo' };
let hojaBw = null, formaBw = null, firmaBw = '';
function entrarBw() {
  const s = entrada('Servidor', { value: 'bitwarden.com' }), u = entrada('Correo'), m = secreta('Contraseña de Bitwarden'), c = entrada('Código', { inputMode: 'text' }), aviso = el('small', { className: 'aviso' });
  const sitios = el('div', { className: 'sitios-bw' }, ...['bitwarden.com', 'bitwarden.eu', ''].map(v => {
    const b = el('button', { type: 'button', role: 'radio', ariaChecked: v === 'bitwarden.com' }, v || 'Propio');
    b.onclick = () => { for (const x of sitios.children) x.ariaChecked = x === b; s.hidden = !!v; s.campo.value = v; if (!v) s.campo.focus(); };
    return b;
  }));
  s.hidden = c.hidden = true;
  const f = forma('bw', () => {
    if (!largo(s, 1) || !exige(u, /^\S+@\S+$/.test(u.campo.value.trim())) || !largo(m, 1) || (!c.hidden && !largo(c, 1))) return;
    aviso.textContent = '';
    f.classList.add('espera');
    clave('bw_entrar', { servidor: s.campo.value, correo: u.campo.value, maestra: m.campo.value, ...(c.hidden ? {} : { codigo: c.campo.value, tipo: f.tipo }) });
  }, 'Conectar', sitios, s, u, m, c, aviso);
  f.contesta = ({ aviso: a, codigo }) => {
    f.classList.remove('espera');
    if (a === 'codigo') {
      // Si ya se había escrito uno, no valía.
      if (!c.hidden && f.tipo === codigo) { c.classList.add('mal'); aviso.textContent = 'Código incorrecto'; }
      [f.tipo, c.hidden, c.campo.value] = [codigo, false, ''];
      c.campo.placeholder = CODIGOS[codigo];
      return c.campo.focus();
    }
    aviso.textContent = !c.hidden && a === 'mal' ? 'Código incorrecto' : AVISOS_BW[a];
    if (a === 'mal') { const x = c.hidden ? m : c; x.classList.add('mal'); x.campo.value = ''; x.campo.focus(); }
    if (a === 'servidor') exige(s, false);
  };
  return f;
}
function pintarBw() {
  if (!hojaBw?.isConnected) return;
  const b = caja.abierta && caja.bw, firma = JSON.stringify([!!b, b?.correo, ...(b?.correo ? [b.cuentas, b.pendientes, b.ocupada, b.aviso] : [])]);
  if (firma === firmaBw && hojaBw.children.length) return;
  firmaBw = firma;
  formaBw = null;
  if (!b) return hojaBw.replaceChildren(el('p', {}, caja.hay ? 'Bloqueado' : 'Sin caja fuerte'));
  if (!b.correo) return hojaBw.replaceChildren(formaBw = entrarBw());
  const salir = el('button', { className: 'caja elegir' }, 'Desconectar');
  salir.onclick = () => clave('bw_salir');
  const estado = b.ocupada ? 'Sincronizando…' : b.aviso ? AVISOS_BW[b.aviso] : `${b.cuentas} ${b.cuentas === 1 ? 'cuenta' : 'cuentas'}`;
  const otra = botonIcono('', 'Sincronizar', DADO, () => clave('bw_sincronizar'));
  otra.disabled = b.ocupada;
  hojaBw.replaceChildren(el('div', { className: 'ajuste cuenta' }, dibujar(LLAVE), el('span', {}, b.correo, el('small', {}, estado)), otra, salir));
}
function seccionBitwarden() {
  hojaBw = el('div', { className: 'claves' });
  setTimeout(pintarBw);
  return hojaBw;
}

// Solo si cambia el estado: repintar borraría lo que se está escribiendo.
function pintarClaves(ya) {
  const c = modo.claves || {}, resto = ({ bw, ...r }) => JSON.stringify(r), igual = resto(c) === resto(caja);
  caja = c;
  pintarBw();
  if (!ya && igual) return;
  if (!caja.abierta) { cuentas = []; aqui = null; editando = null; creando = false; pidiendo = null; }
  if (!caja.pin) conMaestra = false;
  pintarHoja();
  pintarLlavero();
  pintarPanelClaves();
}

window.claves = m => {
  const formas = () => [...document.querySelectorAll('.forma.espera')];
  if (m.que === 'menu') {
    [origenClaves, campoClaves, creando, pideAcceso, accesos] = [m.origen, m.campo, false, m.acceso, []];
    if (!llavero.matches(':popover-open')) llavero.showPopover();
    pintarLlavero();
  } else if (m.que === 'lista') {
    [cuentas, aqui, accesos] = [m.lista, m.aqui, m.accesos];
    // Sin deshacer lo que se esté editando.
    if (editando === null) { pintarHoja(); pintarPanelClaves(); }
    if (!creando) pintarLlavero();
  } else if (m.que === 'generada' || m.que === 'vista') {
    const c = pidiendo;
    pidiendo = null;
    if (!c?.isConnected) return;
    c.campo.value = m.clave;
    c.campo.type = 'text';
    c.classList.remove('mal');
    if (m.que === 'generada') c.cambiada = true;
  } else if (m.que === 'panel') {
    [origenPanel, editando, buscaPanel] = [m.origen || '', null, ''];
    if (!panelClaves.matches(':popover-open')) panelClaves.showPopover();
    pintarPanelClaves(true);
  } else if (m.que === 'importado') {
    cuentasImportadas = m.borrado === undefined ? m : m.borrado ? null : { ...cuentasImportadas, fallo: 'eliminar' };
    pintarHoja();
  } else if (m.que === 'fuera') llavero.hidePopover();
  else if (m.que === 'bw') formaBw?.contesta(m);
  else if (m.que === 'cerrada') {
    modo.claves = { ...modo.claves, abierta: false, bw: null };
    pintarClaves();
  } else if (m.que === 'mal' || m.que === 'error') {
    for (const f of formas()) {
      f.classList.remove('espera');
      const c = f.querySelector('.caja');
      c.classList.add('mal');
      c.control.value = '';
      c.control.focus();
      const a = f.querySelector('.aviso');
      if (a) a.textContent = m.que === 'error' ? 'No se pudo abrir' : m.orden !== 'pin' ? 'No es correcta' : m.quedan === 1 ? 'Queda 1 intento' : `Quedan ${m.quedan} intentos`;
    }
  } else if (m.que === 'hecho') for (const f of formas()) f.classList.remove('espera');
};

// Panel de la barra: desbloquear, las cuentas de esta web, buscar entre todas, añadir y editar.
const panelClaves = $('panel-claves'), botonClaves = $('claves-barra');
let origenPanel = '', buscaPanel = '', panelAbierto = false;
botonClaves.onpointerdown = () => { panelAbierto = panelClaves.matches(':popover-open'); };
botonClaves.onclick = () => { if (panelAbierto) panelClaves.hidePopover(); else clave('panel'); panelAbierto = false; };
panelClaves.addEventListener('toggle', e => {
  botonClaves.classList.toggle('activo', e.newState === 'open');
  if (e.newState === 'closed') { panelClaves.replaceChildren(); editando = null; pidiendo = null; }
});

function filaPanel(c) {
  const aquiVale = (aqui || []).some(x => x.uid === c.uid);
  const b = el('button', { className: 'fila' }, dibujar(LLAVE), el('span', {}, c.usuario || c.nombre, el('small', {}, c.nombre)));
  b.disabled = !aquiVale;
  b.onclick = () => { clave('rellenar', { uid: c.uid }); panelClaves.hidePopover(); };
  return el('div', { className: 'fila-panel' }, b,
    botonIcono('', 'Copiar usuario', PERSONA, x => { clave('copiar', { uid: c.uid, campo: 'usuario' }); hecho(x, PERSONA); }),
    botonIcono('', 'Copiar contraseña', COPIAR, x => { clave('copiar', { uid: c.uid, campo: 'clave' }); hecho(x, COPIAR); }),
    botonIcono('', 'Editar', D.lapiz, () => { editando = c.uid; pintarPanelClaves(true); panelClaves.querySelector('input')?.focus(); }));
}

function pintarPanelClaves(ya) {
  if (!panelClaves.matches(':popover-open')) return;
  // Mientras se edita una cuenta, no se rehace.
  if (!ya && editando !== null) return;
  const buscando = document.activeElement?.closest?.('#panel-claves .buscar');
  const sitio = anfitrion(origenPanel), titulo = el('h3', {}, el('span', {}, sitio || 'Contraseñas'));
  let cuerpo;
  if (!caja.hay) cuerpo = [formaCrear()];
  else if (!caja.abierta) cuerpo = [formaAbrir()];
  else {
    titulo.append(botonIcono('', 'Bloquear', CERROJO, () => clave('cerrar')));
    const busca = entrada('Buscar', { value: buscaPanel }), lista = el('div', { className: 'lista-cuentas' });
    const mas = botonIcono('nueva-cuenta', sitio ? 'Añadir para ' + sitio : 'Añadir', D.mas, () => { editando = ''; pintarPanelClaves(true); panelClaves.querySelector('.editor-cuenta input')?.focus(); });
    const ver = () => {
      const t = buscaPanel.trim().toLowerCase();
      // Primero las de esta web; después todas las demás.
      const propias = new Set((aqui || []).map(c => c.uid)), coincide = c => !t || [c.nombre, c.usuario, ...c.webs].join(' ').toLowerCase().includes(t);
      const deAqui = (aqui || []).filter(coincide), resto = cuentas.filter(c => !propias.has(c.uid) && coincide(c)), fila = c => editando === c.uid ? editorCuenta(c) : filaPanel(c);
      lista.replaceChildren(
        editando === '' ? editorCuenta({ webs: origenPanel ? [origenPanel] : [] }) : '',
        ...deAqui.map(fila),
        deAqui.length && resto.length ? el('hr') : '',
        ...resto.map(fila),
        deAqui.length + resto.length || editando === '' ? '' : el('p', {}, t ? 'Sin resultados' : 'Sin cuentas'));
    };
    busca.campo.addEventListener('input', () => { buscaPanel = busca.campo.value; ver(); });
    ver();
    cuerpo = [el('div', { className: 'buscar' }, busca, mas), lista];
  }
  panelClaves.replaceChildren(titulo, ...cuerpo);
  const d = $('campo').getBoundingClientRect(), ancho = Math.min(340, innerWidth - 16);
  panelClaves.style.width = ancho + 'px';
  panelClaves.style.left = Math.max(8, Math.min(d.right - ancho, innerWidth - ancho - 8)) + 'px';
  panelClaves.style.top = d.bottom + 6 + 'px';
  abrirHueco(panelClaves);
  recortarDebajo(panelClaves, 0);
  if (ya || buscando) (panelClaves.querySelector('.editor-cuenta input, .forma input') || (caja.abierta && panelClaves.querySelector('.buscar input')))?.focus();
}
