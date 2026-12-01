# Proposal: implement-web-extension-bridge

## Why
Quando sites utilizam proteção Cloudflare avançada, exigem login do usuário ou dependem de estado dinâmico em SPAs, a importação direta pelo aplicativo desktop pode falhar ou exigir cópia manual de HTML. Uma extensão de navegador (Manifest V3) conectada ao MAM via ponte loopback local permite absorver o DOM renderizado, links, imagens e endpoints diretamente da aba autenticada do usuário e retroalimentar a memória da IA (`ai_memory.json`).

## What Changes
- Criar ponte HTTP loopback (`127.0.0.1`) autenticada por token Bearer em `backend/src-tauri/src/bridge.rs`, persistindo `{ porta, token }` em `System/bridge.json`.
- Expor comandos Tauri `bridge_obter_info` e `bridge_rotacionar_token` e exibir card de pareamento na aba **Fontes & Importação**.
- Criar a extensão `extension/` (Manifest V3 para Chrome/Edge/Firefox) com `popup`, `content.js` e `background.js` para descoberta de capítulos, envio de capítulo único e ensino da IA.

## Out of Scope
- Publicação na Chrome Web Store / Firefox Add-ons (carregamento local unpacked).
