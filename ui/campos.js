// Llave en los campos de acceso. Solo avisa a Majin: las cuentas y contraseñas se eligen fuera de la página.
(() => {
  if (top !== self || !window.ipc) return;
  const avisar = window.ipc.postMessage.bind(window.ipc);
  let si = "ACTIVA", campo = null, caja = null, boton;
  const real = () => { let a = document.activeElement; while (a && a.shadowRoot && a.shadowRoot.activeElement) a = a.shadowRoot.activeElement; return a; };
  const deAcceso = c => {
    if (!(c instanceof HTMLInputElement) || c.disabled || c.readOnly) return false;
    const ayuda = c.autocomplete || '';
    if (c.type === 'password') return !/one-time-code|cc-/.test(ayuda);
    if (!/^(text|email|tel)$/.test(c.type)) return false;
    if (/username|webauthn/.test(ayuda)) return true;
    if (/one-time-code|cc-/.test(ayuda)) return false;
    // El campo justo antes de una contraseña.
    const l = [...(c.form || c.getRootNode()).querySelectorAll('input')].filter(x => /^(text|email|tel|password)$/.test(x.type) && x.offsetWidth), i = l.indexOf(c);
    return l[i + 1]?.type === 'password';
  };
  const situar = () => {
    if (!campo) return;
    const r = campo.getBoundingClientRect(), t = Math.min(26, r.height - 4);
    if (!campo.isConnected || r.width < 60 || t < 12) return quitar();
    for (const [k, v] of Object.entries({ left: r.right - t - 5 + 'px', top: r.y + (r.height - t) / 2 + 'px', width: t + 'px', height: t + 'px' })) caja.style.setProperty(k, v, 'important');
  };
  const quitar = () => { campo = null; caja?.remove(); };
  const crear = () => {
    caja = document.createElement('majin-llave');
    caja.popover = 'manual';
    caja.style.cssText = 'all: initial !important; position: fixed !important; z-index: 2147483647 !important; display: block !important';
    const s = caja.attachShadow({ mode: 'closed' }), e = new CSSStyleSheet(), N = 'http://www.w3.org/2000/svg';
    e.replaceSync('button { all: unset; display: grid; place-items: center; width: 100%; height: 100%; border-radius: 7px; background: #26272e; color: #9cc7ff; cursor: pointer; box-shadow: 0 1px 4px rgb(0 0 0 / .3) } button:hover { background: #34363f } svg { width: 64%; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round }');
    s.adoptedStyleSheets = [e];
    boton = document.createElement('button');
    boton.tabIndex = -1;
    boton.ariaLabel = 'Contraseñas de Majin';
    const g = document.createElementNS(N, 'svg'), p = document.createElementNS(N, 'path');
    g.setAttribute('viewBox', '0 0 24 24');
    p.setAttribute('d', 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 12l9-9M16 7l3 3');
    g.append(p); boton.append(g); s.append(boton);
    // Sin quitar el foco al campo, que es el que se va a rellenar.
    boton.addEventListener('mousedown', e => e.preventDefault());
    boton.addEventListener('click', e => {
      if (!e.isTrusted || !campo) return;
      const r = campo.getBoundingClientRect();
      avisar('clave:' + [r.x, r.y, r.width, r.height].join());
    });
  };
  const mirar = () => {
    const c = real();
    if (!si || !deAcceso(c)) return quitar();
    campo = c;
    if (!caja) crear();
    if (!caja.isConnected) document.documentElement.append(caja);
    if (!caja.matches(':popover-open')) caja.showPopover();
    situar();
  };
  document.addEventListener('focusin', mirar, true);
  document.addEventListener('focusout', () => setTimeout(() => { if (document.hasFocus()) mirar(); }), true);
  addEventListener('scroll', situar, { capture: true, passive: true });
  addEventListener('resize', situar);
  document.addEventListener('majin-claves', e => { si = e.detail === true; mirar(); });
  addEventListener('load', () => setTimeout(mirar, 300));
})();
