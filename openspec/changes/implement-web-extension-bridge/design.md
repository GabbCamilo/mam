# Design: implement-web-extension-bridge

## 1. Ponte Local (`127.0.0.1`)
- O servidor utiliza `tokio::net::TcpListener` sem dependências HTTP externas adicionais, escutando exclusivamente em `127.0.0.1` (porta preferencial `47821` com fallback para porta dinâmica `:0`).
- Ao iniciar, lê ou cria `System/bridge.json` contendo `token` aleatório (hexadecimal de 128 bits) e atualiza a `porta` ativa.
- Todas as requisições verificam `Origin` (permitindo apenas `chrome-extension://`, `moz-extension://` ou ausência de `Origin` para testes locais) e `Authorization: Bearer <token>` (exceto `OPTIONS` preflight).

## 2. Rotas `v1`
- `GET /v1/health`: retorna status, versão do app e raiz da biblioteca.
- `GET /v1/library/series`: retorna obras cadastradas (`id`, `titulo`, `total_capitulos`).
- `POST /v1/import/discover`: recebe `{ url_obra, html, idioma_preferido }` e retorna `ObraExtraidaPorLink` (com reforço em `ai_memory.json`).
- `POST /v1/import/chapter`: recebe `{ url_obra, url_capitulo, numero_capitulo, obra_id_destino, obra_titulo, html, urls_imagens }` e executa `RegistroExtratores::padrao().importar_capitulo(...)`.
- `POST /v1/ai/learn`: recebe `{ url_obra, html_obra, url_capitulo, html_capitulo }` e chama `GerenciadorConectores::aprender_de_sessao`.

## 3. Extensão Manifest V3 (`extension/`)
- Zero etapa obrigatória de build: JavaScript ES2022 puro, pronto para *Load unpacked*.
- `content.js` coleta `outerHTML`, links (`a[href]`, `[data-href]`, `[data-url]`, `[data-link]`, Shadow DOM), imagens de leitura (`data-url`, `data-original`, `data-lazy-src`, `data-src`, `src`) e `xhr_endpoints`.
- `background.js` executa chamadas autenticadas à ponte local e `popup.js` oferece seleção de obra destino e ações rápidas.
