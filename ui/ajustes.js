// Página de ajustes. Cada fila: [tipo, clave, nombre, opciones].
const REINICIO = { reinicio: true };
// VPN (también la usa `vpn.js`): cada proveedor con sus lugares. Hoy solo Tor; los demás se añaden aquí.
const PROVEEDORES = [['tor', 'Tor', [['', 'Cualquier país'], ['de', 'Alemania'], ['nl', 'Países Bajos'], ['fr', 'Francia'], ['ch', 'Suiza'], ['se', 'Suecia'],
  ['fi', 'Finlandia'], ['no', 'Noruega'], ['at', 'Austria'], ['ro', 'Rumanía'], ['pl', 'Polonia'], ['gb', 'Reino Unido'], ['us', 'Estados Unidos'], ['ca', 'Canadá']]]];
const SALIDAS_VPN = Object.fromEntries([['', 'Apagada'], ...PROVEEDORES.flatMap(([p, n, l]) => l.map(([c, t]) => [c ? `${p}:${c}` : p, `${n} · ${t}`]))]);
const SERVICIOS_MUSICA = { spotify: 'Spotify', ytmusic: 'YouTube Music', apple: 'Apple Music', deezer: 'Deezer', soundcloud: 'SoundCloud', tidal: 'Tidal' };
const BUSCADORES = {
  'https://duckduckgo.com/?q=': 'DuckDuckGo', 'https://www.google.com/search?q=': 'Google', 'https://www.bing.com/search?q=': 'Bing',
  'https://search.brave.com/search?q=': 'Brave', 'https://www.startpage.com/do/search?q=': 'Startpage', 'https://www.ecosia.org/search?q=': 'Ecosia',
};
const ATAJOS = [['Nueva pestaña', 'Ctrl T'], ['Nueva ventana', 'Ctrl Mayús N'], ['Cerrar pestaña', 'Ctrl W'], ['Pestaña siguiente', 'Ctrl Tab'], ['Pestaña anterior', 'Ctrl Mayús Tab'],
  ['Ir a la dirección', 'Ctrl L'], ['Modo compacto', 'Ctrl B'], ['Ajustes', 'Ctrl ,'], ['Contraseñas', 'Ctrl Mayús L'],
  ['Reabrir pestaña cerrada', 'Ctrl Mayús T'], ['Descargas', 'Ctrl J'], ['Buscar en la página', 'Ctrl F'], ['Buscar en las pestañas', 'Ctrl Mayús F'], ['Modo lectura', 'F9'], ['Imprimir', 'Ctrl P'], ['Pantalla completa', 'F11'], ['Salir', 'Ctrl Mayús Q']];
const SECCIONES = [
  ['General', 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4', {
    'Inicio': [['si', 'restaurar', 'Continuar donde lo dejaste']],
    'Navegador predeterminado': [['predeterminado', '', 'Majin']],
    'Importar marcadores e historial': [['importar']],
    'Cuentagotas': [['si', 'cuentagotas_barra', 'Mostrar en la barra'], ['atajo', 'cuentagotas_atajo', 'Atajo']],
    'Actualizaciones': [['si', 'actualizar', 'Actualizar automáticamente'], ['version', 'version', '']],
    'Rendimiento': [
      ['num', 'ram_mb', 'Límite de memoria', { min: .1, max: 256, paso: .1, factor: 1000, unidad: 'GB' }],
      ['num', 'max_vivas', 'Pestañas despiertas', { min: 1, max: 100 }],
      ['num', 'minutos', 'Dormir pestañas inactivas', { min: 1, max: 1440, unidad: 'min' }],
      ['si', 'modo_juego', 'Modo juego'],
      ['num', 'reserva_mb', 'Reserva de vídeo', { min: 20, max: 1000, unidad: 'MB', ...REINICIO }],
      ['si', 'gpu', 'Aceleración gráfica', REINICIO],
    ],
    'YouTube': [
      ['si', 'yt_sin_anuncios', 'Quitar anuncios'],
      ['si', 'yt_ligero', 'Versión ligera'],
      ['si', 'yt_descripcion', 'Cargar descripción'],
      ['si', 'yt_comentarios', 'Cargar comentarios'],
      ['si', 'yt_sugerencias', 'Cargar sugerencias'],
      ['si', 'yt_chat', 'Cargar chat en directo'],
      ['si', 'yt_grande', 'Vídeo grande'],
      ['si', 'yt_ventana', 'Pantalla completa en la ventana'],
      ['si', 'yt_audio', 'Solo audio de fondo'],
      ['si', 'yt_luz', 'Luz ambiental'],
      ['des', 'yt_luz_fuerza', 'Intensidad de la luz', { min: 10, max: 100, paso: 1, unidad: '%', visible: c => c.yt_luz }],
      ['des', 'yt_luz_blur', 'Desenfoque de la luz', { min: 0, max: 100, paso: 1, unidad: '%', visible: c => c.yt_luz }],
      ['num', 'yt_pausa_s', 'Dormir vídeos en pausa', { min: 5, max: 3600, unidad: 's' }],
    ],
  }],
  ['Apariencia', 'M12 3a9 9 0 1 0 0 18c2 0 2-1.5 1.5-2.5-.8-1.7.3-3 2-3H18a3 3 0 0 0 3-3C21 7 17 3 12 3zM7.5 11v.01M11 7.5v.01M15.5 8.5v.01', {
    'Pantallas': [['pantallas']],
    'Diseño del navegador': [['diseno']],
    'Barra lateral': [
      ['si', 'derecha', 'Barra a la derecha'],
      ['si', 'ocultar', 'Modo compacto'],
      ['des', 'ancho', 'Ancho', { min: 160, max: 420, paso: 10, unidad: 'px' }],
    ],
    'Color': [['editor']],
    'Webs': [['si', 'webs_oscuras', 'Modo oscuro'], ['lista', 'sin_oscuro', 'Sitios sin modo oscuro']],
    'Ajustes de cada web': [['webs']],
    'Tema': [
      ['si', 'cristal', 'Cristal', REINICIO],
      ['si', 'menus_iguales', 'Menús como la ventana'],
      ['des', 'opacidad_menus', 'Opacidad de los menús', { min: 0, max: 100, paso: 1, unidad: '%', minimo: c => c.opacidad ?? opacidadActual(), visible: c => !c.menus_iguales }],
      ['des', 'radio', 'Esquinas de la página', { min: 0, max: 40, paso: 1, unidad: 'px' }],
      ['des', 'animacion_ms', 'Animaciones', { min: 0, max: 600, paso: 20, unidad: 'ms' }],
    ],
  }],
  ['Pestañas', 'M4 5h16v14H4zM9 5v14M4 10h5M4 14h5', {
    'Administración de pestañas': [
      ['si', 'reciente', 'Al cerrar, ir a la más reciente'],
      ['si', 'saltar_dormidas', 'Ctrl+Tab ignora las dormidas'],
      ['si', 'nueva_abajo', 'Botón de nueva pestaña abajo'],
      ['si', 'ver_ruta', 'Mostrar ruta seguida'],
      ['op', 'archivar_dias', 'Archivar pestañas sin abrir', { opciones: { 0: 'Nunca', 7: '7 días', 30: '30 días', 90: '90 días' } }],
    ],
    'Pestañas fijadas': [['op', 'cierre_fijadas', 'Al cerrar', { opciones: { restablecer: 'Descargar y restablecer', descargar: 'Solo descargar', cerrar: 'Eliminar' } }]],
  }],
  ['Descargas', 'M12 4v11M7 10l5 5 5-5M5 19h14', {
    'Ubicación': [
      ['carpeta', 'bajadas_carpeta', 'Carpeta'],
      ['si', 'bajadas_preguntar', 'Preguntar dónde guardar cada archivo'],
      ['si', 'bajadas_tipos', 'Una carpeta por tipo de archivo'],
    ],
    'Al descargar': [
      ['si', 'bajadas_asomar', 'Mostrar la lista al empezar'],
      ['si', 'bajadas_abrir', 'Abrir al terminar'],
      ['op', 'bajadas_simultaneas', 'Descargas a la vez', { opciones: { 0: 'Sin límite', 1: '1', 2: '2', 3: '3', 4: '4', 5: '5' } }],
    ],
    'Lista de descargas': [
      ['si', 'bajadas_url', 'Guardar la dirección de descarga'],
      ['si', 'bajadas_pagina', 'Guardar la página de origen'],
      ['op', 'bajadas_dias', 'Conservar', { opciones: { 0: 'Siempre', 1: '1 día', 7: '7 días', 30: '30 días', 90: '90 días', 365: '1 año' } }],
      ['op', 'bajadas_max', 'Máximo guardadas', { opciones: { 50: '50', 200: '200', 1000: '1.000', 5000: '5.000' } }],
      ['si', 'bajadas_salir', 'Borrar al cerrar'],
      ['ver_bajadas', '', 'Todas las descargas'],
    ],
  }],
  ['Buscar', 'M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.5 15.5L20 20', {
    'Buscador predeterminado': [['op', 'buscador', 'Buscador', { opciones: BUSCADORES }], ['txt', 'buscador', 'Dirección de búsqueda']],
  }],
  ['Música', 'M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z', {
    'Servicio': [['op', 'musica', 'Servicio', { opciones: SERVICIOS_MUSICA }], ['op', 'musica_ancho', 'Panel', { opciones: { movil: 'Móvil', amplio: 'Amplio' } }]],
    'Anuncios': [['si', 'musica_sin_anuncios', 'Quitar anuncios de Spotify', REINICIO]],
    'Acceso': [['si', 'musica_barra', 'Mostrar en la barra superior']],
  }],
  ['VPN', 'M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6zM9 12l2 2 4-4', {
    'Conexión': [['si', 'vpn', 'Activar VPN', REINICIO], ['op', 'vpn_salida', 'Salida', { opciones: SALIDAS_VPN }]],
    'Acceso': [['si', 'vpn_barra', 'Mostrar en la barra superior']],
  }],
  ['Privacidad', 'M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z', {
    'Bloqueador': [['si', 'bloqueo', 'Bloquear anuncios y rastreadores'], ['lista', 'sin_bloqueo', 'Sitios permitidos']],
    'Historial': [['si', 'historial', 'Guardar historial'], ['borrar', 'olvidar_visita', 'Páginas visitadas']],
    'Permisos de las webs': [['permisos']],
    'Cookies': [
      ['si', 'rechazar', 'Rechazar avisos'],
      ['si', 'limpiar', 'Borrar al cerrar'],
      ['lista', 'conservar', 'Sitios guardados'],
      ['cookies', '', 'Cookies por sitio'],
    ],
  }],
  ['Sincronización', 'M7 18h10a4 4 0 0 0 .7-7.9A6 6 0 0 0 6.2 9.6 4.3 4.3 0 0 0 7 18z', { 'Equipos': [['nube']] }],
  ['Control por IA', 'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM18 16v4M16 18h4', { 'Acceso': [['si', 'ia', 'Permitir que una IA use Majin'], ['ia'], ['si', 'ia_playwright', 'Permitir Playwright', { visible: c => c.ia }], ['playwright']] }],
  ['Contraseñas', 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 12l9-9M16 7l3 3', {
    'Cuentas': [['claves']],
    'Bitwarden': [['bitwarden'], ['si', 'bw_guardar', 'Guardar ahí las cuentas nuevas']],
    'Seguridad': [
      ['num', 'claves_min', 'Bloquear sin actividad', { min: 1, max: 1440, unidad: 'min' }],
      ['si', 'claves_icono', 'Llave en los campos'],
    ],
    'Generador': [
      ['des', 'clave_largo', 'Longitud', { min: 8, max: 64, paso: 1, unidad: '' }],
      ['si', 'clave_simbolos', 'Símbolos'],
    ],
    'Caja fuerte': [['borrar', 'destruir_claves', 'Todas las contraseñas']],
  }],
  ['Extensiones', 'M10 4a2 2 0 0 1 4 0v2h4v4h1a2 2 0 0 1 0 4h-1v5h-5v-1a2 2 0 0 0-4 0v1H5v-5h1a2 2 0 0 0 0-4H5V6h5z', { 'Instaladas': [['extensiones']] }],
  ['Atajos', 'M3 7h18v10H3zM7 11v.01M11 11v.01M15 11v.01M8 14h8', { 'Atajos de teclado': ATAJOS.map(a => ['tecla', ...a]) }],
  ['Estilo propio', 'M8 8l-4 4 4 4M16 8l4 4-4 4M13 5l-2 14', { 'CSS': [['css']] }],
];

let seccion = 0, refrescos = [], hoja = '';
const el = (tipo, props = {}, ...hijos) => { const n = Object.assign(document.createElement(tipo), props); n.append(...hijos); return n; };
const dibujo = d => { const s = el('span', { className: 'ico' }); s.innerHTML = `<svg viewBox="0 0 24 24"><path d="${d}"/></svg>`; return s; };
// La disposición se elige para todas las pantallas ('') o solo para una.
const DISPOSICION = ['derecha', 'ocultar', 'arriba', 'contraida', 'ancho'];
let paraPantalla = null, pantallasVistas = '';
const propia = id => modo.cfg.pantallas[id];
const pantallaElegida = () => paraPantalla === '' || modo.pantallas.some(p => p.id === paraPantalla) ? paraPantalla : propia(modo.pantalla) ? modo.pantalla : '';
const enPantalla = id => { const c = { ...modo.cfg, ...modo.cfg.comun, ...propia(id) }; c.arriba ||= c.contraida; return c; };
const poner = valores => enviar('ajuste', { valores, ...(DISPOSICION.some(k => k in valores) && { pantalla: pantallaElegida() }) });
const alCambiar = f => { refrescos.push(f); f(enPantalla(pantallaElegida())); };
const refrescar = () => { const c = enPantalla(pantallaElegida()); for (const f of refrescos) f(c); };

const CONTROLES = {
  predeterminado() {
    const t = el('span', {}, 'Predeterminado'), b = el('button', { className: 'caja elegir' }, 'Elegir');
    b.onclick = () => enviar('predeterminado');
    alCambiar(() => { t.hidden = !modo.predeterminado; b.hidden = modo.predeterminado; });
    return el('div', { className: 'version' }, t, b);
  },
  version() {
    const t = el('span'), b = el('button', { className: 'caja elegir' });
    b.onclick = () => verVersion(b.dataset.que === 'buscar');
    alCambiar(() => {
      const v = modo.version, [texto, boton, que] = {
        buscando: ['Buscando…'], al_dia: ['Al día', 'Buscar', 'buscar'], disponible: [v.nueva, 'Ver', 'ver'], bajando: ['Descargando…', 'Ver', 'ver'],
        fallo: ['No se pudo actualizar', 'Ver', v.nueva ? 'ver' : 'buscar'], lista: [v.nueva, 'Ver', 'ver'],
      }[v.estado] || ['', 'Buscar', 'buscar'];
      [t.textContent, b.textContent, b.dataset.que, b.hidden] = [texto, boton ?? '', que ?? '', !boton];
    });
    return el('div', { className: 'version' }, t, b);
  },
  atajo(clave) {
    const b = el('button', { className: 'caja elegir grabar' });
    let escuchando = false;
    const pintar = () => { b.classList.remove('escuchando'); b.textContent = textoCombo(modo.cfg[clave]) || 'Sin atajo'; };
    const parar = () => { escuchando = false; removeEventListener('keydown', oir, true); removeEventListener('blur', parar); pintar(); };
    const oir = e => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') return parar();
      if (e.key === 'Backspace' || e.key === 'Delete') { poner({ [clave]: '' }); return parar(); }
      const c = comboDe(e);
      if (!c) return;
      if (OCUPADOS.includes(c)) {
        b.classList.add('mal');
        b.textContent = 'En uso';
        return setTimeout(() => { b.classList.remove('mal'); if (escuchando) b.textContent = 'Pulsa la combinación'; }, 900);
      }
      poner({ [clave]: c });
      parar();
    };
    b.onclick = () => {
      if (escuchando) return parar();
      escuchando = true;
      b.classList.add('escuchando');
      b.textContent = 'Pulsa la combinación';
      addEventListener('keydown', oir, true);
      addEventListener('blur', parar);
    };
    const quitar = botonIcono('', 'Quitar atajo', 'M7 7l10 10M17 7L7 17', () => poner({ [clave]: '' }));
    alCambiar(c => { quitar.hidden = !c[clave]; if (!escuchando) pintar(); });
    return el('div', { className: 'teclas' }, b, quitar);
  },
  cookies() {
    const b = el('button', { className: 'caja elegir' }, 'Ver', dibujo(D.punta));
    b.popoverTargetElement = $('cookies');
    return b;
  },
  si(clave, nombre) {
    const b = el('button', { role: 'switch', className: 'llave', ariaLabel: nombre }, el('i'));
    b.onclick = () => poner({ [clave]: b.ariaChecked !== 'true' });
    alCambiar(c => { b.ariaChecked = c[clave]; });
    return b;
  },
  num(clave, nombre, { min, max, paso = 1, factor = 1, unidad = '' }) {
    const i = el('input', { inputMode: 'decimal', ariaLabel: nombre }), caja = el('label', { className: 'caja corta' }, i, unidad);
    i.onchange = () => {
      const n = +i.value.trim().replace(',', '.');
      const bien = i.value.trim() && n >= min && n <= max;
      caja.classList.toggle('mal', !bien);
      if (bien) poner({ [clave]: Math.round(n * factor) });
    };
    i.onkeydown = e => { if (e.key === 'Enter') i.blur(); };
    alCambiar(c => { if (document.activeElement !== i && !caja.matches('.mal')) i.value = String(c[clave] / factor).replace('.', ','); });
    return caja;
  },
  des(clave, nombre, { min, max, paso, unidad, minimo }) {
    const i = el('input', { type: 'range', min, max, step: paso, ariaLabel: nombre }), v = el('output');
    const ver = () => { v.textContent = `${i.value} ${unidad}`; i.style.setProperty('--p', (i.value - min) / (max - min || 1) * 100 + '%'); };
    i.oninput = ver;
    i.onchange = () => poner({ [clave]: +i.value });
    alCambiar(c => { if (!i.matches(':active')) { if (minimo) i.min = min = minimo(c); i.value = c[clave]; ver(); } });
    return el('div', { className: 'desliza' }, i, v);
  },
  op(clave, nombre, { opciones }) {
    const id = 'op-' + clave, t = el('span'), m = el('div', { id, className: 'opciones', popover: 'auto' });
    const b = el('button', { className: 'caja elegir', ariaLabel: nombre }, t, dibujo('M7 10l5 5 5-5'));
    b.popoverTargetElement = m;
    b.style.anchorName = m.style.positionAnchor = '--' + id;
    for (const [v, n] of Object.entries(opciones)) {
      const o = el('button', { role: 'menuitemradio' }, n, dibujo('M5 12l5 5 9-10'));
      o.onclick = () => { poner({ [clave]: v }); m.hidePopover(); };
      m.append(o);
      alCambiar(c => { o.ariaChecked = String(c[clave]) === v; });
    }
    alCambiar(c => { t.textContent = opciones[c[clave]] || 'Personalizado'; });
    return el('div', {}, b, m);
  },
  carpeta(clave) {
    const t = el('span', { className: 'ruta-carpeta' }), defecto = el('button', { className: 'caja elegir' }, 'Predeterminada'), cambiar = el('button', { className: 'caja elegir' }, 'Cambiar');
    defecto.onclick = () => enviar('bajada', { que: 'carpeta_defecto' });
    cambiar.onclick = () => enviar('bajada', { que: 'carpeta_elegir' });
    alCambiar(c => { t.textContent = c[clave] || 'Descargas'; t.dataset.globo = c[clave]; defecto.hidden = !c[clave]; });
    return el('span', { className: 'controles-carpeta' }, t, defecto, cambiar);
  },
  ver_bajadas() {
    const b = el('button', { className: 'caja elegir' }, 'Ver');
    b.onclick = () => enviar('bajada', { que: 'todas' });
    return b;
  },
  txt(clave, nombre) {
    const i = el('input', { spellcheck: false, ariaLabel: nombre }), caja = el('label', { className: 'caja' }, i);
    i.onchange = () => {
      const bien = /^https?:\/\/[^\s/]+\.[^\s]+$/.test(i.value.trim());
      caja.classList.toggle('mal', !bien);
      if (bien) poner({ [clave]: i.value.trim() });
    };
    alCambiar(c => { if (document.activeElement !== i) i.value = c[clave]; });
    return caja;
  },
  borrar(orden) {
    const b = el('button', { className: 'caja elegir' }, 'Borrar');
    const calma = () => { b.textContent = 'Borrar'; };
    b.onclick = () => {
      if (b.textContent === 'Borrar') { b.textContent = 'Pulsa otra vez para borrar'; return setTimeout(calma, 4000); }
      enviar(orden);
      b.textContent = 'Borrado';
      setTimeout(calma, 1500);
    };
    return b;
  },
  lista(clave, nombre) {
    const fichas = el('div', { className: 'fichas' }), i = el('input', { placeholder: 'Añadir sitio', spellcheck: false, ariaLabel: nombre });
    const caja = el('label', { className: 'caja' }, i);
    i.oninput = () => caja.classList.remove('mal');
    i.onkeydown = e => {
      if (e.key !== 'Enter') return;
      const s = i.value.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/^www\./, '').split('/')[0];
      if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(s)) return caja.classList.add('mal');
      i.value = '';
      poner({ [clave]: [...new Set([...modo.cfg[clave], s])] });
    };
    alCambiar(c => fichas.replaceChildren(...c[clave].map(s => {
      const b = el('button', { ariaLabel: 'Quitar ' + s }, dibujo('M7 7l10 10M17 7L7 17'));
      b.onclick = () => poner({ [clave]: modo.cfg[clave].filter(x => x !== s) });
      return el('span', {}, s, b);
    })));
    return el('div', { className: 'sitios' }, caja, fichas);
  },
  tecla: (combo) => el('span', { className: 'teclas' }, ...combo.split(' ').map(t => el('kbd', {}, t))),
};

function selectorPantallas() {
  const todas = el('button', { role: 'radio' }), mapa = el('div', { className: 'mapa' }), nombre = el('span', { className: 'nombre' });
  const quitar = el('button', { className: 'caja elegir' }, 'Restablecer');
  const caja = el('div', { className: 'pantallas' }, el('div', { className: 'elige' }, todas, mapa), el('div', { className: 'ajuste' }, nombre, quitar));
  const elegir = id => { paraPantalla = id; refrescar(); };
  const dibujar = (b, id) => {
    const c = enPantalla(id);
    b.className = ['pantalla', c.derecha && 'der', c.arriba && 'sup', c.contraida && 'min', c.ocultar && 'oc', id && propia(id) && 'propia'].filter(Boolean).join(' ');
    b.ariaChecked = pantallaElegida() === id;
    b.onclick = () => elegir(id);
    return b;
  };
  todas.append(el('b'), el('u'), el('span', {}, 'Todas'));
  quitar.onclick = () => { const id = paraPantalla = pantallaElegida(); enviar('ajuste', { pantalla: id, valores: null }); };
  alCambiar(() => {
    const l = modo.pantallas, id = pantallaElegida();
    caja.hidden = l.length < 2 && !propia(modo.pantalla);
    const x = Math.min(...l.map(p => p.x)), y = Math.min(...l.map(p => p.y));
    const ancho = Math.max(...l.map(p => p.x + p.ancho)) - x, alto = Math.max(...l.map(p => p.y + p.alto)) - y;
    mapa.style.aspectRatio = ancho / alto;
    mapa.style.setProperty('--forma', ancho / alto);
    while (mapa.children.length > l.length) mapa.lastChild.remove();
    l.forEach((p, i) => {
      const b = mapa.children[i] ?? mapa.appendChild(el('button', { role: 'radio' }, el('b'), el('u'), el('span')));
      b.lastChild.textContent = b.ariaLabel = p.nombre;
      Object.assign(b.style, { left: (p.x - x) / ancho * 100 + '%', top: (p.y - y) / alto * 100 + '%', width: p.ancho / ancho * 100 + '%', height: p.alto / alto * 100 + '%' });
      dibujar(b, p.id);
    });
    dibujar(todas, '');
    nombre.textContent = l.find(p => p.id === id)?.nombre ?? 'Todas las pantallas';
    quitar.style.visibility = id && propia(id) ? '' : 'hidden';
  });
  return caja;
}

function diseno() {
  const caja = el('div', { className: 'disenos' });
  for (const [nombre, clase, valores] of [
    ['Barra única', 'unica', { arriba: false, contraida: false }],
    ['Barra superior', 'multiple', { arriba: true, contraida: false }],
    ['Contraída', 'contraida', { arriba: true, contraida: true }],
  ]) {
    const b = el('button', { role: 'radio' }, el('i', { className: clase }, el('b'), el('b'), el('b')), nombre);
    b.onclick = () => poner(valores);
    alCambiar(c => { b.ariaChecked = c.arriba === valores.arriba && c.contraida === valores.contraida; });
    caja.append(b);
  }
  return caja;
}

function editorCss() {
  const t = el('textarea', { spellcheck: false, ariaLabel: 'CSS', value: $('propio').textContent });
  let espera;
  t.oninput = () => {
    $('propio').textContent = t.value;
    clearTimeout(espera);
    espera = setTimeout(() => enviar('estilo', { css: t.value }), 500);
  };
  return t;
}

function filaAjuste([tipo, clave, nombre, extra = {}]) {
  if (tipo === 'pantallas') return selectorPantallas();
  if (tipo === 'diseno') return diseno();
  if (tipo === 'css') return editorCss();
  if (tipo === 'extensiones') return listaExtensiones();
  if (tipo === 'bitwarden') return seccionBitwarden();
  if (tipo === 'claves') return seccionClaves();
  if (tipo === 'nube') return seccionNube();
  if (tipo === 'ia') return filaIa();
  if (tipo === 'playwright') return filaPlaywright();
  if (tipo === 'permisos') return seccionPermisos();
  if (tipo === 'importar') return seccionImportar();
  if (tipo === 'webs') return seccionWebs();
  if (tipo === 'editor') return editorColor();
  const texto = el('span', { className: 'nombre' }, tipo === 'tecla' ? clave : tipo === 'version' ? 'Majin ' + modo.version.actual : nombre);
  if (extra.reinicio) {
    const aviso = el('small', { hidden: true }, 'Al reiniciar');
    texto.append(aviso);
    alCambiar(c => { aviso.hidden = c[clave] === modo.inicial[clave]; });
  }
  const f = el('div', { className: 'ajuste ' + tipo }, texto, tipo === 'tecla' ? CONTROLES.tecla(nombre) : CONTROLES[tipo](clave, nombre, extra));
  if (extra.visible) alCambiar(c => { f.hidden = !extra.visible(c); });
  return f;
}

function abrirSeccion(n) {
  seccion = n;
  refrescos = [];
  const [titulo, , grupos] = SECCIONES[n];
  $('contenido').replaceChildren(el('h1', {}, titulo), ...Object.entries(grupos).map(([g, filas]) =>
    el('section', {}, el('h2', {}, g), el('div', { className: 'tarjeta' }, ...filas.map(f => filaAjuste(f))))));
  $('contenido').scrollTop = 0;
  [...$('secciones').children].forEach((b, i) => { b.ariaCurrent = i === n ? 'page' : null; });
}

function pintarAjustes(e, antes) {
  // Solo si algo cambió, para no deshacer lo que se está arrastrando.
  const cambia = JSON.stringify(antes) !== JSON.stringify(e.cfg), pantallas = JSON.stringify([e.pantallas, e.pantalla, e.version, e.predeterminado]), otras = pantallas !== pantallasVistas;
  pantallasVistas = pantallas;
  if (cambia) tema(e.cfg);
  const url = e.pestanas.find(p => p.activa)?.url ?? '', cual = esPropia(url) ? url : '', otra = cual !== hoja;
  if (otra && hoja) {
    soltarRecortes();
    cerrarMonitor();
    cerrarHistorial();
    cerrarPaginaDescargas();
    cerrarMarcadores();
    $('contenido').replaceChildren();
    refrescos = [];
  }
  hoja = cual;
  $('pagina').hidden = !cual;
  $('pagina').classList.toggle('monitor', ['majin:procesos', 'majin:historial', 'majin:marcadores', 'majin:descargas'].includes(cual));
  if (otra && cual === 'majin:procesos') abrirMonitor();
  else if (otra && cual === 'majin:historial') abrirHistorial();
  else if (otra && cual === 'majin:descargas') abrirPaginaDescargas();
  else if (otra && cual === 'majin:marcadores') abrirMarcadores();
  else if (otra && cual) {
    if (!$('secciones').children.length)
      $('secciones').append(...SECCIONES.map(([t, d], i) => { const b = el('button', {}, dibujo(d), t); b.onclick = () => abrirSeccion(i); return b; }));
    abrirSeccion(seccion);
  } else if (cambia || otras) {
    refrescar();
  }
}
