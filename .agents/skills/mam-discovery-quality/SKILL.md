---
name: mam-discovery-quality
description: Critérios de qualidade, segurança, desempenho (i7-6700K / 16GB RAM) e matriz de testes para a rede de descoberta global.
---

# 1. Nome
`mam-discovery-quality`

# 2. Objetivo
Definir a estratégia de verificação automatizada, limites de segurança e metas de desempenho multiplataforma (Windows e Linux) para a `global-discovery-network`.

# 3. Quando utilizar
Ao planejar ou revisar testes unitários/integração, auditorias de segurança (SSRF/MIME/URLs) e benchmarks em hardware de referência.

# 4. Contexto arquitetural
Aplica-se a todo o workspace `backend/`, `ai-engine/tests/`, `backend/frontend/` e workflows `.github/workflows/`.

# 5. Procedimentos
1. Cobrir testes com mocks para múltiplas fontes, falha parcial, timeout, retry, deduplicação, homônimos, capítulos divergentes, cache e modo offline.
2. Validar segurança de URLs (bloqueio SSRF), limites de tamanho, MIME/magic bytes e sanitização de logs.
3. Verificar execução confortável em CPU (`i7-6700K`, `16 GB RAM`, sem GPU) e compatibilidade Windows/Linux.

# 6. Ferramentas e tecnologias pertinentes
- `cargo test`, `python -m unittest`, `npx tsc --noEmit`, `npm run build`, `openspec validate`.

# 7. Restrições
- Não considerar funcionalidade concluída apenas por renderizar na UI; dados devem estar corretos e persistidos.
- Não fazer downloads reais em testes automatizados.

# 8. Critérios de qualidade
- Zero regressão nas capacidades existentes (MangaDex, extrator modular, CBZ, Leitor, Sync, Empacotamento).

# 9. Critérios de validação
- Todos os testes determinísticos e gates de build passando em Windows e Linux.

# 10. Referências internas
- `openspec/changes/global-discovery-network/tasks.md`
- `openspec/changes/global-discovery-network/specs/discovery-security/spec.md`
