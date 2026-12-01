# Tasks: add-nexusmangas-connector

- [x] Criar especificação OpenSpec em `openspec/changes/add-nexusmangas-connector/`.
- [x] Adicionar conector `nexusmangas` em `connectors/default_sites.json`.
- [x] Implementar `extrair_capitulos_cards_sem_href` e suporte `.data` em `backend/source-integration/src/extractors/mod.rs`.
- [x] Atualizar `extension/content.js` para detectar cards sem `href` em listas virtualizadas.
- [x] Adicionar testes de precisão da IA interna (`ai_memory.json` + `ConectorUniversal`) e regressão com MangaDex, MangaFire, MangaLivre, WeebCentral e NexusMangas.
- [x] Executar suítes de testes (`cargo test --workspace --exclude app`, `python -m unittest`, `tsc --noEmit && npm run build`) e gerar pacote portátil.
