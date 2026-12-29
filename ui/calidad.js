// La mejor calidad que tenga cada vídeo de YouTube. La que el usuario guardó en YouTube no se toca.
(maxima => {
  const CLAVE = 'yt-player-quality';
  const poner = q => {
    const p = document.getElementById('movie_player');
    if (!p || !p.setPlaybackQualityRange || document.hidden) return;
    q ||= p.getAvailableQualityLevels()[0];
    if (!q || p.getPlaybackQuality() === q) return;
    const guardada = localStorage.getItem(CLAVE);
    p.setPlaybackQualityRange(q, q);
    if (guardada === null) localStorage.removeItem(CLAVE); else localStorage.setItem(CLAVE, guardada);
  };
  const ya = window.__majinCalidad;
  if (!maxima) { if (ya) { document.removeEventListener('playing', ya, true); delete window.__majinCalidad; poner('auto'); } return; }
  if (!ya) {
    const f = () => poner();
    Object.defineProperty(window, '__majinCalidad', { value: f, configurable: true });
    document.addEventListener('playing', f, true);
  }
  poner();
})("MAXIMA");
