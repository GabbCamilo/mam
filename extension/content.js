(() => {
  function coletarLinks(root, out) {
    if (!root || !root.querySelectorAll) return;
    root
      .querySelectorAll('a[href], [data-href], [data-url], [data-link]')
      .forEach((el) => {
        const raw =
          el.getAttribute('href') ||
          el.getAttribute('data-href') ||
          el.getAttribute('data-url') ||
          el.getAttribute('data-link') ||
          '';
        if (!raw || raw.startsWith('#') || raw.startsWith('javascript:')) return;
        try {
          out.add(new URL(raw, location.href).href);
        } catch {
          // ignora URLs inválidas
        }
      });
    root.querySelectorAll('*').forEach((el) => {
      if (el.shadowRoot) coletarLinks(el.shadowRoot, out);
    });
  }

  function coletarCardsSemHref(out) {
    const mObra = location.pathname.match(/\/obra\/([^/?#]+)/i);
    if (!mObra) return;
    const slug = mObra[1];
    document.querySelectorAll('div.cursor-pointer, [role="button"]').forEach((el) => {
      const txt = (el.textContent || '').trim();
      const mCap = txt.match(/Cap(?:ítulo|\.)\s*(\d+)/i);
      if (mCap) {
        try {
          out.add(new URL(`/capitulo/${slug}/${mCap[1]}`, location.origin).href);
        } catch {
          // ignora
        }
      }
    });
  }

  function coletarImagens() {
    const vistas = new Set();
    const imgs = [];
    document.querySelectorAll('img').forEach((img) => {
      const src =
        img.getAttribute('data-url') ||
        img.getAttribute('data-original') ||
        img.getAttribute('data-lazy-src') ||
        img.getAttribute('data-src') ||
        img.currentSrc ||
        img.src ||
        '';
      if (!src || !src.startsWith('http')) return;
      const w = img.naturalWidth || img.width || 0;
      const h = img.naturalHeight || img.height || 0;
      if (w > 0 && h > 0 && (w < 120 || h < 120)) return;
      if (!vistas.has(src)) {
        vistas.add(src);
        imgs.push(src);
      }
    });
    return imgs;
  }

  function extrairNumeroCapitulo(url, title) {
    const m = `${url} ${title}`.match(/(?:capitulo|chapter|cap|ch)[\s/_-]*(\d+)/i) ||
      url.match(/\/(\d+)(?:\/?$|\?)/);
    return m ? parseInt(m[1], 10) : 1;
  }

  const linksSet = new Set();
  coletarLinks(document, linksSet);
  coletarCardsSemHref(linksSet);
  const extraLinks = Array.from(linksSet).slice(0, 1000);
  let html = document.documentElement ? document.documentElement.outerHTML : '';
  if (extraLinks.length > 0) {
    html +=
      '\n<!-- MAM_EXT_LINKS -->\n<div data-mam-ext-links="1">' +
      extraLinks
        .map((u) => `<a href="${u.replace(/"/g, '&quot;')}">Cap</a>`)
        .join('') +
      '</div>';
  }

  let xhrEndpoints = [];
  try {
    xhrEndpoints = performance
      .getEntriesByType('resource')
      .filter((r) => r.initiatorType === 'fetch' || r.initiatorType === 'xmlhttprequest')
      .map((r) => r.name)
      .filter((u) => u && u.startsWith('http'))
      .slice(-30);
  } catch {
    // ignora
  }

  return {
    url: location.href,
    title: document.title || '',
    numero_sugerido: extrairNumeroCapitulo(location.href, document.title || ''),
    html,
    urls_imagens: coletarImagens(),
    xhr_endpoints: xhrEndpoints,
  };
})();
