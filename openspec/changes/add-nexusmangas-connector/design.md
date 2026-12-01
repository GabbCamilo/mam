# Design: add-nexusmangas-connector

## 1. Extração de Cards Virtualizados sem `href`
- Quando o HTML contém blocos interativos (`cursor-pointer`, `Cap. <N>` ou `Capítulo <N>`) sem `<a href>` apontando para o capítulo, o extrator identifica o `<slug>` da obra a partir da `url_obra` (`/obra/<slug>`) ou de um link de referência (`/capitulo/<slug>/1`) e sintetiza `https://<origem>/capitulo/<slug>/<N>` com número e título (`Cap. 148 — À Terra Prometida`).
- Se a varredura inicial de `<a href>` retornar apenas 1 capítulo com texto `"Ler Agora"` / `"Read Now"` e a varredura de cards sem `href` encontrar capítulos da lista, os capítulos reais da lista prevalecem.

## 2. React Router v7 (`.data` + Hydration)
- Para URLs `/obra/<slug>` em `nexusmangas.com`, caso o HTML estático contenha poucos capítulos, o extrator consulta `<origem>/obra/<slug>.data` para tentar obter o payload completo da rota além dos itens visíveis no viewport virtualizado.
