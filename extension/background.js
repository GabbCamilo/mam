async function chamarPonte(config, method, path, body) {
  const baseUrl = (config.urlBase || 'http://127.0.0.1:47821').replace(/\/+$/, '');
  const resp = await fetch(`${baseUrl}${path}`, {
    method,
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${config.token || ''}`,
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    throw new Error(data.erro || `HTTP ${resp.status}`);
  }
  return data;
}

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.type === 'MAM_BRIDGE_CALL') {
    chamarPonte(msg.config, msg.method, msg.path, msg.body)
      .then((data) => sendResponse({ ok: true, data }))
      .catch((err) => sendResponse({ ok: false, error: err.message || String(err) }));
    return true;
  }
  return false;
});
