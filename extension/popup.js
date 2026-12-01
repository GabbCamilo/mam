const elUrl = document.getElementById('urlBase');
const elToken = document.getElementById('token');
const elStatus = document.getElementById('statusText');
const elObra = document.getElementById('obraDestino');
const elNumCap = document.getElementById('numCap');
const elTitulo = document.getElementById('tituloObra');
const elLog = document.getElementById('logMsg');

function log(msg) {
  elLog.textContent = msg;
}

function getConfig() {
  return {
    urlBase: (elUrl.value || 'http://127.0.0.1:47821').trim(),
    token: (elToken.value || '').trim(),
  };
}

function chamarBridge(method, path, body) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendMessage(
      { type: 'MAM_BRIDGE_CALL', config: getConfig(), method, path, body },
      (res) => {
        if (chrome.runtime.lastError) {
          reject(new Error(chrome.runtime.lastError.message));
          return;
        }
        if (!res?.ok) {
          reject(new Error(res?.error || 'Falha de comunicação com o MAM'));
          return;
        }
        resolve(res.data);
      },
    );
  });
}

async function capturarAbaAtiva() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab?.id) throw new Error('Nenhuma aba ativa encontrada.');
  const [{ result }] = await chrome.scripting.executeScript({
    target: { tabId: tab.id },
    files: ['content.js'],
  });
  return result;
}

async function conectarECarregarObras() {
  const cfg = getConfig();
  await chrome.storage.local.set({ mamBridgeConfig: cfg });
  const health = await chamarBridge('GET', '/v1/health');
  elStatus.textContent = `Conectado (v${health.version})`;
  const lista = await chamarBridge('GET', '/v1/library/series');
  elObra.innerHTML = '<option value="">Detectar automaticamente</option>';
  for (const o of lista.obras || []) {
    const opt = document.createElement('option');
    opt.value = o.id;
    opt.textContent = `${o.titulo} (${o.total_capitulos} cap.)`;
    elObra.appendChild(opt);
  }
  log(`Conectado ao MAM (${(lista.obras || []).length} obras carregadas).`);
}

document.getElementById('btnConectar').addEventListener('click', async () => {
  try {
    log('Conectando...');
    await conectarECarregarObras();
  } catch (err) {
    elStatus.textContent = 'Desconectado';
    log(`Erro: ${err.message}`);
  }
});

document.getElementById('btnDescobrir').addEventListener('click', async () => {
  try {
    log('Capturando página da obra...');
    const cap = await capturarAbaAtiva();
    const res = await chamarBridge('POST', '/v1/import/discover', {
      url_obra: cap.url,
      html: cap.html,
      idioma_preferido: 'pt-br',
    });
    const qtd = (res.capitulos || []).length;
    log(`Obra "${res.titulo}": ${qtd} capítulo(s) reconhecido(s) e aprendidos na IA!`);
  } catch (err) {
    log(`Erro ao descobrir capítulos: ${err.message}`);
  }
});

document.getElementById('btnCapitulo').addEventListener('click', async () => {
  try {
    log('Capturando imagens do capítulo...');
    const cap = await capturarAbaAtiva();
    const num = parseInt(elNumCap.value, 10) || cap.numero_sugerido || 1;
    const res = await chamarBridge('POST', '/v1/import/chapter', {
      obra_titulo: elTitulo.value.trim() || cap.title,
      numero_capitulo: num,
      url_capitulo: cap.url,
      html: cap.html,
      urls_imagens: cap.urls_imagens,
      obra_id_destino: elObra.value || null,
    });
    log(`Capítulo ${res.numero_capitulo} salvo em ${res.caminho_cbz}!`);
  } catch (err) {
    log(`Erro ao enviar capítulo: ${err.message}`);
  }
});

document.getElementById('btnEnsinar').addEventListener('click', async () => {
  try {
    log('Capturando página para ensinar a IA...');
    const cap = await capturarAbaAtiva();
    const stored = await chrome.storage.local.get(['mamUltimaObra']);
    if (!cap.url.match(/(capitulo|chapter|cap|ch)[/_-]/i) && cap.urls_imagens.length < 3) {
      await chrome.storage.local.set({ mamUltimaObra: { url: cap.url, html: cap.html } });
      log('Página da obra salva! Agora entre em um capítulo e clique em Ensinar IA novamente.');
      return;
    }
    const urlObra = stored.mamUltimaObra?.url || cap.url;
    const htmlObra = stored.mamUltimaObra?.html || null;
    const cfg = await chamarBridge('POST', '/v1/ai/learn', {
      url_obra: urlObra,
      html_obra: htmlObra,
      url_capitulo: cap.url,
      html_capitulo: cap.html,
    });
    log(`IA treinada para ${cfg.nome} (${(cfg.padroes_url_capitulo || []).join(', ')})!`);
  } catch (err) {
    log(`Erro ao ensinar IA: ${err.message}`);
  }
});

(async () => {
  const data = await chrome.storage.local.get(['mamBridgeConfig']);
  if (data.mamBridgeConfig) {
    elUrl.value = data.mamBridgeConfig.urlBase || 'http://127.0.0.1:47821';
    elToken.value = data.mamBridgeConfig.token || '';
    if (elToken.value) {
      conectarECarregarObras().catch(() => {});
    }
  } else {
    elUrl.value = 'http://127.0.0.1:47821';
  }
  try {
    const cap = await capturarAbaAtiva();
    if (cap?.numero_sugerido) elNumCap.value = String(cap.numero_sugerido);
  } catch {
    // ignora se aba restrita
  }
})();
