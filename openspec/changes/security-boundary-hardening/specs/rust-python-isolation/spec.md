# Spec: rust-python-isolation

## ADDED Requirements

### Requirement: JSON-RPC Protocol Integrity and Size Bounds
O cliente JSON-RPC em `backend/ai-engine` e o servidor em `ai-engine/mam_ai_engine/server.py` MUST validar estritamente a correlação de `id` e impor limite máximo de tamanho por mensagem JSONL.

#### Scenario: Timeout ou resposta com ID divergente
- **WHEN** ocorre timeout de inferência ou `resp.id != Some(req_id)`
- **THEN** o backend Rust SHALL descartar a resposta, encerrar (`kill`) o processo filho Python dessincronizado e limpar o estado antes da próxima chamada.

#### Scenario: Mensagem JSONL acima do limite configurado
- **WHEN** uma linha recebida em `stdin` ou `stdout` exceder o limite máximo permitido
- **THEN** o receptor SHALL rejeitar a mensagem sem alocar buffers ilimitados.

### Requirement: AI Engine Path and Model Loading Restriction
O processo `mam_ai_engine` MUST restringir inspeção e carregamento de modelos aos diretórios autorizados e evitar desserialização insegura.

#### Scenario: Inspeção ou carregamento de modelo fora de `models/`
- **WHEN** `models_inspect` ou `process_page` receber caminho fora de `MAM_MODELS_DIR` ou contendo path traversal
- **THEN** o servidor SHALL recusar o carregamento e retornar erro estruturado.
