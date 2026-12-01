---
name: mam-security-testing
description: Planejamento e execução de testes de segurança não destrutivos e reproduzíveis para Rust, Python, JSON-RPC, SSRF, conectores e CBZ no MAM.
---

# MAM Security Testing

## Escopo e Responsabilidades
- Definir e manter suítes de testes de segurança reproduzíveis em ambiente isolado (fixtures locais e servidores simulados).

## Regras Obrigatórias
- **Proibido** executar testes invasivos contra sites de terceiros, varreduras de rede ou contorno de DRM/CAPTCHA/paywall.
- Toda simulação de SSRF, redirecionamento malicioso, prompt injection e ZIP bomb DEVE ocorrer contra fixtures artificiais ou listeners locais controlados.
- Testes devem validar tanto Windows quanto portabilidade Linux/SSD externo.

## Critérios de Validação
- Cada achado `CRÍTICA` ou `ALTA` deve possuir pelo menos um teste automatizado não destrutivo associado antes de ser considerado mitigado.
