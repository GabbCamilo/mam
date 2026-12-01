# Tasks: fix-ui-cancel-nexus-and-ai-memory

- [x] Criar especificação OpenSpec da mudança (`proposal.md`, `design.md`, `specs/`, `tasks.md`).
- [x] Atualizar `styles.css` para `overflow-x: clip`, `.mam-nav-bar` sticky e contenção responsiva de `.mam-select` e `.mam-modal`.
- [x] Atualizar `App.tsx` e `api.ts` para grid `minmax(0, 1fr)` no seletor de mangá alvo, texto correto de grupo cancelado e chamada a `source_limpar_operacoes_finalizadas`.
- [x] Implementar cancelamento cooperativo por página e `limpar_operacoes_finalizadas` em `backend/source-integration/src/lib.rs`, expondo em `backend/interface/src/lib.rs` e `backend/src-tauri/src/lib.rs`.
- [x] Atualizar `extractors/mod.rs`, `universal.rs` e `src-tauri/src/lib.rs` para suporte completo a `/capitulo/`, payloads RSC/SPA, `seletor_link`, `xhr_endpoints` e reforço automático de `GerenciadorMemoriaIA`.
- [x] Escrever plano arquitetural da Extensão Web integrada em `docs/architecture/web-extension-plan.md`.
- [x] Adicionar testes unitários e executar `cargo test --workspace`, `npx tsc --noEmit`, `npm run build` e `python -m unittest`.
