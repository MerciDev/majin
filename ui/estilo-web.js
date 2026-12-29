// Estilo propio de la web, en una hoja aparte: las reglas de seguridad de algunas webs no dejan añadir etiquetas.
(css => {
  const de = document.adoptedStyleSheets, suya = de.find(h => h.majin);
  const hoja = suya ?? Object.assign(new CSSStyleSheet(), { majin: true });
  hoja.replaceSync(css);
  if (!suya) document.adoptedStyleSheets = [...de, hoja];
})("ESTILO");
