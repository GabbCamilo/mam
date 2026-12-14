import json
import os
import sys
import time
import unittest
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "ai-engine"))

from mam_ai_engine.web_reader import _validar_url_externa_ssrf, search_works_cdp  # noqa: E402

DEFAULT_SITES_PATH = ROOT / "connectors" / "default_sites.json"

EXAMPLE_QUERY_BY_CONNECTOR = {
    "mangadex": "Dragon Ball",
    "mangafire": "Medaka Box",
    "mangalivre": "Solo Leveling",
    "weebcentral": "One Piece",
    "mangaball": "Naruto",
    "atsumaru": "Bleach",
    "onisaga": "Solo Leveling",
    "kagane": "Chainsaw Man",
    "aquareader": "Solo Leveling",
    "comick": "Frieren",
    "comix": "Dandadan",
    "mangadot": "Solo Leveling",
    "mangabuddy": "One Piece",
    "qtoon": "Solo Leveling",
    "specterscans": "Solo Leveling",
    "mangago": "Haikyuu",
    "allmanga": "One Piece",
    "mangagoku": "Naruto",
    "asurascans": "Solo Leveling",
    "batcave": "Batman",
    "readcomicsonline": "Spider-Man",
    "mangahub": "Naruto",
    "mangakatana": "One Piece",
    "mgread": "Solo Leveling",
    "mangaxo": "Naruto",
    "kingofshojo": "Solo Leveling",
    "nexusmangas": "Tensei Shitara Slime",
    "mangax": "Blue",
}


class TestConnectorsMatrix(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        with open(DEFAULT_SITES_PATH, encoding="utf-8") as f:
            cls.catalog = json.load(f)
        cls.sites = cls.catalog["sites"]

    def test_all_connectors_have_example_and_valid_search_contract(self) -> None:
        self.assertGreaterEqual(len(self.sites), 28)
        for site in self.sites:
            cid = site["id"]
            self.assertIn(cid, EXAMPLE_QUERY_BY_CONNECTOR, f"Missing example query for {cid}")
            self.assertTrue(site.get("dominios"), f"Missing dominios for {cid}")
            self.assertTrue(site.get("padroes_url_capitulo"), f"Missing padroes_url_capitulo for {cid}")

            if cid == "mangadex":
                self.assertTrue(site.get("habilitado", True))
                continue
            if cid == "mangax":
                self.assertFalse(site.get("habilitado", True))

            url_busca = site.get("url_busca")
            self.assertTrue(url_busca and "{query}" in url_busca, f"Connector {cid} missing {{query}} url_busca")
            query_enc = urllib.parse.quote_plus(EXAMPLE_QUERY_BY_CONNECTOR[cid])
            resolved = url_busca.replace("{query}", query_enc)
            _validar_url_externa_ssrf(resolved)

    @unittest.skipUnless(
        os.environ.get("MAM_ONLINE_CONNECTOR_TEST") == "1",
        "Set MAM_ONLINE_CONNECTOR_TEST=1 to run live online connector probes",
    )
    def test_live_online_probe_per_connector(self) -> None:
        report = []
        for site in self.sites:
            cid = site["id"]
            if site.get("habilitado") is False:
                report.append({"id": cid, "status": "skipped_disabled"})
                continue
            query = EXAMPLE_QUERY_BY_CONNECTOR[cid]
            t0 = time.monotonic()
            if cid == "mangadex":
                try:
                    req = urllib.request.Request(
                        f"https://api.mangadex.org/manga?title={urllib.parse.quote(query)}&limit=3",
                        headers={"User-Agent": "MAM-Test/0.1.0"},
                    )
                    with urllib.request.urlopen(req, timeout=12) as resp:
                        data = json.loads(resp.read().decode("utf-8"))
                    count = len(data.get("data") or [])
                    report.append({"id": cid, "status": "ok" if count > 0 else "empty", "count": count, "ms": int((time.monotonic() - t0) * 1000)})
                except Exception as exc:
                    report.append({"id": cid, "status": "error", "error": str(exc), "ms": int((time.monotonic() - t0) * 1000)})
                continue

            url_busca = site["url_busca"].replace("{query}", urllib.parse.quote_plus(query))
            try:
                items = search_works_cdp(url_busca, conector_id=cid)
                report.append({
                    "id": cid,
                    "status": "ok" if items else "empty",
                    "count": len(items),
                    "sample": items[0].get("titulo") if items else None,
                    "ms": int((time.monotonic() - t0) * 1000),
                })
            except Exception as exc:
                msg = str(exc)
                status = "cloudflare" if "CLOUDFLARE" in msg else "error"
                report.append({"id": cid, "status": status, "error": msg[:160], "ms": int((time.monotonic() - t0) * 1000)})

        report_path = ROOT / "ai-engine" / "tests" / "_connectors_live_report.json"
        report_path.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
        ok_count = sum(1 for r in report if r["status"] == "ok")
        self.assertGreaterEqual(ok_count, 1, f"Expected at least 1 live connector ok, got: {report}")


if __name__ == "__main__":
    unittest.main()
