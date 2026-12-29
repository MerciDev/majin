// Control por IA: cómo va y lo que hay que pegar en la IA.
const ESTADOS_IA = { aqui: 'Preparado', otra: 'En otra ventana', fallo: 'No se pudo activar' };

function filaIa() {
  const estado = el('span', { className: 'dato' });
  const copiar = (texto, que, hecho = 'Copiado') => {
    const b = el('button', { className: 'caja elegir' }, texto);
    b.onclick = () => {
      enviar('ia', { que });
      b.textContent = hecho;
      setTimeout(() => { b.textContent = texto; }, 1500);
    };
    return b;
  };
  const fila = (nombre, hijo) => el('div', { className: 'ajuste' }, el('span', { className: 'nombre' }, nombre), hijo);
  const hoja = el('div', { className: 'hoja-nube' }, fila('Estado', estado), fila('Claude Code', copiar('Copiar comando', 'claude')), fila('Otras IAs', copiar('Copiar configuración', 'otra')), fila('Contraseña', copiar('Cambiar', 'cambiar', 'Cambiada')));
  alCambiar(c => { hoja.hidden = !c.ia; estado.textContent = ESTADOS_IA[modo.ia] ?? ''; });
  return hoja;
}
