# Proposal: security-boundary-hardening

## Problema Identificado
A auditoria de segurança arquitetural do Manga Archive Manager (MAM) identificou lacunas concretas nas fronteiras de confiança entre Frontend/Tauri, Backend Rust, Manga AI Engine Python (JSON-RPC 2.0 sobre stdio e CDP), conectores/extratores externos, leitura de arquivos `.cbz`/`.zip`, cadeia de suprimentos Python e trilha de auditoria.

## Objetivos
- Endurecer a fronteira Rust ↔ Python (correlação de `id`, limite de tamanho JSONL, reset de processo em timeout e restrição de caminhos de modelos).
- Estender a proteção contra SSRF (incluindo DNS rebinding/redirecionamentos e extração via CDP/extratores legados) e exigir HTTPS + SHA-256 na atualização remota de conectores.
- Proteger a leitura de arquivos `.cbz`/`.zip` contra ZIP bombs e consumo irrestrito de memória.
- Configurar CSP restritiva no Tauri (`tauri.conf.json`), fixar hashes/versões da cadeia Python e consolidar trilha de auditoria sanitizada.
- Preservar integralmente portabilidade Windows/Linux, funcionamento offline em SSD externo, leitor CBZ, conectores e AI Engine local.

## Escopo
- `backend/ai-engine`, `ai-engine/mam_ai_engine`
- `backend/source-integration`
- `backend/archive`, `backend/chapter`
- `backend/src-tauri/tauri.conf.json`, `backend/interface`
- `ai-engine/requirements.txt`

## Restrições
- Não quebrar execução portátil offline (Windows e Linux) nem exigir serviços em nuvem.
- Não introduzir mecanismos de contorno a DRM, paywalls ou CAPTCHAs.
- Não atualizar dependências indiscriminadamente sem testes de regressão.
