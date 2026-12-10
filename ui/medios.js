// Cuenta a Majin qué se reproduce y obedece a los controles de la barra.
(() => {
  if (top !== self || !window.ipc) return;
  const ordenes = {}, vistos = new WeakSet(), base = window.MediaSession && MediaSession.prototype;
  let medio = null, antes = '';
  // YouTube lleva su propio volumen y lo impone al del vídeo.
  const yt = () => { const p = location.hostname.endsWith('youtube.com') && medio.closest('#movie_player'); return p && p.setVolume ? p : null; };
  const volumen = () => yt()?.getVolume() ?? medio.volume * 100;
  const flotando = () => document.pictureInPictureElement || [...document.querySelectorAll('video')].find(v => v.webkitPresentationMode === 'picture-in-picture');
  // 0 sin vídeo, 1 con vídeo y 2 si ya flota en su ventanita.
  const video = () => flotando() ? 2 : medio instanceof HTMLVideoElement && !medio.disablePictureInPicture ? 1 : 0;
  const contar = () => {
    const vale = medio && medio.currentSrc + medio.srcObject && !(medio.duration < 5) && (!medio.ended || ordenes.nexttrack);
    const t = vale ? `medio:${+!medio.paused}${+!!ordenes.previoustrack}${+!!ordenes.nexttrack}${video()}:${Math.round(volumen())}:${(navigator.mediaSession?.metadata?.title || '').slice(0, 200)}` : 'medio:';
    if (t !== antes) window.ipc.postMessage(antes = t);
  };
  if (base) {
    const m = Object.getOwnPropertyDescriptor(base, 'metadata');
    Object.defineProperty(base, 'metadata', { ...m, set(v) { m.set.call(this, v); contar(); } });
    const poner = base.setActionHandler;
    base.setActionHandler = function (que, f) {
      const r = poner.call(this, que, f);
      ordenes[que] = f;
      contar();
      return r;
    };
  }
  const oir = e => {
    const m = e.target;
    if (!(m instanceof HTMLMediaElement)) return;
    if ((e.type === 'playing' || e.type === 'volumechange') && !m.paused && !m.muted && m.volume) medio = m;
    if (m === medio) contar();
  };
  const TIPOS = ['playing', 'pause', 'ended', 'emptied', 'volumechange', 'durationchange', 'enterpictureinpicture', 'leavepictureinpicture', 'webkitpresentationmodechanged'];
  // Ventanita sobre todo lo demás, con el vídeo que suena o el más grande.
  const flotar = () => {
    const f = flotando();
    if (f) return f.webkitPresentationMode === 'picture-in-picture' ? f.webkitSetPresentationMode('inline') : document.exitPictureInPicture().catch(() => {});
    const area = v => v.offsetWidth * v.offsetHeight;
    const v = medio instanceof HTMLVideoElement ? medio : [...document.querySelectorAll('video')].filter(v => v.readyState).sort((a, b) => area(b) - area(a))[0];
    if (!v || v.disablePictureInPicture) return;
    if (v.requestPictureInPicture) v.requestPictureInPicture().catch(() => v.webkitSetPresentationMode?.('picture-in-picture'));
    else v.webkitSetPresentationMode?.('picture-in-picture');
  };
  for (const t of TIPOS) document.addEventListener(t, oir, true);
  // Muchas webs de música usan un reproductor que no está en la página.
  const tocar = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    if (!this.isConnected && !vistos.has(this)) {
      vistos.add(this);
      for (const t of TIPOS) this.addEventListener(t, oir);
    }
    return tocar.call(this);
  };
  document.addEventListener('majin-medio', e => {
    if (typeof e.detail === 'number') {
      if (!medio) return;
      const p = yt();
      if (p) { p.unMute(); p.setVolume(e.detail); } else { medio.muted = false; medio.volume = e.detail / 100; }
    } else if (e.detail === 'flotar') flotar();
    else if (e.detail === 'pausa' && medio) medio.paused ? medio.play().catch(() => {}) : medio.pause();
    else if (ordenes[e.detail]) ordenes[e.detail]({ action: e.detail });
  });
})();
