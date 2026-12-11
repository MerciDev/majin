// Panel de la VPN; los proveedores están en `ajustes.js`, que va antes.
const ESCUDO = 'M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6z', MARCA = 'M9 12l2 2 4-4', ENCENDER = 'M12 4v7M7.5 7.2a7 7 0 1 0 9 0',
  MUNDO = 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z';
const ESTADOS_VPN = { conectando: 'Conectando…', lista: 'Protegida', fallo: 'Sin conexión', apagada: 'Desprotegida' };
const panelVpn = $('vpn');
let estadoVpnActual = '', ultimaVpn = '';

const nombreSalida = s => {
  const [p, l = ''] = (s || '').split(':'), prov = PROVEEDORES.find(x => x[0] === p);
  return prov ? `${prov[1]} · ${prov[2].find(x => x[0] === l)?.[1] ?? l.toUpperCase()}` : '';
};
const lugarSalida = s => {
  const [p, l = ''] = (s || '').split(':');
  return PROVEEDORES.find(x => x[0] === p)?.[2].find(x => x[0] === l)?.[1] ?? '';
};
// Cada país, su color: el mismo siempre.
const tonoPais = c => [...c].reduce((h, x) => (h * 31 + x.charCodeAt(0)) % 360, 7);
const estadoVisible = () => modo.cfg?.vpn_salida ? estadoVpnActual || 'conectando' : 'apagada';
const trazo = (d, clase) => { const s = dibujar(d); s.classList.add(clase); return s; };

function elegirSalida(valor) {
  if (valor) ultimaVpn = valor;
  // Se ve al momento; Rust confirma cuando el circuito por ese país está abierto.
  if (valor && valor !== modo.cfg.vpn_salida) {
    modo.cfg.vpn_salida = valor;
    estadoVpn('conectando');
  }
  enviar('ajuste', { valores: { vpn_salida: valor } });
}

// Se monta una vez; después solo cambian los atributos, así las animaciones no se reinician.
function montarVpn() {
  const poder = el('button', { className: 'poder', role: 'switch', ariaLabel: 'VPN' },
    el('i', { className: 'onda' }), el('i', { className: 'onda' }),
    el('span', { className: 'giro' }), trazo(ENCENDER, 'apagar'), trazo(ESCUDO, 'escudo'), trazo(MARCA, 'marca'));
  poder.onclick = () => elegirSalida(modo.cfg.vpn_salida ? '' : ultimaVpn || 'tor');
  const portada = el('section', { className: 'portada' }, el('i', { className: 'aurora' }), poder,
    el('b', { className: 'estado' }), el('small', { className: 'lugar' }, dibujar(MUNDO), el('span')));
  const paises = PROVEEDORES.flatMap(([p, , lugares]) => lugares.map(([l, t], i) => {
    const valor = l ? `${p}:${l}` : p;
    const marca = el('i', { className: 'codigo' }, l ? l.toUpperCase() : dibujar(MUNDO));
    if (l) marca.style.setProperty('--h', tonoPais(l));
    const b = el('button', { className: l ? 'pais' : 'pais todos' }, marca, el('span', {}, t), el('i', { className: 'carga' }), trazo(MARCA, 'elegido'));
    b.dataset.valor = valor;
    b.style.setProperty('--i', i);
    b.onclick = () => elegirSalida(valor);
    return b;
  }));
  panelVpn.replaceChildren(portada, el('div', { className: 'paises' }, ...paises));
}

function actualizarVpn() {
  const actual = modo.cfg?.vpn_salida || '', estado = estadoVisible(), portada = panelVpn.querySelector('.portada');
  if (actual) ultimaVpn = actual;
  if (!portada) return;
  // Un destello al quedar protegida.
  if (estado === 'lista' && portada.dataset.estado === 'conectando') {
    portada.classList.remove('hecho');
    void portada.offsetWidth;
    portada.classList.add('hecho');
  }
  portada.dataset.estado = estado;
  panelVpn.dataset.estado = estado;
  portada.querySelector('.poder').ariaChecked = !!actual;
  portada.querySelector('.estado').textContent = ESTADOS_VPN[estado] ?? '';
  portada.querySelector('.lugar span').textContent = actual ? `${lugarSalida(actual)} · Tor` : 'Tor';
  for (const b of panelVpn.querySelectorAll('.pais')) b.ariaPressed = b.dataset.valor === actual;
}

function verVpn() {
  if (!panelVpn.firstChild) montarVpn();
  actualizarVpn();
  if (!panelVpn.matches(':popover-open')) panelVpn.showPopover();
  colocarArriba(panelVpn);
}

function pintarVpnBarra() {
  const b = $('vpn-barra');
  b.hidden = !(modo.cfg?.vpn_barra && modo.inicial?.vpn);
  b.dataset.estado = estadoVisible();
  actualizarVpn();
}

function estadoVpn(e) {
  estadoVpnActual = e;
  pintarVpnBarra();
}

$('vpn-barra').append(trazo(ESCUDO, 'escudo'), trazo(MARCA, 'marca'));
$('vpn-barra').onclick = () => panelVpn.matches(':popover-open') ? panelVpn.hidePopover() : verVpn();
