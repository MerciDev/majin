// Control por IA: cómo va y lo que hay que pegar en la IA.
const ESTADOS_IA = { aqui: 'Preparado', otra: 'En otra ventana', fallo: 'No se pudo activar' };

const copiarIa = (texto, que, hecho = 'Copiado') => {
  const b = el('button', { className: 'caja elegir' }, texto);
  b.onclick = () => {
    enviar('ia', { que });
    b.textContent = hecho;
    setTimeout(() => { b.textContent = texto; }, 1500);
  };
  return b;
};
const filaDeIa = (nombre, hijo) => el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, nombre), hijo);

function filaPlaywright() {
  const f = el('div', { className: 'hoja-nube' }, filaDeIa('Playwright', copiarIa('Copiar dirección', 'playwright')));
  alCambiar(c => { f.hidden = !(c.ia && c.ia_playwright); });
  return f;
}

function filaIa() {
  const estado = el('span', { className: 'dato' }), copiar = copiarIa, fila = filaDeIa;
  const hoja = el('div', { className: 'hoja-nube' }, fila('Estado', estado), fila('Claude Code', copiar('Copiar comando', 'claude')), fila('Otras IAs', copiar('Copiar configuración', 'otra')), fila('Contraseña', copiar('Cambiar', 'cambiar', 'Cambiada')));
  alCambiar(c => { hoja.hidden = !c.ia; estado.textContent = ESTADOS_IA[modo.ia] ?? ''; });
  return hoja;
}
