// Panel de la VPN; los proveedores están en `ajustes.js`, que va antes.
const ESCUDO = 'M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6z', MUNDO = 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z';
const ESTADOS_VPN = { conectando: 'Conectando…', lista: 'Protegida', fallo: 'Sin conexión' };
const panelVpn = $('vpn');
let estadoVpnActual = '';

const nombreSalida = s => {
  const [p, l = ''] = (s || '').split(':'), prov = PROVEEDORES.find(x => x[0] === p);
  return prov ? `${prov[1]} · ${prov[2].find(x => x[0] === l)?.[1] ?? l.toUpperCase()}` : '';
};
// Cada país, su color: el mismo siempre.
const tonoPais = c => [...c].reduce((h, x) => (h * 31 + x.charCodeAt(0)) % 360, 7);
const estadoVisible = () => modo.cfg.vpn_salida ? estadoVpnActual || 'conectando' : 'apagada';

function verVpn() {
  const actual = modo.cfg.vpn_salida || '', estado = estadoVisible();
  const elegir = valor => {
    if (valor) localStorage.vpnUltima = valor;
    enviar('ajuste', { valores: { vpn_salida: valor } });
  };
  const interruptor = el('button', { className: 'interruptor', role: 'switch', ariaChecked: !!actual, ariaLabel: 'VPN' }, el('i'));
  interruptor.onclick = () => elegir(actual ? '' : localStorage.vpnUltima || 'tor');
  const orbe = el('div', { className: 'orbe' }, el('i'), el('i'), dibujar(ESCUDO));
  const cabeza = el('header', {}, orbe,
    el('div', { className: 'texto' }, el('b', {}, ESTADOS_VPN[estado] ?? 'Apagada'), el('small', {}, actual ? nombreSalida(actual) : 'Tor')), interruptor);
  cabeza.dataset.estado = estado;
  const paises = PROVEEDORES.flatMap(([p, , lugares]) => lugares.map(([l, t]) => {
    const valor = l ? `${p}:${l}` : p;
    const marca = l ? el('i', { className: 'codigo' }, l.toUpperCase()) : el('i', { className: 'codigo' }, dibujar(MUNDO));
    if (l) marca.style.setProperty('--h', tonoPais(l));
    const b = el('button', { className: l ? 'pais' : 'pais todos', ariaPressed: actual === valor }, marca, el('span', {}, t));
    b.onclick = () => elegir(valor);
    return b;
  }));
  panelVpn.replaceChildren(cabeza, el('div', { className: 'paises' }, ...paises));
  if (!panelVpn.matches(':popover-open')) panelVpn.showPopover();
  colocarArriba(panelVpn);
}

function pintarVpnBarra() {
  const b = $('vpn-barra');
  b.hidden = !(modo.cfg?.vpn_barra && modo.inicial?.vpn);
  b.dataset.estado = modo.cfg ? estadoVisible() : 'apagada';
}

function estadoVpn(e) {
  estadoVpnActual = e;
  pintarVpnBarra();
  if (panelVpn.matches(':popover-open')) verVpn();
}

$('vpn-barra').append(dibujar(ESCUDO));
$('vpn-barra').onclick = () => panelVpn.matches(':popover-open') ? panelVpn.hidePopover() : verVpn();
