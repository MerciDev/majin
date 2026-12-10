// Si la web ya es oscura, se lo dice al motor para que no toque sus colores.
(() => {
  const opaco = /^rgba?\((\d+), (\d+), (\d+)(?:, (?:1|0?\.9\d*))?\)$/;
  const fondo = e => {
    for (; e; e = e.parentElement) {
      const c = opaco.exec(getComputedStyle(e).backgroundColor);
      if (c) return (c[1] * 3 + c[2] * 6 + +c[3]) / 10;
    }
    return 255;
  };
  const mirar = () => {
    if (!document.body) return;
    const puntos = [[.5, .02], [.5, .5], [.02, .5], [.98, .9], [.3, .8]].map(([x, y]) => fondo(document.elementFromPoint(innerWidth * x, innerHeight * y) || document.body));
    if (puntos.filter(l => l < 80).length > 2) document.documentElement.style.colorScheme = 'dark';
  };
  mirar();
  if (document.readyState === 'complete') return;
  for (const t of ['DOMContentLoaded', 'load']) addEventListener(t, () => requestAnimationFrame(mirar), { once: true });
})();
