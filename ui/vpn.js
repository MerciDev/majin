// VPN: cada proveedor con sus lugares. Hoy solo Tor; los demás se añaden aquí.
const PROVEEDORES = [['tor', 'Tor', [['', 'Cualquier país'], ['de', 'Alemania'], ['nl', 'Países Bajos'], ['fr', 'Francia'], ['ch', 'Suiza'], ['se', 'Suecia'],
  ['fi', 'Finlandia'], ['no', 'Noruega'], ['at', 'Austria'], ['ro', 'Rumanía'], ['pl', 'Polonia'], ['gb', 'Reino Unido'], ['us', 'Estados Unidos'], ['ca', 'Canadá']]]];
const ESCUDO = 'M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6z';
const ESTADOS_VPN = { conectando: 'Conectando…', lista: 'Conectada', fallo: 'Sin conexión', apagada: 'Apagada', '': 'Apagada' };
const panelVpn = $('vpn');
let estadoVpnActual = '';

const nombreSalida = s => {
  const [p, l = ''] = (s || '').split(':'), prov = PROVEEDORES.find(x => x[0] === p);
  return prov ? `${prov[1]} · ${prov[2].find(x => x[0] === l)?.[1] ?? l.toUpperCase()}` : '';
};

function verVpn() {
  const actual = modo.cfg.vpn_salida || '';
  const fila = (valor, texto) => {
    const b = el('button', { role: 'menuitemradio', ariaChecked: actual === valor }, el('span', {}, texto));
    b.onclick = () => enviar('ajuste', { valores: { vpn_salida: valor } });
    return b;
  };
  const estado = el('div', { className: 'estado' }, dibujar(ESCUDO), el('b', {}, actual ? ESTADOS_VPN[estadoVpnActual] ?? '' : 'Apagada'));
  estado.dataset.estado = actual ? estadoVpnActual : '';
  panelVpn.replaceChildren(estado, fila('', 'Apagada'), ...PROVEEDORES.flatMap(([p, nombre, lugares]) =>
    [el('small', {}, nombre), ...lugares.map(([l, t]) => fila(l ? `${p}:${l}` : p, t))]));
  if (!panelVpn.matches(':popover-open')) panelVpn.showPopover();
  colocarArriba(panelVpn);
}

function estadoVpn(e) {
  estadoVpnActual = e;
  if (panelVpn.matches(':popover-open')) verVpn();
}
