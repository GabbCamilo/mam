# Plano Arquitetural — Extensão Web Integrada ao MAM (Manifest V3)

## 1. Objetivo
Fornecer uma extensão de navegador (Chrome, Edge e Firefox via **Manifest V3**) conectada diretamente ao aplicativo desktop **Manga Archive Manager (MAM)** para absorver páginas, listas de capítulos, imagens de leitura e respostas XHR/Fetch quando a importação direta pelo app enfrentar bloqueios de Cloudflare, login autenticado ou SPAs altamente dinâmicas.

---

## 2. Arquitetura de Comunicação (Ponte Local Segura)

```mermaid
flowchart LR
    Tab["Aba do Navegador<br/>(DOM vivo, Shadow DOM,<br/>fetch/XHR, cookies)"] --> CS["Content Script<br/>Coleta estruturada"]
    CS --> SW["Service Worker / Popup<br/>Manifest V3"]
    SW -->|"HTTP Loopback 127.0.0.1:&lt;porta&gt;<br/>Authorization: Bearer &lt;token&gt;"| Bridge["Ponte Local no Backend Rust<br/>(src-tauri / mam-interface)"]
    Bridge --> SI["SourceIntegrationManager<br/>+ RegistroExtratores"]
    SI --> AI["ai_memory.json + sites.json<br/>(Reforço de aprendizado)"]
    SI --> CBZ["Geração atômica de .cbz<br/>+ SQLite"]
```

### Segurança da Ponte Local
1. **Bind exclusivo em loopback (`127.0.0.1`):** nunca exposto na rede local (`0.0.0.0`).
2. **Pareamento por Token:** o MAM gera um token aleatório por sessão/biblioteca armazenado em `System/bridge.json` (junto à porta ativa) e exibido na UI (`Fontes & Importação → Extensão Web`) para colar no popup da extensão na primeira conexão.
3. **Validação de Origem:** aceitar apenas cabeçalhos `Origin` iniciados por `chrome-extension://` ou `moz-extension://` (e `OPTIONS` CORS restrito).

---

## 3. Endpoints da Ponte Local (`v1`)

| Método | Rota | Finalidade |
|--------|------|------------|
| `GET` | `/v1/health` | Verifica se o MAM está aberto, versão e raiz da biblioteca ativa. |
| `GET` | `/v1/library/series` | Lista obras cadastradas (`id`, `titulo`, `total_capitulos`) para seleção de destino no popup. |
| `POST` | `/v1/import/discover` | Recebe `{ url_obra, html, links, xhr_endpoints }` da aba atual e retorna os capítulos descobertos. |
| `POST` | `/v1/import/chapter` | Recebe `{ url_obra, url_capitulo, numero_capitulo, obra_id_destino, obra_titulo, html, urls_imagens, referer }` e enfileira a criação atômica do `.cbz`. |
| `POST` | `/v1/ai/learn` | Recebe `{ url_obra, html_obra, url_capitulo, html_capitulo, seletores_imagem }` para gravar em `sites.json` e reforçar `ai_memory.json`. |

---

## 4. Estrutura da Extensão (`extension/`)

```text
extension/
├── manifest.json          # Manifest V3 (permissions: activeTab, scripting, storage; host_permissions: http://127.0.0.1/*)
├── popup.html / popup.ts  # UI compacta: status MAM, seletor de obra alvo, ações de captura e pareamento
├── content.ts             # Coleta DOM vivo + Shadow DOM + img (data-src/data-url/src) + recursos XHR/Fetch
└── background.ts          # Service Worker para envio autenticado à ponte local do MAM
```

### Fluxos Principais na Extensão
1. **Absorver Obra (Página Principal):**
   - O usuário abre a página da obra no navegador (já autenticado/Cloudflare resolvido) e clica em **Enviar Obra ao MAM**.
   - `content.ts` coleta `document.documentElement.outerHTML`, links de `a[href]`, `[data-href]`, `[data-url]` (incluindo Shadow DOM) e `performance.getEntriesByType('resource')`.
   - O MAM descobre os capítulos, exibe na fila/popup e permite iniciar o download em lote.
2. **Absorver Capítulo Único (Leitor Web):**
   - O usuário abre o capítulo no navegador e rola até carregar as imagens (ou usa auto-scroll da extensão).
   - `content.ts` captura a lista ordenada de URLs reais das imagens (`naturalWidth > 200` ou atributos `data-src`/`data-url`) + `Referer` da aba e envia para `/v1/import/chapter`.
3. **Ensinar IA Interna:**
   - Sempre que uma captura via extensão obtém sucesso, o backend registra `hits` em `System/connectors/ai_memory.json` (`UrlCapitulo`, `SeletorLink`, `SeletorImagem`) e atualiza `sites.json`, tornando o próprio app desktop capaz de extrair o domínio sozinho nas próximas importações.

---

## 5. Próximos Passos (Quando Aprovado para Implementação)
1. Criar spec OpenSpec dedicada em `openspec/changes/implement-web-extension-bridge/`.
2. Implementar servidor loopback autenticado em `backend/src-tauri` (feature/módulo `bridge`).
3. Criar pacote `extension/` em TypeScript com build simples (`npm run build`) e suporte a carregamento unpacked no Chrome/Edge/Firefox.
4. Adicionar seção de pareamento e status da extensão em `Fontes & Importação`.
