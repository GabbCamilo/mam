# Design: security-boundary-hardening

## Modelo de Ameaças e Fronteiras de Confiança
1. **Frontend (WebView Tauri) → Backend Rust**: CSP nula (`"csp": null`) amplia superfície de XSS caso HTML externo seja renderizado indevidamente. Mitigação: CSP estrita em `tauri.conf.json`.
2. **Backend Rust ↔ AI Engine Python (JSON-RPC 2.0 stdio)**: falta de validação de `id`, ausência de limite de linha e processo não encerrado após timeout permitem dessincronização/DoS; `models_manager.py` aceita caminhos arbitrários; `web_reader.py` inicia Chromium CDP com acesso de rede irrestrito.
3. **Backend Rust → Conectores/Extratores → Sites Externos**: `api_executor.rs` já usa `security::validar_url_externa_ssrf`, porém extratores legados (`extractors/mod.rs`, `generico.rs`, `mangafire.rs`, `mangadex.rs`), `connectors.rs::atualizar_remoto` e `web_reader.py` não aplicam proteção SSRF/DNS-rebinding nem exigem `sha256` obrigatório no manifesto remoto.
4. **Arquivos `.cbz`/`.zip` → `mam-archive`**: `leitura.rs` aloca `Vec::with_capacity(entrada.size())` e usa `read_to_end` sem teto de bytes ou contagem máxima de entradas (risco de ZIP bomb / OOM).
5. **Cadeia de suprimentos e auditoria**: `ai-engine/requirements.txt` usa `>=` sem lockfile; eventos de segurança (bloqueios SSRF, falhas RPC, carregamentos de modelo) precisam de registro centralizado sanitizado.

## Estratégia de Mitigação e Portabilidade
- Todas as validações (SSRF, limites CBZ, correlação JSON-RPC, CSP, SHA-256) são implementadas em código multiplataforma compatível com Windows e Linux, preservando integralmente operação offline e uso em SSD externo.
