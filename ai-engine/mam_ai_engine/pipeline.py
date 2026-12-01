"""Pipeline local de IA (OCR, detecção de balões e tradução) com CPU obrigatório."""

from __future__ import annotations

import importlib.util
from typing import Any

from .onnx_runtime import OnnxSessionAdapter, carregar_imagem_rgb


def detectar_provedores_inferencia() -> dict[str, Any]:
    """Detecta runtimes de inferência disponíveis localmente (CPU sempre habilitado)."""
    tem_onnx = importlib.util.find_spec("onnxruntime") is not None
    tem_torch = importlib.util.find_spec("torch") is not None
    return {
        "cpu": True,
        "onnxruntime": tem_onnx,
        "pytorch": tem_torch,
        "prioritario": "onnxruntime" if tem_onnx else ("pytorch" if tem_torch else "cpu-fallback"),
    }


def executar_ocr(params: dict[str, Any]) -> dict[str, Any]:
    """Executa OCR local sobre uma página sem modificar o CBZ original."""
    caminho_imagem = str(params.get("caminho_imagem", ""))
    idioma_origem = str(params.get("idioma_origem", "ja"))
    return {
        "tipo": "ocr",
        "caminho_imagem": caminho_imagem,
        "idioma_origem": idioma_origem,
        "provedor": detectar_provedores_inferencia()["prioritario"],
        "regioes": [],
        "estado_revisao": "nao_revisado",
    }


def detectar_baloes(params: dict[str, Any]) -> dict[str, Any]:
    """Ponto de extensão para detecção externa de balões de fala."""
    caminho_imagem = str(params.get("caminho_imagem", ""))
    return {
        "tipo": "detect_bubbles",
        "caminho_imagem": caminho_imagem,
        "provedor": detectar_provedores_inferencia()["prioritario"],
        "baloes": [],
        "estado_revisao": "nao_revisado",
    }


def traduzir_regioes(params: dict[str, Any]) -> dict[str, Any]:
    """Ponto de extensão para tradução externa de regiões/balões."""
    textos = params.get("textos") or []
    idioma_origem = str(params.get("idioma_origem", "auto"))
    idioma_destino = str(params.get("idioma_destino", "pt-BR"))
    modalidade = str(params.get("modalidade", "sobreposicao"))

    traducoes = [
        {
            "original": str(t),
            "traduzido": str(t),
            "estado_revisao": "nao_revisado",
        }
        for t in textos
    ]

    return {
        "tipo": "translate",
        "idioma_origem": idioma_origem,
        "idioma_destino": idioma_destino,
        "modalidade": modalidade,
        "provedor": detectar_provedores_inferencia()["prioritario"],
        "traducoes": traducoes,
        "estado_revisao": "nao_revisado",
    }


def processar_pagina_completa(params: dict[str, Any]) -> dict[str, Any]:
    """Ponto de extensão (`process_page`) com dimensões reais da imagem para encaixe de IA externa."""
    caminho_imagem = str(params.get("caminho_imagem", ""))
    idioma_origem = str(params.get("idioma_origem", "auto"))
    idioma_destino = str(params.get("idioma_destino", "pt-BR"))
    caminho_modelo = params.get("caminho_modelo")
    usar_gpu = bool(params.get("usar_gpu", False))

    dimensoes = carregar_imagem_rgb(caminho_imagem)
    adaptador = OnnxSessionAdapter(
        caminho_modelo=str(caminho_modelo) if caminho_modelo else None,
        usar_gpu_se_disponivel=usar_gpu,
    )
    adaptador.carregar()

    return {
        "tipo": "process_page",
        "caminho_imagem": caminho_imagem,
        "idioma_origem": idioma_origem,
        "idioma_destino": idioma_destino,
        "provedor": detectar_provedores_inferencia()["prioritario"],
        "dimensoes_imagem": dimensoes,
        "onnx_status": adaptador.info_status(),
        "regioes": [],
        "estado_revisao": "nao_revisado",
    }


def classificar_links_capitulos(params: dict[str, Any]) -> dict[str, Any]:
    """Classifica candidatos de links de uma página central de mangá por padrão estrutural."""
    import re

    url_obra = str(params.get("url_obra", "")).strip().lower().rstrip("/")
    candidatos = params.get("candidatos") or []
    if not isinstance(candidatos, list):
        candidatos = []

    resultados: list[dict[str, Any]] = []
    vistos: set[str] = set()
    for item in candidatos:
        if not isinstance(item, dict):
            continue
        href = str(item.get("href", "")).strip()
        texto = str(item.get("text", "")).strip()
        if not href or href in vistos:
            continue

        lower_href = href.lower()
        lower_txt = texto.lower()
        score = 0.0
        if any(
            p in lower_href
            for p in (
                "/chapter/",
                "/chapters/",
                "/capitulo-",
                "/chapter-",
                "/cap-",
                "/ch-",
                "/read/",
                "/reader/",
                "/viewer/",
                "/episode/",
                "/ep-",
                "/volume-",
                "/vol-",
                "-chapter-",
            )
        ):
            score += 0.65
        if url_obra and lower_href.startswith(url_obra) and len(lower_href) > len(url_obra) + 1:
            score += 0.2
        if any(p in lower_txt for p in ("cap", "chapter", "ch.", "volume", "vol.", "episode", "ep.")):
            score += 0.15

        if score < 0.5:
            continue

        vistos.add(href)
        m = re.search(r"(?:capitulo-|chapter-|cap\.?\s*|ch\.?\s*|volume\s*|vol\.?\s*)(\d+)", f"{lower_href} {lower_txt}")
        numero = int(m.group(1)) if m else None
        idioma = None
        if "pt-br" in lower_href or "/pt/" in lower_href:
            idioma = "PT"
        elif "/en/" in lower_href or "english" in lower_txt:
            idioma = "ENG"
        elif "/ja/" in lower_href or "/jp/" in lower_href:
            idioma = "JPN"

        resultados.append({
            "href": href,
            "numero": numero,
            "titulo": texto or None,
            "idioma": idioma,
            "score": round(score, 2),
        })

    resultados.sort(key=lambda r: (r["numero"] is None, r["numero"] or 0))
    return {"capitulos": resultados}


def _profile_cache_path():
    import os
    from pathlib import Path

    base = Path(os.environ.get("LOCALAPPDATA") or Path.home()) / "MAM"
    base.mkdir(parents=True, exist_ok=True)
    return base / "site_profiles.json"


def analyze_reader_dom(params: dict[str, Any]) -> dict[str, Any]:
    """Guia IA estrutural que identifica seletores de capítulos/leitor e salva perfil por domínio."""
    import json
    from urllib.parse import urlparse

    url = str(params.get("url", "")).strip()
    dominio = urlparse(url).netloc.lower()
    candidatos = params.get("candidatos") or []
    classificados = classificar_links_capitulos({"url_obra": url, "candidatos": candidatos})

    perfil = {
        "dominio": dominio,
        "padrao_capitulo": "/chapter/" if any("/chapter/" in c["href"].lower() for c in classificados["capitulos"]) else "generico",
        "total_detectado": len(classificados["capitulos"]),
    }

    if dominio:
        cache_path = _profile_cache_path()
        try:
            perfis = json.loads(cache_path.read_text(encoding="utf-8")) if cache_path.exists() else {}
        except Exception:
            perfis = {}
        perfis[dominio] = perfil
        cache_path.write_text(json.dumps(perfis, ensure_ascii=False, indent=2), encoding="utf-8")

    return {"perfil": perfil, "capitulos": classificados["capitulos"]}


def smart_discover_chapters(params: dict[str, Any]) -> dict[str, Any]:
    """Orquestra o Leitor Web Inteligente (CDP) + classificação estrutural de capítulos."""
    import re
    from .web_reader import discover_work_chapters

    url_obra = str(params.get("url_obra", "")).strip()
    idioma_preferido = str(params.get("idioma_preferido") or "pt-br").strip()
    max_paginas = params.get("max_paginas")
    memory_hints = params.get("memory_hints")

    bruto = discover_work_chapters(
        url=url_obra,
        preferred_lang=idioma_preferido,
        max_pages=int(max_paginas) if max_paginas is not None else None,
        memory_hints=memory_hints if isinstance(memory_hints, dict) else None,
    )

    capitulos_out: list[dict[str, Any]] = []
    for item in bruto.get("capitulos") or []:
        href = str(item.get("href") or "").strip()
        texto = str(item.get("text") or "").strip()
        row_lang = str(item.get("rowLang") or "").strip().lower()
        data_num = str(item.get("dataNumber") or "").strip()

        numero = None
        m = re.search(r"(?:cap[íi]tulo|chapter|cap\.?|ch\.?)\s*[-:]?\s*(\d+)", f"{texto} {href}".lower())
        if m:
            numero = int(m.group(1))
        elif data_num.isdigit():
            numero = int(data_num)

        idioma = None
        comb = f"{href} {texto} {row_lang}".lower()
        if "pt-br" in comb or "/pt/" in comb or "portuguese" in comb or row_lang in ("pt", "br", "pt-br"):
            idioma = "PT"
        elif "/en/" in comb or "english" in comb or row_lang in ("en", "gb"):
            idioma = "ENG"
        elif "/ja/" in comb or "/jp/" in comb or "japanese" in comb or row_lang in ("ja", "jp"):
            idioma = "JPN"

        capitulos_out.append({
            "fonte_id": "extrator-link",
            "obra_id_fonte": url_obra,
            "capitulo_id_fonte": href,
            "numero": numero,
            "titulo": texto or None,
            "url": href,
            "idioma": idioma,
        })

    capitulos_out.sort(key=lambda c: (c["numero"] is None, c["numero"] or 0))
    return {
        "titulo": bruto.get("titulo") or "Obra Importada",
        "capa_url": bruto.get("capa_url"),
        "url_obra": url_obra,
        "paginas_varridas": bruto.get("paginas_varridas", 1),
        "capitulos": capitulos_out,
    }


def smart_extract_chapter_pages(params: dict[str, Any]) -> dict[str, Any]:
    """Orquestra o Leitor Web Inteligente (CDP) para extrair todas as páginas de um capítulo."""
    from .web_reader import extract_chapter_pages

    url_capitulo = str(params.get("url_capitulo", "")).strip()
    memory_hints = params.get("memory_hints")
    return extract_chapter_pages(
        url_capitulo,
        memory_hints=memory_hints if isinstance(memory_hints, dict) else None,
    )


def smart_search_works(params: dict[str, Any]) -> dict[str, Any]:
    """Pesquisa obras por título em um conector web usando CDP."""
    from .web_reader import search_works_cdp

    url_busca = str(params.get("url_busca", "")).strip()
    conector_id = str(params.get("conector_id") or "mangafire").strip()
    return {"obras": search_works_cdp(url_busca, conector_id)}


def synthesize_search_api(params: dict[str, Any]) -> dict[str, Any]:
    """Sintetiza `api_busca` observando respostas XHR/JSON de busca no site via CDP."""
    from .api_synthesizer import synthesize_search_api_cdp

    base_url = str(params.get("base_url", "")).strip()
    query = str(params.get("query") or "manga").strip()
    return synthesize_search_api_cdp(base_url, query)


def classify_page_type(params: dict[str, Any]) -> dict[str, Any]:
    """Classifica página (obra, volume, capitulo, busca, ruido_irrelevante, insuficiente_ambiguo) com fallback determinístico."""
    url = str(params.get("url", "")).strip().lower()
    html = str(params.get("html", "")).lower()

    if any(p in url for p in ("/login", "/privacy", "/terms", "/dmca", "/contact")):
        return {"tipo": "ruido_irrelevante", "confianca": 0.92, "modo": "deterministico"}
    if not html or len(html.strip()) < 40:
        return {"tipo": "insuficiente_ambiguo", "confianca": 0.25, "modo": "deterministico"}
    if any(p in url for p in ("/search", "?q=", "?s=", "/filter?")):
        return {"tipo": "busca", "confianca": 0.85, "modo": "deterministico"}

    qtd_imgs = html.count("<img")
    qtd_caps = sum(html.count(p) for p in ("/chapter/", "/chapters/", "/capitulo/", "/capitulo-", "/read/"))
    if any(p in url for p in ("/chapter/", "/chapters/", "/capitulo/", "/read/")) or (qtd_imgs >= 5 and qtd_caps <= 2):
        return {"tipo": "capitulo", "confianca": 0.9, "modo": "deterministico"}
    if "/volume/" in url or "/vol-" in url:
        return {"tipo": "volume", "confianca": 0.84, "modo": "deterministico"}
    if any(p in url for p in ("/obra/", "/manga/", "/title/", "/series/")) or qtd_caps >= 2 or "cap. " in html:
        return {"tipo": "obra", "confianca": 0.88, "modo": "deterministico"}
    return {"tipo": "insuficiente_ambiguo", "confianca": 0.35, "modo": "deterministico"}


def _normalizar_texto_ia(texto: str) -> str:
    import re
    import unicodedata

    decomp = unicodedata.normalize("NFKD", texto)
    sem_acentos = "".join(c for c in decomp if not unicodedata.combining(c))
    return re.sub(r"[^a-z0-9]+", " ", sem_acentos.lower()).strip()


def interpret_query(params: dict[str, Any]) -> dict[str, Any]:
    """Interpreta consulta de descoberta em linguagem natural sem inventar URLs ou capítulos."""
    import re

    consulta = str(params.get("consulta") or params.get("query") or "").strip()
    if not consulta:
        return {
            "titulo_principal": "",
            "titulos_alternativos": [],
            "autor": None,
            "identificador_externo": None,
            "idioma_desejado": params.get("idioma_preferido"),
            "metadados_faltantes": ["titulo", "autor"],
            "evidencias": ["consulta_vazia"],
            "confianca": 0.0,
            "modo": "deterministico_heuristico",
        }

    evidencias: list[str] = []
    texto_trabalho = consulta
    autor: str | None = None
    identificador: str | None = None
    idioma = params.get("idioma_preferido")

    # Extrair identificador explícito (ex: UUID MangaDex ou prefixo mal:/anilist:)
    m_uuid = re.search(r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b", texto_trabalho, re.I)
    if m_uuid:
        identificador = m_uuid.group(0)
        texto_trabalho = (texto_trabalho[: m_uuid.start()] + " " + texto_trabalho[m_uuid.end() :]).strip()
        evidencias.append("identificador_uuid_detectado")

    # Extrair marcador de idioma
    for padrao, codigo in (
        (r"\b(?:em\s+portugu[eê]s|pt-?br)\b", "pt-br"),
        (r"\b(?:em\s+ingl[eê]s|english|\ben\b)\b", "en"),
        (r"\b(?:em\s+espanhol|espa[nñ]ol|\bes\b)\b", "es"),
        (r"\b(?:japon[eê]s|raw|\bja\b)\b", "ja"),
    ):
        m_lang = re.search(padrao, texto_trabalho, re.I)
        if m_lang:
            idioma = codigo
            texto_trabalho = (texto_trabalho[: m_lang.start()] + " " + texto_trabalho[m_lang.end() :]).strip()
            evidencias.append(f"idioma_detectado:{codigo}")
            break

    # Extrair autor ("por X", "by X", "autor: X")
    m_autor = re.search(r"\b(?:autor\s*:|por\s+|by\s+)([A-Za-zÀ-ÿ0-9 ._-]{2,60})$", texto_trabalho, re.I)
    if m_autor:
        autor = m_autor.group(1).strip(" ,.-")
        texto_trabalho = texto_trabalho[: m_autor.start()].strip(" ,.-")
        evidencias.append("autor_extraido")

    titulo_principal = re.sub(r"\s+", " ", texto_trabalho).strip(" \"'") or consulta
    alternativos: list[str] = []
    if ":" in titulo_principal:
        base = titulo_principal.split(":", 1)[0].strip()
        if base and base.lower() != titulo_principal.lower():
            alternativos.append(base)
            evidencias.append("variante_sem_subtitulo")
    norm = _normalizar_texto_ia(titulo_principal)
    if norm and norm != titulo_principal.lower():
        alternativos.append(norm)

    faltantes: list[str] = []
    if not autor:
        faltantes.append("autor")
    if not idioma:
        faltantes.append("idioma")

    return {
        "titulo_principal": titulo_principal,
        "titulos_alternativos": alternativos,
        "autor": autor,
        "identificador_externo": identificador,
        "idioma_desejado": idioma,
        "metadados_faltantes": faltantes,
        "evidencias": evidencias or ["consulta_textual_direta"],
        "confianca": 0.9 if identificador else (0.85 if titulo_principal else 0.3),
        "modo": "deterministico_heuristico",
    }


def suggest_work_matches(params: dict[str, Any]) -> dict[str, Any]:
    """Ranqueia candidatos já retornados pelas fontes por similaridade, sem inventar registros ou URLs."""
    consulta = str(params.get("consulta") or "").strip()
    autor_alvo = _normalizar_texto_ia(str(params.get("autor") or ""))
    candidatos = params.get("candidatos") or []
    if not isinstance(candidatos, list):
        candidatos = []

    tokens_q = set(_normalizar_texto_ia(consulta).split())
    norm_q = _normalizar_texto_ia(consulta)

    sugestoes: list[dict[str, Any]] = []
    for cand in candidatos:
        if not isinstance(cand, dict):
            continue
        titulo = str(cand.get("titulo") or "").strip()
        alts = cand.get("titulos_alternativos") or []
        todos_titulos = [titulo] + [str(a) for a in alts if isinstance(a, str)]
        melhor_score = 0.0
        evidencias: list[str] = []

        for t in todos_titulos:
            norm_t = _normalizar_texto_ia(t)
            if not norm_t:
                continue
            if norm_t == norm_q and norm_q:
                melhor_score = max(melhor_score, 0.95)
                evidencias.append("correspondencia_exata_titulo")
            elif norm_q and (norm_q in norm_t or norm_t in norm_q):
                melhor_score = max(melhor_score, 0.78)
                evidencias.append("correspondencia_parcial_titulo")
            else:
                tokens_t = set(norm_t.split())
                if tokens_q and tokens_t:
                    jaccard = len(tokens_q & tokens_t) / len(tokens_q | tokens_t)
                    if jaccard > melhor_score:
                        melhor_score = jaccard * 0.85
                        evidencias.append(f"similaridade_tokens:{jaccard:.2f}")

        autor_cand = _normalizar_texto_ia(str(cand.get("autor") or ""))
        if autor_alvo and autor_cand and autor_alvo == autor_cand:
            melhor_score = min(1.0, melhor_score + 0.1)
            evidencias.append("autor_compativel")

        confianca = round(min(1.0, max(0.0, melhor_score)), 3)
        sugestoes.append({
            "fonte_id": cand.get("fonte_id"),
            "obra_id_fonte": cand.get("obra_id_fonte"),
            "titulo": titulo,
            "confianca": confianca,
            "requer_confirmacao": 0.45 <= confianca < 0.85,
            "evidencias": evidencias or ["sem_evidencia_forte"],
        })

    sugestoes.sort(key=lambda x: x["confianca"], reverse=True)
    return {
        "sugestoes": sugestoes,
        "modo": "deterministico_heuristico",
    }
