// Cierra las cajas de anuncios que se han quedado vacías.
(() => {
  if (top !== self) return;
  const PISTA = '[class*=ad i], [id*=ad i], [class*=publi i], [id*=publi i], [class*=banner i], [id*=banner i], [id*=gpt i]';
  // «ad» suelto o con separador, para no confundirlo con «header» o «loading».
  const ANUNCIO = /(^|[\s_-])(ads?|adv|advert\w*|publi(cidad)?|mega_?banner\w*|ad-?(slot|unit|box|space|container|wrapper)s?|gpt)(?=$|[\s_\d-])|(^|[\s_-])ad(Slot|Unit|Box|Space|Container|Wrapper)/;
  const ROTULO = /publicidad|publicitat|publicidade|advertisement|anuncios?|patrocinado|sigue leyendo|\s/gi;
  const puestas = new Set();
  const deAnuncio = e => ANUNCIO.test(e.id) || ANUNCIO.test(e.getAttribute('class') || '');
  const texto = e => (e.innerText || '').replace(ROTULO, '');
  const vacia = e => !texto(e) && ![...e.querySelectorAll('img, video, svg, canvas, input, button, object, iframe')].some(m =>
    m.offsetHeight !== 0 && m.getBoundingClientRect().height > 5 && !(m.localName === 'iframe' && (/google_ads|^ads?[_-]/.test(m.id) || !m.src || m.src === 'about:blank')));
  const cerrar = e => { puestas.add(e); e.style.setProperty('display', 'none', 'important'); };
  // Una caja que solo tenía el anuncio sobra también.
  const sobra = p => p && p !== document.body && !/^(MAIN|ARTICLE|BODY|HTML|HEADER)$/.test(p.tagName) && !p.id.match(/^(root|app|__next|content|main)$/) &&
    ![...p.childNodes].some(n => n.nodeType === 3 ? n.data.replace(ROTULO, '') : n.nodeType === 1 && !puestas.has(n) && (n.offsetHeight > 4 && (!vacia(n) || !n.textContent.trim()) || /^(IFRAME|VIDEO|IMG)$/.test(n.tagName)));
  // Si al lado del anuncio solo había una columna, ocupa su sitio.
  const ensanchar = p => {
    if (!p) return;
    const s = getComputedStyle(p), l = [...p.children].filter(h => h.offsetHeight > 4), flex = s.display.includes('flex') && s.flexDirection.startsWith('row');
    if (l.length !== 1 || !flex && !s.display.includes('grid') || l[0].offsetWidth > p.clientWidth * .9 || l[0].offsetWidth < p.clientWidth * .5) return;
    for (const [k, v] of flex ? [['flex', '1 1 100%'], ['max-width', '100%']] : [['grid-column', '1 / -1']]) l[0].style.setProperty(k, v, 'important');
  };
  const repasar = () => {
    // Si llega contenido de verdad, vuelve a verse.
    for (const e of puestas) if (!e.isConnected) puestas.delete(e); else if (e.textContent.replace(ROTULO, '').length > 40 && !e.querySelector('script, style') || e.querySelector('article, video[src], picture')) { puestas.delete(e); e.style.removeProperty('display'); }
    for (const e of document.querySelectorAll(PISTA)) {
      if (e.offsetHeight < 5 || !deAnuncio(e) || /^(BODY|HTML|MAIN|ARTICLE)$/.test(e.tagName) || !vacia(e)) continue;
      cerrar(e);
      let p = e.parentElement;
      for (; sobra(p); p = p.parentElement) cerrar(p);
      ensanchar(p);
    }
  };
  // Las cajas aparecen al cargar y al bajar por la página.
  let ultimo = 0, espera = 0;
  const pronto = () => { if (espera) return; espera = setTimeout(() => { espera = 0; ultimo = Date.now(); repasar(); }, Math.max(150, 700 - (Date.now() - ultimo))); };
  const tandas = () => { for (const s of [1, 2.5, 5, 9, 15]) setTimeout(pronto, s * 1000); };
  repasar();
  tandas();
  // Muchas webs cambian de página sin volver a cargar.
  window.navigation?.addEventListener('navigatesuccess', tandas);
  addEventListener('scroll', pronto, { passive: true });
})();
