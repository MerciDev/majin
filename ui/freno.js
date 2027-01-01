// Ventanas que nadie ha pedido. No mira a qué dominio van, sino qué se ha pulsado de verdad y quién aprovecha ese clic.
(({ activo, sitios, clave }) => {
  const VALE = 5000, DE_VUELTA = 3000, cual = v => /^https?:/.test(v);
  const PULSABLE = 'a[href],area[href],button,input,select,textarea,label,summary,[onclick],[role=button],[role=link],[role=menuitem],[role=tab],[role=option],[role=checkbox],[role=switch]';
  // Lo que dejan React, Vue, Svelte, Angular o jQuery en los elementos que atienden desde arriba.
  const MARCAS = /^(__react|__preact|_react|__on|__click|__svelte|__vue|_vei|__ng|__zone_symbol__|jQuery|jsaction)/;
  const { apply, ownKeys } = Reflect, reloj = performance.now.bind(performance), ahora = () => performance.timeOrigin + reloj(), estilo = getComputedStyle, deEvento = Object.getOwnPropertyDescriptor(window, 'event')?.get;
  const padre = (() => { try { return parent !== self && parent.location.href ? parent : null; } catch { return null; } })();
  const mio = { gesto: null, abierta: null, veces: 0 };
  // Páginas que fabrica la propia web: dentro pueden llevar un salto al anuncio, cosa que no hace un PDF.
  const fabricadas = padre?.[clave]?.fabricadas ?? new Set();
  const enMarcoAjeno = () => { try { return !top.location.href; } catch { return true; } };

  // «www.tienda.co.uk» → «tienda.co.uk».
  const base = u => {
    try {
      const h = new URL(u, document.baseURI).hostname, p = h.split('.');
      return /^[\d.]+$|:/.test(h) ? h : p.slice(p.length > 2 && p.at(-1).length === 2 && /^(co|com|org|net|gob|gov|edu|ac)$/.test(p.at(-2)) ? -3 : -2).join('.');
    } catch { return ''; }
  };
  const lugar = () => cual(location.href) || !padre ? base(location.href) : padre[clave]?.lugar() ?? '';
  const vigila = () => {
    if (!activo) return false;
    const h = (top === self ? location.hostname : (location.ancestorOrigins?.[location.ancestorOrigins.length - 1] ?? '').replace(/^\w+:\/\/|:\d+$/g, '')).replace(/^www\./, '');
    return !sitios.some(s => h === s || h.endsWith('.' + s));
  };
  const avisar = u => {
    const t = 'frenada:' + String(u).slice(0, 2000);
    if (top === self) window.ipc?.postMessage(t); else top.postMessage(clave + t, '*');
  };

  // Una capa que tapa casi todo y no enseña nada.
  const esCapa = e => {
    if (!(e instanceof Element) || e === document.body || e === document.documentElement || /^(IMG|VIDEO|CANVAS|IFRAME|OBJECT|EMBED)$/.test(e.tagName)) return false;
    const c = e.getBoundingClientRect(), s = estilo(e);
    return c.width > innerWidth * .6 && c.height > innerHeight * .6 && !e.innerText?.trim() && !e.querySelector('img,video,canvas,svg,iframe,input,button') && s.backgroundImage === 'none' && (/, 0(\.\d+)?\)$|^transparent$/.test(s.backgroundColor) || s.opacity < .1);
  };
  const mirar = e => {
    if (!e.isTrusted) return;
    if (e.type !== 'click') mio.veces++;
    if (e.type === 'keydown') {
      const a = document.activeElement;
      mio.gesto = { t: ahora(), sirve: true, enlace: a?.closest?.('a[href]')?.href, capa: null, marcas: true };
      return;
    }
    const camino = e.composedPath().filter(x => x instanceof Element && x !== document.body && x !== document.documentElement), capa = esCapa(camino[0]) ? camino[0] : null;
    const pulsable = camino.find(x => x.matches(PULSABLE)), mano = () => camino[0] && estilo(camino[0]).cursor === 'pointer' && estilo(document.body).cursor !== 'pointer';
    const enlace = camino.find(x => x.matches('a[href],area[href]'));
    const hasta = pulsable ? camino.indexOf(pulsable) + 1 : camino.length;
    mio.gesto = { t: ahora(), sirve: !capa && !!(pulsable || mano()), enlace: enlace?.href, capa, marcas: camino.slice(0, hasta).some(x => x.hasAttribute('jsaction') || ownKeys(x).some(k => MARCAS.test(typeof k === 'symbol' ? k.description : k))) };
    // El propio enlace es la trampa: transparente y encima de todo.
    if (e.type === 'click' && capa && enlace && base(enlace.href) !== lugar() && vigila()) {
      e.preventDefault();
      e.stopImmediatePropagation();
      frenar(enlace.href);
    }
  };
  for (const t of ['pointerdown', 'click', 'keydown']) addEventListener(t, mirar, true);

  const gesto = () => { const a = mio.gesto, b = padre?.[clave]?.gesto(); return a && b ? a.t >= b.t ? a : b : a ?? b; };
  const evento = () => { try { return (deEvento && apply(deEvento, window, [])) ?? padre?.[clave]?.evento(); } catch { return undefined; } };
  const deTodo = e => { const c = e.currentTarget; return !!c && (c.window === c || c.nodeType === 9 || c === c.ownerDocument?.body || c === c.ownerDocument?.documentElement); };
  // El sitio del guion que abre, si es ajeno a la página y no el que sirve la aplicación entera.
  const ajeno = () => {
    const l = [...new Set((String(new Error().stack).match(/https?:\/\/[^\s)]+/g) ?? []).map(base))];
    if (l.length !== 1 || l[0] === lugar()) return '';
    return [...document.querySelectorAll('script[src],link[rel=stylesheet]')].filter(x => base(x.src || x.href) === l[0]).length > 1 ? '' : l[0];
  };
  const permitir = (destino, rasgos) => {
    if (!vigila()) return true;
    let u;
    try { u = new URL(destino || 'about:blank', document.baseURI).href; } catch { return true; }
    const fabricada = fabricadas.has(u.split('#')[0]), conTamano = /\b(width|height|popup)\b/i.test(rasgos);
    // Un archivo hecho por la propia web u otra aplicación.
    if (!cual(u) && !fabricada && !/^(about|javascript|data):/.test(u)) return true;
    if (fabricada && enMarcoAjeno()) return false;
    const g = gesto(), blanco = !cual(u), va = blanco ? '' : base(u), reciente = !!g && ahora() - g.t < VALE;
    if (!(navigator.userActivation?.isActive ?? reciente)) return false;
    if (va === lugar()) return true;
    // Nadie pide una ventana en la que no cabe nada si no es para esconderla.
    if (/\b(width|height)\s*=\s*[1-9]?\d\b(?!\s*%)/i.test(rasgos)) return false;
    // Se ha pulsado dentro de un marco ajeno: solo vale para lo de ese marco, como un botón de inicio de sesión.
    if (!reciente) return !blanco && [...document.querySelectorAll('iframe[src]')].some(m => base(m.src) === va);
    const e = evento(), raton = e?.isTrusted && /^(pointer|mouse|touch|click|auxclick)/.test(e.type), global = raton && deTodo(e);
    // Antes de soltar el botón nadie ha pulsado nada todavía.
    if (raton && /^(pointerdown|mousedown|touchstart)$/.test(e.type)) return false;
    if (!g.sirve) return false;
    if (global && (e.eventPhase !== 3 || !g.marcas)) return false;
    const de = ajeno(), enlace = g.enlace && cual(g.enlace) && g.enlace.split('#')[0] !== location.href.split('#')[0] ? base(g.enlace) : '';
    // Se ha pulsado un enlace y se abre otra cosa.
    if (enlace && !blanco && enlace !== va && (enlace !== lugar() || de)) return false;
    return !(de && de !== va && (global || !conTamano));
  };
  const anotar = () => { mio.abierta = { t: ahora(), veces: mio.veces }; };
  const frenar = u => {
    anotar();
    gesto()?.capa?.style.setProperty('display', 'none', 'important');
    let d = u;
    try { d = new URL(u, document.baseURI).href; } catch {}
    if (cual(d)) avisar(d);
  };
  // Una ventana de mentira: sin ella, muchas lo reintentan o se van ellas al anuncio.
  const falsa = () => {
    const nada = () => {}, w = { closed: false, opener: window, name: '', length: 0, focus: nada, blur: nada, postMessage: nada, moveTo: nada, resizeTo: nada, addEventListener: nada, removeEventListener: nada, document: document.implementation.createHTMLDocument('') };
    w.close = () => { w.closed = true; };
    w.location = { href: 'about:blank', assign: nada, replace: nada, reload: nada };
    return w.self = w.window = w;
  };

  // Con Proxy siguen pareciendo las del navegador.
  const envolver = (de, nombre, f) => { const v = de?.[nombre]; if (typeof v === 'function') de[nombre] = new Proxy(v, { apply: (o, este, args) => f(este, args, () => apply(o, este, args)) }); };
  const fuera = t => !!t && !/^_(self|top|parent)$/i.test(t);
  const juzgar = (u, seguir, si) => { if (!si || permitir(u, '')) { if (si) anotar(); return seguir(); } frenar(u); };
  envolver(window, 'open', (_, [u, nombre, rasgos], seguir) => {
    if (/^_(self|top|parent)$/i.test(nombre ?? '')) return seguir();
    if (permitir(u, String(rasgos ?? ''))) { anotar(); return seguir(); }
    frenar(u ?? '');
    return falsa();
  });
  envolver(URL, 'createObjectURL', (_, [b], seguir) => { const u = seguir(); if (typeof b?.type === 'string' && /^$|html|xml|svg/i.test(b.type)) fabricadas.add(u); return u; });
  envolver(URL, 'revokeObjectURL', (_, [u], seguir) => { fabricadas.delete(String(u)); return seguir(); });
  const enlaceFuera = (e, teclas) => /^(A|AREA)$/.test(e?.tagName) && !!e.href && (fuera(e.target || document.querySelector('base[target]')?.target) || !!teclas);
  envolver(HTMLElement.prototype, 'click', (e, _, seguir) => juzgar(e?.href, seguir, enlaceFuera(e)));
  envolver(EventTarget.prototype, 'dispatchEvent', (e, [ev], seguir) => ev?.type === 'click' ? juzgar(e?.href, () => seguir() ?? true, enlaceFuera(e, ev.ctrlKey || ev.metaKey || ev.shiftKey)) ?? true : seguir());
  for (const n of ['submit', 'requestSubmit']) envolver(HTMLFormElement.prototype, n, (f, _, seguir) => juzgar(f?.action, seguir, fuera(f?.getAttribute?.('target'))));

  if (top === self) {
    // Abre la web en otra pestaña y convierte esta en el anuncio.
    window.navigation?.addEventListener('navigate', e => {
      const a = mio.abierta;
      if (!a || !e.cancelable || e.userInitiated || e.formData || ahora() - a.t > DE_VUELTA || a.veces !== mio.veces || !cual(e.destination.url) || base(e.destination.url) === lugar() || !vigila()) return;
      e.preventDefault();
      avisar(e.destination.url);
    });
    addEventListener('message', e => {
      if (typeof e.data !== 'string' || !e.data.startsWith(clave)) return;
      e.stopImmediatePropagation();
      if (vigila()) window.ipc?.postMessage(e.data.slice(clave.length));
    }, true);
  }
  Object.defineProperty(window, clave, { value: Object.freeze({ gesto, evento, lugar, fabricadas, poner: (a, s) => { [activo, sitios] = [a, s]; } }) });
})("AJUSTES");
