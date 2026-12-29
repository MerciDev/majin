// Modo lectura: el artículo de la página, limpio y encima de ella. Llamarlo otra vez lo cierra. Devuelve si hay artículo.
(gusto => {
  if (window.__majinLeer) { window.__majinLeer(); return true; }
  const RUIDO = /(^|[-_ ])(share|sharing|social|related|relacionad\w*|recommend\w*|promo\w*|comments?|comentarios?|disqus|newsletter|boletin|sidebar|sponsor\w*|ads?|advert\w*|publicidad|cookies?|banner|breadcrumbs?|toc|paywall|subscri\w*|suscri\w*|outbrain|taboola|editsection|noprint|navbox|metadata|hatnote)([-_ ]|$)/i;
  const FUERA = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'NAV', 'ASIDE', 'FOOTER', 'FORM', 'BUTTON', 'INPUT', 'SELECT', 'TEXTAREA', 'IFRAME', 'OBJECT', 'EMBED', 'SVG', 'CANVAS', 'VIDEO', 'AUDIO', 'DIALOG', 'LINK', 'META']);
  const BLOQUES = new Set(['P', 'H2', 'H3', 'H4', 'H5', 'H6', 'UL', 'OL', 'LI', 'DL', 'DT', 'DD', 'BLOCKQUOTE', 'PRE', 'FIGURE', 'FIGCAPTION', 'TABLE', 'THEAD', 'TBODY', 'TFOOT', 'TR', 'TD', 'TH', 'CAPTION', 'HR']);
  const LINEA = new Set(['A', 'B', 'STRONG', 'I', 'EM', 'CODE', 'KBD', 'SAMP', 'SUB', 'SUP', 'S', 'DEL', 'INS', 'MARK', 'Q', 'CITE', 'BR', 'SMALL', 'ABBR', 'TIME']);
  const letras = e => e.textContent.replace(/\s+/g, ' ').trim();
  const marcas = e => `${e.id} ${typeof e.className === 'string' ? e.className : ''}`;
  const enlazado = e => { const n = letras(e).length; return n ? [...e.querySelectorAll('a')].reduce((s, a) => s + letras(a).length, 0) / n : 0; };
  const oculto = e => e.hidden || e.ariaHidden === 'true' || !e.checkVisibility({ visibilityProperty: true });

  // Gana lo que reúne más párrafos de verdad, con pocos enlaces.
  const puntos = new Map();
  const suma = (e, n) => { if (e && e !== document.documentElement) puntos.set(e, (puntos.get(e) ?? 0) + n); };
  for (const p of document.querySelectorAll('p, pre, blockquote, td, div, section')) {
    if (/^(DIV|SECTION|TD)$/.test(p.tagName) && ![...p.childNodes].some(n => n.nodeType === 3 && n.data.trim().length > 60)) continue;
    const t = letras(p);
    if (t.length < 25 || p.closest('nav, aside, footer, form, dialog') || oculto(p)) continue;
    const n = (1 + (t.match(/[,;]/g)?.length ?? 0) / 2 + Math.min(t.length / 100, 4)) * (1 - enlazado(p));
    suma(/^(DIV|SECTION)$/.test(p.tagName) ? p : p.parentElement, n);
    suma(p.parentElement?.parentElement, n / 2);
    suma(p.parentElement?.parentElement?.parentElement, n / 4);
  }
  const vale = e => puntos.get(e) * (1 - enlazado(e)) * (RUIDO.test(marcas(e)) ? .2 : 1) * (e.matches('article, main, [itemprop=articleBody], [role=main]') ? 1.3 : 1);
  let mejor = [...puntos.keys()].sort((a, b) => vale(b) - vale(a))[0];
  if (!mejor) return false;
  // Un artículo partido en trozos: lo que los junta.
  const parrafos = e => [...e.querySelectorAll('p')].filter(p => letras(p).length > 80 && !p.closest('nav, aside, footer, form') && !oculto(p)).length;
  for (let e = mejor.parentElement; e && e !== document.documentElement; e = e.parentElement) {
    if (e.tagName === 'ARTICLE' || e.matches('[itemprop=articleBody]') || parrafos(e) > parrafos(mejor) * (e === document.body ? 1.6 : 1.4)) mejor = e;
    if (e.tagName === 'ARTICLE') break;
  }

  const crea = (t, p = {}, ...h) => { const e = Object.assign(document.createElement(t), p); e.append(...h); return e; };
  const direccion = u => { try { const d = new URL(u, document.baseURI); return /^https?:$/.test(d.protocol) ? d.href : ''; } catch { return ''; } };
  const imagen = i => {
    const lista = i.dataset.srcset || (!i.currentSrc && i.srcset) || '';
    const src = (i.naturalWidth > 2 && i.currentSrc) || i.dataset.src || i.dataset.original || i.dataset.lazySrc || lista.split(/,\s+/).at(-1)?.trim().split(/\s+/)[0] || i.currentSrc || i.src;
    const ancho = i.naturalWidth > 2 ? i.naturalWidth : +i.getAttribute('width') || 999;
    if (!src || ancho < 120 || (!/^data:image\//.test(src) && !direccion(src))) return null;
    return crea('img', { src: /^data:/.test(src) ? src : direccion(src), alt: i.alt, loading: 'lazy' });
  };
  let titular = '';
  // Copia solo lo que se lee, sin clases, estilos ni guiones.
  function copia(de, a) {
    for (const n of de.childNodes) {
      if (n.nodeType === 3) { if (n.data.trim() || (a.lastChild && /^(P|LI|A|TD|TH|EM|STRONG|B|I|FIGCAPTION|PRE|CODE|H\d|DD|DT|BLOCKQUOTE)$/.test(a.tagName))) a.append(n.data); continue; }
      if (n.nodeType !== 1) continue;
      const t = n.tagName.toUpperCase();
      if (t === 'IMG') { const i = imagen(n); if (i) a.append(i); continue; }
      if (FUERA.has(t) || (t !== 'BR' && t !== 'SOURCE' && oculto(n)) || /^(navigation|complementary|banner|contentinfo|search|dialog|button)$/.test(n.getAttribute('role') ?? '')) continue;
      const texto = letras(n);
      if (RUIDO.test(marcas(n)) && texto.length < letras(mejor).length / 2) continue;
      if (t === 'H1' || (/^H[23]$/.test(t) && titular && texto === titular)) { if (texto !== titular) a.append(crea('h2', { textContent: texto })); continue; }
      // Listas de enlaces a otras noticias.
      if (/^(UL|OL|DIV|SECTION)$/.test(t) && n.querySelectorAll('a').length > 2 && enlazado(n) > .75 && !n.querySelector('p')) continue;
      if (t === 'A') {
        const href = n.getAttribute('href')?.startsWith('#') ? '' : direccion(n.getAttribute('href') ?? '');
        if (href && texto) { const e = crea('a', { href }); copia(n, e); a.append(e); } else copia(n, a);
      } else if (BLOQUES.has(t) || LINEA.has(t)) {
        const e = crea(t);
        if (t === 'TD' || t === 'TH') { e.colSpan = n.colSpan; e.rowSpan = n.rowSpan; }
        if (t === 'OL' && n.start !== 1) e.start = n.start;
        copia(n, e);
        if (e.textContent.trim() || e.querySelector('img') || t === 'BR' || t === 'HR' || t === 'TD') a.append(e);
      } else {
        const suelto = [...n.childNodes].some(x => x.nodeType === 3 && x.data.trim()), bloque = !/^inline/.test(getComputedStyle(n).display);
        if (bloque && suelto && !n.querySelector('p, div, ul, ol, table, h2, h3')) { const e = crea('p'); copia(n, e); a.append(e); } else copia(n, a);
      }
    }
  }
  const meta = (...l) => l.map(n => document.querySelector(`meta[property="${n}"], meta[name="${n}"]`)?.content?.trim()).find(Boolean) ?? '';
  const h1 = [...document.querySelectorAll('h1')].filter(h => letras(h).length > 3 && !oculto(h));
  titular = letras((mejor.querySelector('h1') && h1.find(h => mejor.contains(h))) || (h1.length === 1 ? h1[0] : document.createElement('i'))) || (meta('og:title', 'twitter:title') || document.title).replace(/^(.{12,}?)\s+[|–—]\s.*$/, '$1');
  const cuerpo = crea('article');
  copia(mejor, cuerpo);
  const total = letras(cuerpo);
  if (total.length < 500 || cuerpo.querySelectorAll('p, pre, br').length < 2) return false;
  // La foto de portada suele estar fuera del texto.
  if (!cuerpo.querySelector('img')) { const u = direccion(meta('og:image')); if (u) cuerpo.prepend(crea('img', { src: u, alt: '' })); }
  const autor = meta('author', 'article:author'), dia = new Date(meta('article:published_time') || document.querySelector('article time[datetime], time[datetime]')?.dateTime || NaN);
  const minutos = Math.max(1, Math.round(total.split(' ').length / 220));
  const datos = [/^https?:/.test(autor) ? '' : autor, isNaN(dia) ? '' : dia.toLocaleDateString('es', { day: 'numeric', month: 'long', year: 'numeric' }), location.hostname.replace(/^www\./, ''), `${minutos} min`].filter(Boolean);

  const NS = 'http://www.w3.org/2000/svg';
  const boton = (nombre, d, accion) => {
    const s = document.createElementNS(NS, 'svg'), p = document.createElementNS(NS, 'path');
    s.setAttribute('viewBox', '0 0 24 24'); p.setAttribute('d', d); s.append(p);
    const b = crea('button', { ariaLabel: nombre, title: nombre, type: 'button' }, s);
    b.onclick = accion;
    return b;
  };
  const FONDOS = ['oscuro', 'negro', 'crema', 'claro'];
  let [tam, letra, fondo, ancho] = [gusto.tam, gusto.letra, gusto.fondo, gusto.ancho];
  const caja = crea('majin-lectura', { popover: 'manual', tabIndex: -1 }), dentro = caja.attachShadow({ mode: 'open' });
  const pagina = crea('main', { lang: document.documentElement.lang }, crea('h1', { textContent: titular }), crea('p', { className: 'datos', textContent: datos.join(' · ') }), cuerpo);
  const barra = crea('nav', {},
    boton('Letra más pequeña', 'M4 18l5-12 5 12M5.8 14h6.4M16 12h5', () => pon(() => { tam = Math.max(14, tam - 2); })),
    boton('Letra más grande', 'M3 18l5-12 5 12M4.8 14h6.4M18.5 9.5v5M16 12h5', () => pon(() => { tam = Math.min(34, tam + 2); })),
    boton('Tipo de letra', 'M5 7V5h14v2M12 5v14M9 19h6', () => pon(() => { letra = letra === 'serif' ? 'sans' : 'serif'; })),
    boton('Ancho', 'M3 12h18M7 8l-4 4 4 4M17 8l4 4-4 4', () => pon(() => { ancho = ancho >= 80 ? 50 : ancho + 15; })),
    boton('Fondo', 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 3v18M12 8h7.5M12 13h8.5M12 18h5.5', () => pon(() => { fondo = FONDOS[(FONDOS.indexOf(fondo) + 1) % 4]; })),
    boton('Cerrar', 'M6 6l12 12M18 6L6 18', () => cerrar()));
  const hoja = new CSSStyleSheet();
  hoja.replaceSync(`
    :host { font-size: 16px; }
    * { box-sizing: border-box; }
    main { max-width: calc(var(--ancho) * 1ch); margin: 0 auto; padding: 72px 24px 120px; font: var(--tam)/1.65 var(--letra); overflow-wrap: break-word; }
    h1 { margin: 0 0 .5em; font-size: 1.75em; line-height: 1.2; text-wrap: balance; }
    h2, h3, h4, h5, h6 { margin: 1.8em 0 .6em; line-height: 1.3; font-size: 1.15em; } h2 { font-size: 1.35em; }
    .datos { margin: 0 0 2em; font: 14px/1.5 system-ui, sans-serif; opacity: .65; }
    p, ul, ol, dl, blockquote, pre, figure, table { margin: 0 0 1.1em; }
    li { margin-bottom: .4em; } li > :is(p, ul, ol) { margin-bottom: .4em; }
    a { color: var(--enlace); text-underline-offset: 3px; text-decoration-thickness: 1px; }
    img { display: block; max-width: 100%; height: auto; margin: 0 auto 1.1em; border-radius: 10px; }
    p > img, a > img { margin-block: .6em; }
    figcaption { margin-top: -.5em; font-size: .8em; opacity: .7; text-align: center; }
    blockquote { padding-left: 1em; border-left: 3px solid var(--enlace); opacity: .9; }
    pre { padding: 14px 16px; overflow-x: auto; background: var(--velo); border-radius: 10px; } pre, code, kbd, samp { font-family: ui-monospace, Consolas, monospace; font-size: .88em; } pre code { font-size: 1em; }
    table { display: block; overflow-x: auto; border-collapse: collapse; font-size: .85em; } td, th { padding: 6px 10px; border: 1px solid var(--velo-alto); text-align: start; }
    hr { margin: 2em 0; border: 0; border-top: 1px solid var(--velo-alto); }
    nav { position: fixed; top: 14px; right: 26px; display: flex; gap: 2px; padding: 4px; background: var(--fondo); border: 1px solid var(--velo-alto); border-radius: 12px; opacity: .55; transition: opacity .15s; }
    nav:is(:hover, :focus-within) { opacity: 1; }
    button { display: grid; place-items: center; width: 34px; height: 34px; padding: 0; color: inherit; background: none; border: 0; border-radius: 8px; cursor: pointer; } button:hover { background: var(--velo); }
    :is(button, a):focus-visible { outline: 2px solid var(--enlace); }
    svg { width: 18px; height: 18px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
    @media (prefers-reduced-motion: reduce) { nav { transition: none; } }`);
  dentro.adoptedStyleSheets = [hoja];
  dentro.append(pagina, barra);
  const COLORES = { oscuro: ['#1d1e22', '#dcdce0', '#8ab8ff', 'dark'], negro: ['#000', '#c8c8cc', '#8ab8ff', 'dark'], crema: ['#f6eedb', '#43382a', '#8a4b14', 'only light'], claro: ['#fff', '#1e1e20', '#1558c0', 'only light'] };
  const fijo = (e, estilos) => { for (const [k, v] of Object.entries(estilos)) e.style.setProperty(k, v, 'important'); };
  function pinta() {
    const [f, t, e, esquema] = COLORES[fondo];
    fijo(caja, { '--fondo': f, '--enlace': e, '--velo': `color-mix(in srgb, ${t} 9%, transparent)`, '--velo-alto': `color-mix(in srgb, ${t} 20%, transparent)`, '--tam': tam + 'px', '--ancho': ancho, '--letra': letra === 'serif' ? 'Georgia, Charter, serif' : 'system-ui, sans-serif', color: t, background: f, 'color-scheme': esquema });
  }
  function pon(f) { f(); pinta(); window.ipc?.postMessage(`lectura:${tam},${letra},${fondo},${ancho}`); }
  // La página no puede cambiarle el sitio ni el tamaño.
  fijo(caja, { all: 'initial', display: 'block', position: 'fixed', inset: '0', margin: '0', padding: '0', border: '0', width: '100%', height: '100%', 'max-width': 'none', 'max-height': 'none', 'overflow-x': 'hidden', 'overflow-y': 'auto', outline: 'none', 'scrollbar-color': 'var(--velo-alto) transparent' });
  pinta();
  const raiz = document.documentElement, antes = raiz.style.overflow, inerte = document.body.inert, url = location.href;
  const tecla = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); cerrar(); } };
  // Las webs de una sola página cambian de artículo sin cargar otra.
  const vigila = setInterval(() => { if (location.href.split('#')[0] !== url.split('#')[0] || !caja.isConnected) cerrar(); }, 500);
  function cerrar() {
    clearInterval(vigila);
    removeEventListener('keydown', tecla, true);
    caja.remove();
    raiz.style.overflow = antes;
    document.body.inert = inerte;
    delete window.__majinLeer;
  }
  raiz.append(caja);
  caja.showPopover();
  raiz.style.overflow = 'hidden';
  document.body.inert = true;
  addEventListener('keydown', tecla, true);
  window.__majinLeer = cerrar;
  caja.focus({ preventScroll: true });
  return true;
})
