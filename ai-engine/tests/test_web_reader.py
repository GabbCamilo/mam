"""Testes unitários do Leitor Web Inteligente (CDP) e Guia IA Estrutural."""

from __future__ import annotations

import unittest
from unittest.mock import patch

from mam_ai_engine.pipeline import (
    analyze_reader_dom,
    smart_discover_chapters,
    smart_extract_chapter_pages,
    smart_search_works,
)
from mam_ai_engine.web_reader import classify_structural_chapter_group, is_valid_reader_image_url


class TestWebReader(unittest.TestCase):
    def test_is_valid_reader_image_url_rejeita_scripts_e_logos(self) -> None:
        self.assertFalse(is_valid_reader_image_url("https://s.mfcdn.nl/build/mf/assets/main-B7h3oPSn.js"))
        self.assertFalse(is_valid_reader_image_url("https://s.mfcdn.nl/build/mf/assets/main.css"))
        self.assertFalse(is_valid_reader_image_url("https://mangafire.to/assets/mangafire/logo.png"))
        self.assertTrue(is_valid_reader_image_url("https://pw6.mfcdn2.xyz/mf/abc123/h/p.jpg"))
        self.assertTrue(is_valid_reader_image_url("https://cdn.exemplo.com/cap1/002.webp?v=1"))

    def test_smart_discover_chapters_extrai_idioma_e_numero(self) -> None:
        fake_cdp_res = {
            "titulo": "Medaka Box",
            "capa_url": "https://cdn.exemplo.com/cover.jpg",
            "url_obra": "https://mangafire.to/title/jw2-medaka-boxx",
            "paginas_varridas": 3,
            "capitulos": [
                {
                    "href": "https://mangafire.to/title/jw2-medaka-boxx/chapter/4570384",
                    "text": "Ch. 192.5 Good Loser Kumagawa 2",
                    "dataNumber": "",
                    "rowLang": "pt-br",
                },
                {
                    "href": "https://mangafire.to/title/jw2-medaka-boxx/chapter/4570300",
                    "text": "Ch. 173",
                    "dataNumber": "",
                    "rowLang": "pt-br",
                },
            ],
        }
        with patch("mam_ai_engine.web_reader.discover_work_chapters", return_value=fake_cdp_res):
            res = smart_discover_chapters({
                "url_obra": "https://mangafire.to/title/jw2-medaka-boxx",
                "idioma_preferido": "pt-br",
            })
        self.assertEqual(res["titulo"], "Medaka Box")
        self.assertEqual(res["paginas_varridas"], 3)
        self.assertEqual(len(res["capitulos"]), 2)
        self.assertEqual(res["capitulos"][0]["numero"], 173)
        self.assertEqual(res["capitulos"][0]["idioma"], "PT")
        self.assertEqual(res["capitulos"][1]["numero"], 192)

    def test_smart_discover_chapters_completa_sequencia_pt_com_eng(self) -> None:
        fake_cdp_seq = {
            "titulo": "Obra Mista",
            "capa_url": None,
            "url_obra": "https://mangafire.to/title/obra-mista",
            "paginas_varridas": 2,
            "capitulos": [
                {"href": "https://mangafire.to/title/obra-mista/chapter/100", "text": "Ch. 100", "dataNumber": "", "rowLang": "pt-br"},
                {"href": "https://mangafire.to/title/obra-mista/chapter/150", "text": "Ch. 150", "dataNumber": "", "rowLang": "en"},
            ],
        }
        with patch("mam_ai_engine.web_reader.discover_work_chapters", return_value=fake_cdp_seq):
            res = smart_discover_chapters({"url_obra": "https://mangafire.to/title/obra-mista", "idioma_preferido": "pt-br"})
        self.assertEqual([c["numero"] for c in res["capitulos"]], [100, 150])
        self.assertEqual([c["idioma"] for c in res["capitulos"]], ["PT", "ENG"])

    def test_smart_extract_chapter_pages_e_analyze_reader_dom(self) -> None:
        with patch(
            "mam_ai_engine.web_reader.extract_chapter_pages",
            return_value={"url": "https://exemplo/cap/1", "paginas": ["https://cdn/1.jpg", "https://cdn/2.jpg"]},
        ):
            res = smart_extract_chapter_pages({"url_capitulo": "https://exemplo/cap/1"})
        self.assertEqual(len(res["paginas"]), 2)

        dom_res = analyze_reader_dom({
            "url": "https://mangafire.to/title/jw2-medaka-boxx",
            "candidatos": [{"href": "https://mangafire.to/title/jw2-medaka-boxx/chapter/1", "text": "Ch. 1"}],
        })
        self.assertEqual(dom_res["perfil"]["dominio"], "mangafire.to")
        self.assertEqual(dom_res["perfil"]["padrao_capitulo"], "/chapter/")

    def test_smart_search_works(self) -> None:
        with patch(
            "mam_ai_engine.web_reader.search_works_cdp",
            return_value=[{"fonte_id": "mangafire", "obra_id_fonte": "https://mangafire.to/title/jw2-medaka-boxx", "titulo": "Medaka Box"}],
        ):
            res = smart_search_works({"url_busca": "https://mangafire.to/filter?keyword=medaka", "conector_id": "mangafire"})
        self.assertEqual(len(res["obras"]), 1)
        self.assertEqual(res["obras"][0]["fonte_id"], "mangafire")

    def test_classify_structural_chapter_group_sem_palavra_chapter(self) -> None:
        anchors = [
            {"href": "https://site.exemplo/tag/action", "text": "Action", "parentKey": "DIV.tags"},
            {"href": "https://site.exemplo/v1/101", "text": "Ep 101", "parentKey": "UL.list-eps"},
            {"href": "https://site.exemplo/v1/102", "text": "Ep 102", "parentKey": "UL.list-eps"},
            {"href": "https://site.exemplo/v1/103", "text": "Ep 103", "parentKey": "UL.list-eps"},
        ]
        res = classify_structural_chapter_group(anchors, "https://site.exemplo/serie/obra")
        self.assertEqual(len(res), 3)
        self.assertEqual([r["text"] for r in res], ["Ep 101", "Ep 102", "Ep 103"])

    def test_extract_chapters_from_json_bodies_com_inferencia_template(self) -> None:
        from mam_ai_engine.web_reader import (
            _extract_chapters_from_json_bodies,
            _extract_images_from_json_bodies,
        )

        bodies = [
            (
                "https://api.exemplo/graphql",
                {
                    "data": {
                        "chapters": [
                            {"id": "abc101", "number": 1, "title": "Início", "lang": "pt-br"},
                            {"id": "abc102", "number": 2, "title": "Despertar", "lang": "pt-br"},
                            {"id": "abc102", "number": 2, "title": "Despertar", "lang": "pt-br"},
                        ]
                    }
                },
            )
        ]
        dom_anchors = [{"href": "https://site.exemplo/series/obra/ep-abc101"}]
        caps = _extract_chapters_from_json_bodies(
            bodies, "https://site.exemplo/series/obra", dom_anchors=dom_anchors
        )
        self.assertEqual(len(caps), 2)
        self.assertEqual(caps[0]["href"], "https://site.exemplo/series/obra/ep-abc101")
        self.assertEqual(caps[1]["href"], "https://site.exemplo/series/obra/ep-abc102")
        self.assertEqual(caps[1]["numero"], 2)

        imgs = _extract_images_from_json_bodies(
            [
                (
                    "inline",
                    {
                        "pages": [
                            "https://cdn.exemplo/001.jpg",
                            "https://cdn.exemplo/logo.png",
                            "https://cdn.exemplo/002.webp",
                        ]
                    },
                )
            ]
        )
        self.assertEqual(imgs, ["https://cdn.exemplo/001.jpg", "https://cdn.exemplo/002.webp"])

    def test_classify_page_type_sem_modelos(self):
        from mam_ai_engine.pipeline import classify_page_type

        r_obra = classify_page_type({
            "url": "https://www.nexusmangas.com/obra/slime",
            "html": "<html><body><div>Cap. 148</div><div>Cap. 147</div></body></html>",
        })
        self.assertEqual(r_obra["tipo"], "obra")
        r_ruido = classify_page_type({
            "url": "https://exemplo.org/privacy",
            "html": "<html><body><p>Política de privacidade extensa aqui.</p></body></html>",
        })
        self.assertEqual(r_ruido["tipo"], "ruido_irrelevante")

    def test_interpret_query_e_suggest_work_matches_sem_modelos(self):
        from mam_ai_engine.pipeline import interpret_query, suggest_work_matches

        interp = interpret_query({"consulta": "Solo Leveling: Arise por Chu-Gong em português"})
        self.assertEqual(interp["titulo_principal"], "Solo Leveling: Arise")
        self.assertEqual(interp["autor"], "Chu-Gong")
        self.assertEqual(interp["idioma_desejado"], "pt-br")
        self.assertIn("Solo Leveling", interp["titulos_alternativos"])
        self.assertEqual(interp["modo"], "deterministico_heuristico")

        sug = suggest_work_matches({
            "consulta": "Solo Leveling",
            "autor": "Chu-Gong",
            "candidatos": [
                {"fonte_id": "mangadex", "obra_id_fonte": "1", "titulo": "Solo Leveling", "autor": "Chu-Gong"},
                {"fonte_id": "nexus", "obra_id_fonte": "2", "titulo": "Outro Titulo", "autor": "Desconhecido"},
            ],
        })
        self.assertEqual(len(sug["sugestoes"]), 2)
        self.assertEqual(sug["sugestoes"][0]["fonte_id"], "mangadex")
        self.assertGreater(sug["sugestoes"][0]["confianca"], sug["sugestoes"][1]["confianca"])

    def test_cdp_ssrf_e_models_inspect_restricao_diretorio(self):
        import os
        import tempfile
        from pathlib import Path
        from mam_ai_engine.models_manager import inspecionar_modelo
        from mam_ai_engine.web_reader import _validar_url_externa_ssrf

        with self.assertRaises(ValueError):
            _validar_url_externa_ssrf("http://127.0.0.1:8080/admin")
        with self.assertRaises(ValueError):
            _validar_url_externa_ssrf("file:///etc/passwd")
        _validar_url_externa_ssrf("https://api.mangadex.org/manga")

        with tempfile.TemporaryDirectory() as tmp:
            models_dir = Path(tmp) / "models"
            models_dir.mkdir()
            fora = Path(tmp) / "segredo.onnx"
            fora.write_bytes(b"onnx")
            anterior = os.environ.get("MAM_MODELS_DIR")
            os.environ["MAM_MODELS_DIR"] = str(models_dir)
            try:
                res = inspecionar_modelo(str(fora))
                self.assertFalse(res["disponivel"])
                self.assertIn("fora dos diretórios", res["erro"])
            finally:
                if anterior is None:
                    os.environ.pop("MAM_MODELS_DIR", None)
                else:
                    os.environ["MAM_MODELS_DIR"] = anterior


if __name__ == "__main__":
    unittest.main()
