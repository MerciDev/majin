//! Rechazo automático de avisos y agrupación de cookies por sitio.

/// Pulsa el botón de rechazar de los avisos. Nunca acepta: si solo dejan aceptar o pagar, retira el aviso sin responder.
pub const RECHAZAR: &str = r##"(() => {
  if (!/^https?:$/.test(location.protocol)) return;
  const BOTONES = [
    '#onetrust-reject-all-handler', '.ot-pc-refuse-all-handler', '#CybotCookiebotDialogBodyButtonDecline',
    '#CybotCookiebotDialogBodyLevelButtonLevelOptinDeclineAll', '#didomi-notice-disagree-button', '.didomi-continue-without-agreeing',
    '.iubenda-cs-reject-btn', '.cmplz-deny', '.cky-btn-reject', '.osano-cm-denyAll', '.cm-btn-decline', '#truste-consent-required',
    '#axeptio_btn_dismiss', '.cc-deny', '#cookiescript_reject', '.sp_choice_type_13', '.fc-cta-do-not-consent',
    '#tarteaucitronAllDenied2', '.moove-gdpr-infobar-reject-btn', '[data-cookiefirst-action=reject]', '#shopify-pc__banner__btn-decline',
  ].join();
  const TEXTO = new RegExp('^(' + [
    '(rechazar|denegar)( (todo|todas|todos))?( las)?( cookies)?', 'rechazar (las )?(cookies )?(opcionales|no necesarias|no esenciales)',
    '(aceptar )?(solo|sólo|únicamente) (las )?(cookies )?(necesarias|esenciales)', 'continuar sin aceptar', 'no aceptar',
    '(reject|decline|deny|refuse)( all)?( cookies)?', '(reject|decline) (optional|non-essential|additional)( cookies)?',
    '(accept |allow )?(only )?(strictly )?(necessary|essential)( cookies)?( only)?', 'continue without accepting', 'do not consent',
    'tout refuser', 'alle ablehnen', 'rifiuta tutto', 'rebutja-ho tot', 'rexeitar todo', 'rejeitar tudo',
  ].join('|') + ')$', 'i');
  const AVISO = /cookie|consent|galleta|rastreador|privacidad|privacy/i;
  const visible = e => e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden';
  const enAviso = e => {
    for (let n = e.parentElement, i = 0; n && n !== document.body && i < 8; n = n.parentElement, i++)
      if (n.textContent.length < 6000 && AVISO.test(n.textContent + n.id + n.className)) return true;
    return top !== self && AVISO.test(document.body.textContent.slice(0, 6000));
  };
  const buscar = raiz => {
    const directo = [...raiz.querySelectorAll(BOTONES)].find(visible);
    if (directo) return directo;
    for (const b of raiz.querySelectorAll('button, [role=button], a, input[type=button], input[type=submit]')) {
      const t = (b.innerText || b.value || b.ariaLabel || '').trim().replace(/\s+/g, ' ');
      if (t.length < 50 && TEXTO.test(t) && visible(b) && (raiz !== document || enAviso(b))) return b;
    }
    const uc = raiz === document && document.querySelector('#usercentrics-root, #usercentrics-cmp-ui');
    return uc && uc.shadowRoot ? buscar(uc.shadowRoot) : null;
  };
  const MUROS = [
    '#didomi-popup', '#didomi-notice', '#onetrust-banner-sdk', '.onetrust-pc-dark-filter', '#CybotCookiebotDialog', '#CybotCookiebotDialogBodyUnderlay',
    '[id^=sp_message_container]', '.fc-consent-root', '#qc-cmp2-container', '.qc-cmp2-container', '#usercentrics-root', '#usercentrics-cmp-ui',
    '#iubenda-cs-banner', '#cmpbox', '#cmpbox2', '#cmpwrapper', '.cky-consent-container', '.cky-overlay', '.cmplz-cookiebanner', '.osano-cm-window',
    '#axeptio_overlay', '#pmConsentWall', '.pmConsentWall', '.cmp-root-container', '#cookiescript_injected', '#cookiescript_injected_wrapper',
  ].join();
  // Avisos propios de cada web: algo fijo sobre la página que habla de cookies y pide aceptar.
  let retirado = false;
  const ajeno = () => {
    for (const [x, y] of [[.5, .5], [.5, .85], [.5, .97], [.2, .9]]) {
      let fijo = null;
      for (let e = document.elementFromPoint(innerWidth * x, innerHeight * y); e && e !== document.body && e !== document.documentElement; e = e.parentElement)
        if (getComputedStyle(e).position === 'fixed') fijo = e;
      if (!fijo || fijo.querySelector('main, article')) continue;
      const t = fijo.innerText.trim();
      if (t.length < 9000 && /cookie/i.test(t) && /acept|accept|consent/i.test(t)) {
        // Con su envoltorio, que suele ser el velo.
        while (fijo.parentElement !== document.body && fijo.parentElement.innerText.trim().length < t.length + 20) fijo = fijo.parentElement;
        return fijo;
      }
      // El velo que queda detrás.
      if (retirado && !t && fijo.offsetWidth >= innerWidth * .95 && fijo.offsetHeight >= innerHeight * .95 && !fijo.querySelector('iframe, video, img')) return fijo;
    }
  };
  const retirar = () => {
    // Los avisos en un marco se rechazan desde dentro; se les da más tiempo.
    const l = [...document.querySelectorAll(MUROS)].filter(e => visible(e) && n >= (e.querySelector('iframe') ? 12 : 5));
    if (top !== self) return;
    const otro = n >= 7 && ajeno();
    if (otro) l.push(otro);
    if (!l.length) return;
    retirado = true;
    for (const e of l) e.style.setProperty('display', 'none', 'important');
    for (const e of [document.documentElement, document.body]) {
      e.classList.remove('didomi-popup-open', 'sp-message-open', 'ot-overflow-hidden', 'cmp-open');
      const s = getComputedStyle(e);
      if (s.overflowY === 'hidden' || s.overflowY === 'clip') e.style.setProperty('overflow-y', 'auto', 'important');
      if (s.position === 'fixed') e.style.setProperty('position', 'static', 'important');
    }
  };
  // Solo mira durante los primeros segundos, para no gastar después.
  let n = 0, pulsados = 0;
  const reloj = setInterval(() => {
    if (++n > 30 || pulsados > 2) return clearInterval(reloj);
    if (!document.body) return;
    const b = buscar(document);
    if (b) { pulsados++; b.click(); } else retirar();
  }, 400);
})();"##;

#[derive(Clone, Debug)]
pub struct Cookie {
    pub nombre: String,
    pub dominio: String,
    pub ruta: String,
}

/// Dominio principal: «sub.web.com» es «web.com» y «a.web.com.es» es «web.com.es».
pub fn base(host: &str) -> String {
    let host = host.trim_start_matches('.').to_ascii_lowercase();
    let partes: Vec<&str> = host.split('.').collect();
    if partes.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
        return host;
    }
    let n = partes.len();
    let doble = n > 2
        && partes[n - 1].len() == 2
        && matches!(partes[n - 2], "com" | "co" | "org" | "net" | "gob" | "gov" | "edu" | "ac" | "nom" | "or" | "ne");
    partes[n.saturating_sub(if doble { 3 } else { 2 })..].join(".")
}

#[cfg(test)]
mod tests {
    use super::base;

    #[test]
    fn agrupa_por_sitio() {
        assert_eq!(base(".accounts.google.com"), "google.com");
        assert_eq!(base("www.web.com.es"), "web.com.es");
        assert_eq!(base("elpais.com"), "elpais.com");
        assert_eq!(base("t.co"), "t.co");
        assert_eq!(base("127.0.0.1"), "127.0.0.1");
        assert_eq!(base("localhost"), "localhost");
    }
}
