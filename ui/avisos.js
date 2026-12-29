// Pulsar un aviso de una web trae su pestaña. Quien decide es Majin.
(() => {
  const N = window.Notification;
  if (top !== self || typeof N !== 'function' || !window.ipc) return;
  const avisar = window.ipc.postMessage.bind(window.ipc, 'aviso');
  window.Notification = new Proxy(N, {
    construct(t, a, nuevo) {
      const n = Reflect.construct(t, a, nuevo);
      n.addEventListener('click', avisar);
      return n;
    },
  });
})();
