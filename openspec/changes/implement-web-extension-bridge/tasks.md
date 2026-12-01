# Tasks: implement-web-extension-bridge

- [x] Criar especificação OpenSpec em `openspec/changes/implement-web-extension-bridge/`.
- [x] Habilitar features `net`, `io-util`, `sync` do `tokio` em `backend/src-tauri/Cargo.toml`.
- [x] Implementar `backend/interface/src/bridge.rs` com testes unitários de autenticação, CORS e rotas `/v1/*`.
- [x] Integrar ponte local e comandos `bridge_obter_info` / `bridge_rotacionar_token` em `backend/src-tauri/src/lib.rs`.
- [x] Adicionar card de pareamento da Extensão Web em `backend/frontend/src/api.ts` e `backend/frontend/src/App.tsx`.
- [x] Criar extensão Manifest V3 em `extension/` (`manifest.json`, `content.js`, `background.js`, `popup.html`, `popup.css`, `popup.js`).
- [x] Executar `cargo test --workspace --exclude app`, `cargo check -p app` e `npx tsc --noEmit && npm run build`.
