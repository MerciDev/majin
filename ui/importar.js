// Importar de otros navegadores.
let hojaImportar = null;
const cuantos = (n, uno, varios) => `${n.toLocaleString('es')} ${n === 1 ? uno : varios}`;
function seccionImportar() {
  hojaImportar = el('div');
  setTimeout(() => enviar('importar'));
  return hojaImportar;
}
window.importarLlega = m => {
  if (!hojaImportar?.isConnected) return;
  if (m.perfiles) {
    return hojaImportar.replaceChildren(...m.perfiles.map(p => {
      const b = el('button', { className: 'caja elegir' }, 'Importar'), f = el('div', { className: 'ajuste importar' }, el('span', { className: 'nombre' }, p.nombre), el('span', { className: 'dato' }), b);
      f.dataset.id = p.id;
      b.onclick = () => {
        for (const x of hojaImportar.querySelectorAll('button')) x.disabled = true;
        f.children[1].textContent = 'Importando…';
        enviar('importar', { id: p.id });
      };
      return f;
    }), ...m.perfiles.length ? [] : [el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, 'Ningún navegador'))]);
  }
  for (const x of hojaImportar.querySelectorAll('button')) x.disabled = false;
  const f = [...hojaImportar.children].find(f => f.dataset.id === m.id);
  if (f) f.children[1].textContent = [
    m.marcadores === null ? 'No se pudieron leer los marcadores' : cuantos(m.marcadores, 'marcador', 'marcadores'),
    m.paginas === null ? 'No se pudo leer el historial' : cuantos(m.paginas, 'página', 'páginas')].join(' · ');
};

// Contraseñas del archivo que exporta el otro navegador.
let cuentasImportadas = null;
function filaImportarClaves() {
  const b = el('button', { className: 'caja elegir' }, 'Elegir archivo'), m = cuentasImportadas, d = el('span', { className: 'dato' });
  b.onclick = () => clave('importar');
  if (m) d.textContent = m.fallo ? { formato: 'No es un archivo de contraseñas', leer: 'No se pudo leer', guardar: 'No se pudo guardar', eliminar: 'No se pudo eliminar' }[m.fallo]
    : [cuantos(m.nuevas, 'nueva', 'nuevas'), ...m.ya ? [cuantos(m.ya, 'repetida', 'repetidas')] : [], ...m.fuera ? [cuantos(m.fuera, 'descartada', 'descartadas')] : []].join(' · ');
  const filas = [el('div', { className: 'ajuste importar' }, el('span', { className: 'nombre' }, 'Importar contraseñas'), d, b)];
  if (m?.archivo) {
    const q = el('button', { className: 'caja elegir' }, 'Eliminar');
    q.onclick = () => { if (q.textContent === 'Eliminar') q.textContent = 'Pulsa otra vez para eliminar'; else clave('importar_borrar'); };
    filas.push(el('div', { className: 'ajuste importar' }, el('span', { className: 'nombre' }, m.archivo), q));
  }
  return el('div', {}, ...filas);
}
