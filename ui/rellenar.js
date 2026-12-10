// Se ejecuta en un mundo aislado: la página no puede ver ni cambiar este código.
(({ usuario, clave, nueva }, origen) => {
  if (top !== self || location.origin !== origen) return;
  let a = document.activeElement;
  while (a && a.shadowRoot && a.shadowRoot.activeElement) a = a.shadowRoot.activeElement;
  const campo = a instanceof HTMLInputElement ? a : null;
  const sirve = c => !c.disabled && !c.readOnly && /^(text|email|tel|password)$/.test(c.type) && !/one-time-code|cc-/.test(c.autocomplete) && c.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && c.offsetWidth > 20 && c.offsetHeight > 8;
  const todos = r => [...r.querySelectorAll('input')].filter(sirve);
  let raiz = campo ? campo.form || campo.getRootNode() : document;
  if (!campo) raiz = todos(document).find(c => c.type === 'password')?.form || document;
  const l = todos(raiz), claves = l.filter(c => c.type === 'password');
  const estrena = c => /new-password/.test(c.autocomplete);
  const poner = (c, v) => {
    if (!c || !v) return;
    c.value = v;
    for (const t of ['input', 'change']) c.dispatchEvent(new Event(t, { bubbles: true, composed: true }));
  };
  const enClave = campo?.type === 'password' && claves.includes(campo) ? campo : null;
  let destino;
  if (nueva) { const n = claves.filter(estrena); destino = n.length ? n : claves.filter(c => !c.value || c === enClave); }
  else destino = [enClave || claves.find(c => !estrena(c)) || claves[0]];
  const primera = l.indexOf(destino[0] || claves[0]);
  const nombre = campo && campo.type !== 'password' && l.includes(campo) ? campo : l.find(c => c.type !== 'password' && /username/.test(c.autocomplete)) || l.slice(0, Math.max(0, primera)).filter(c => c.type !== 'password').at(-1);
  poner(nombre, usuario);
  for (const c of destino) poner(c, clave);
})
