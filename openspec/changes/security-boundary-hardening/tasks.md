# Tasks: security-boundary-hardening

## FASE 1 — Prioridade Crítica/Alta: Fronteira Rust ↔ Python e CBZ/ZIP
- [x] Corrigir `backend/ai-engine/src/lib.rs`: validar `resp.id == Some(id)`, encerrar/resetar processo filho em `Timeout` e impor limite máximo de linha JSONL em Rust e `server.py`.
- [x] Restringir `models_manager.py` aos diretórios configurados (`MAM_MODELS_DIR`) e priorizar carregamento seguro sem `pickle` arbitrário.
- [x] Adicionar limites de ZIP bomb (máximo de entradas, teto por página e leitura via `take()`) em `backend/archive/src/leitura.rs` e `backend/chapter/src/parser.rs`.

## FASE 2 — Prioridade Alta: SSRF Universal, Atualização de Conectores e CDP
- [x] Aplicar `validar_url_externa_ssrf`, `criar_cliente_http_seguro` e resolução/validação de IP contra DNS rebinding em todos os extratores (`extractors/`) e em `web_reader.py` (CDP).
- [x] Exigir HTTPS e `sha256` obrigatório em `GerenciadorConectores::atualizar_remoto` (`connectors.rs`).

## FASE 3 — Prioridade Média: Tauri CSP, Cadeia de Suprimentos e Auditoria
- [x] Configurar CSP restritiva em `backend/src-tauri/tauri.conf.json`.
- [x] Fixar versões/hashes das dependências Python (`ai-engine/requirements.txt` / lockfile) e documentar SBOM.
- [x] Integrar `sanitizar_log` e registro de eventos de segurança (SSRF bloqueado, RPC erro/timeout, carga de modelo) com rotação/retenção em `System/`.

## FASE 4 — Testes de Segurança Não Destrutivos
- [x] Implementar testes automatizados de ZIP bomb, dessincronização/timeout JSON-RPC, SSRF em extratores/atualizador remoto e validação de CSP/logs.
