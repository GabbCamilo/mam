# Proposal: add-nexusmangas-connector

## Why
Sites modernos em React Router v7 / Remix com listas virtualizadas (como `nexusmangas.com`) exibem apenas o botão "Ler Agora" (Capítulo 1) como `<a href="/capitulo/...">`, enquanto a lista completa de capítulos (`Cap. 148`, `Cap. 147`, ...) é renderizada em `<div class="... cursor-pointer">` sem atributo `href`. Sem suporte a essa estrutura e sem um conector nativo para `nexusmangas.com`, a extração capturava apenas o Capítulo 1 ou falhava.

## What Changes
- Registrar o conector `nexusmangas` em `connectors/default_sites.json`.
- Implementar extração de cards virtualizados sem `href` (`extrair_capitulos_cards_sem_href`) e suporte a React Router v7 (`.data` / hydration) em `backend/source-integration/src/extractors/mod.rs`.
- Atualizar `extension/content.js` para sintetizar links de cards virtualizados sem `href` diretamente no navegador.
- Adicionar bateria de testes validando precisão da IA interna (`GerenciadorMemoriaIA`, `ConectorUniversal`) e compatibilidade com conectores funcionais (`mangadex`, `mangafire`, `mangalivre`, `weebcentral`, `nexusmangas`).
