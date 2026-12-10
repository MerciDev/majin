// Claves de acceso: la página pide una y Majin ofrece las de Bitwarden. Lo que no se elige aquí sigue por el camino normal.
(() => {
  if (top !== self || !window.ipc || !window.PublicKeyCredential || !window.CredentialsContainer) return;
  const avisar = window.ipc.postMessage.bind(window.ipc), normal = CredentialsContainer.prototype.get, vivas = new Map();
  const bytes = b => ArrayBuffer.isView(b) ? new Uint8Array(b.buffer, b.byteOffset, b.byteLength) : new Uint8Array(b);
  const a64 = b => btoa(Array.from(bytes(b), c => String.fromCharCode(c)).join('')).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const de64 = t => Uint8Array.from(atob(t.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0)).buffer;
  const con = (clase, valores) => Object.defineProperties(Object.create(clase.prototype), Object.fromEntries(Object.entries(valores).map(([k, value]) => [k, { value, enumerable: typeof value !== 'function' }])));
  const credencial = r => con(PublicKeyCredential, {
    id: r.id, rawId: de64(r.id), type: 'public-key', authenticatorAttachment: 'platform',
    response: con(AuthenticatorAssertionResponse, { clientDataJSON: de64(r.cliente), authenticatorData: de64(r.datos), signature: de64(r.firma), userHandle: r.asa ? de64(r.asa) : null }),
    getClientExtensionResults: () => ({}),
    toJSON: () => ({ id: r.id, rawId: r.id, type: 'public-key', authenticatorAttachment: 'platform', clientExtensionResults: {},
      response: { clientDataJSON: r.cliente, authenticatorData: r.datos, signature: r.firma, ...(r.asa && { userHandle: r.asa }) } }),
  });
  // Distinto en cada página: lo que llegue tarde para otra no sirve aquí.
  let turno = Math.floor(Math.random() * 2 ** 40);
  CredentialsContainer.prototype.get = function get(o) {
    const k = o && o.publicKey, seguir = () => normal.call(this, o);
    if (!k || (o.signal && o.signal.aborted)) return seguir();
    const n = ++turno, condicional = o.mediation === 'conditional';
    let peticion;
    try { peticion = JSON.stringify({ n, condicional, reto: a64(k.challenge), rp: k.rpId ?? location.hostname, permitidas: Array.from(k.allowCredentials || [], c => a64(c.id)) }); } catch { return seguir(); }
    return new Promise((si, no) => {
      const freno = new AbortController();
      const fin = () => {
        vivas.delete(n);
        o.signal?.removeEventListener('abort', cortar);
        avisar('acceso:' + JSON.stringify({ n, fin: true }));
      };
      const cortar = () => { fin(); freno.abort(); no(o.signal.reason); };
      o.signal?.addEventListener('abort', cortar);
      vivas.set(n, r => {
        if (r.firma) { fin(); freno.abort(); si(credencial(r)); }
        else if (condicional) return;
        else if (r.normal) { fin(); seguir().then(si, no); }
        else { fin(); no(new DOMException('The operation either timed out or was not allowed.', 'NotAllowedError')); }
      });
      avisar('acceso:' + peticion);
      // La que espera en el campo también puede llegar de Windows.
      if (condicional) normal.call(this, { ...o, signal: freno.signal }).then(c => { if (vivas.has(n)) { fin(); si(c); } }, () => {});
    });
  };
  PublicKeyCredential.isConditionalMediationAvailable = () => Promise.resolve(true);
  document.addEventListener('majin-acceso', e => vivas.get(e.detail?.n)?.(e.detail));
  addEventListener('pagehide', () => { for (const n of vivas.keys()) avisar('acceso:' + JSON.stringify({ n, fin: true })); });
})();
