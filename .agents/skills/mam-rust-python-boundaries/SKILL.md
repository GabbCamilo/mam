---
name: mam-rust-python-boundaries
description: Isolamento, limites de protocolo JSON-RPC 2.0 sobre stdio e menor privilégio na fronteira Rust ↔ Python (AI Engine) do MAM.
---

# MAM Rust ↔ Python Boundaries

## Escopo e Responsabilidades
- Proteger a comunicação JSON-RPC 2.0 sobre stdio e restringir os privilégios do processo auxiliar `mam_ai_engine`.

## Regras Obrigatórias
- Rust DEVE validar `resp.id == Some(req_id)` e impor limite máximo de tamanho por linha JSONL em `stdin`/`stdout`.
- Em caso de timeout ou erro de sincronização, Rust DEVE encerrar (`kill`) e limpar o processo filho antes da próxima requisição.
- `models_manager.py` DEVE restringir inspeção/listagem de modelos ao diretório configurado (`MAM_MODELS_DIR` / `models/`) e evitar desserialização `pickle` insegura em arquivos `.pt`/`.pth` não confiáveis (priorizar `.onnx` + `weights_only=True`).
- O processo Python não deve receber escrita na raiz da biblioteca (`MAM_LIBRARY`), operando apenas sobre caminhos explicitamente autorizados pelo backend Rust.

## Critérios de Validação
- Testes de timeout com ressincronização, mensagens JSONL gigantes, `id` divergente e rejeição de caminho fora de `models/`.
