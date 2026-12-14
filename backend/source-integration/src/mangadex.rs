//! Adaptador autorizado para a API pública do MangaDex (sem DRM ou paywall).

use std::collections::HashMap;
use std::io::{Cursor, Write};

use async_trait::async_trait;
use serde::Deserialize;
use zip::write::{FileOptions, ZipWriter};

use crate::fonte::{CapituloEncontrado, Fonte, FonteError, ObraEncontrada};

const API_BASE: &str = "https://api.mangadex.org";

/// Fonte pública autorizada do MangaDex.
pub struct MangaDexFonte {
    client: reqwest::Client,
}

impl MangaDexFonte {
    pub fn nova() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("MAM-MangaArchiveManager/0.1.0")
            .http1_only()
            .pool_max_idle_per_host(0)
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    async fn enviar_com_retry(
        &self,
        build: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, FonteError> {
        let mut ultimo_erro = None;
        for tentativa in 0..3 {
            match build().send().await {
                Ok(resp) => return Ok(resp),
                Err(e) => {
                    ultimo_erro = Some(e.to_string());
                    if tentativa < 2 {
                        tokio::time::sleep(std::time::Duration::from_millis(300 * (tentativa + 1)))
                            .await;
                    }
                }
            }
        }
        Err(FonteError::Rede(
            ultimo_erro.unwrap_or_else(|| "Falha de rede ao consultar MangaDex".to_string()),
        ))
    }
}

impl Default for MangaDexFonte {
    fn default() -> Self {
        Self::nova()
    }
}

#[derive(Deserialize)]
struct ListaResponse<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct MangaItem {
    id: String,
    attributes: MangaAttrs,
    #[serde(default)]
    relationships: Vec<RelationshipItem>,
}

#[derive(Deserialize)]
struct RelationshipItem {
    #[serde(rename = "type")]
    rel_type: String,
    #[serde(default)]
    attributes: Option<CoverAttrs>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoverAttrs {
    file_name: Option<String>,
}

#[derive(Deserialize)]
struct MangaAttrs {
    title: HashMap<String, String>,
    #[serde(default)]
    description: HashMap<String, String>,
}

#[derive(Deserialize)]
struct FeedItem {
    id: String,
    attributes: FeedAttrs,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FeedAttrs {
    chapter: Option<String>,
    title: Option<String>,
    translated_language: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtHomeResponse {
    base_url: String,
    chapter: AtHomeChapter,
}

#[derive(Deserialize)]
struct AtHomeChapter {
    hash: String,
    data: Vec<String>,
}

fn escolher_texto(mapa: &HashMap<String, String>) -> Option<String> {
    mapa.get("pt-br")
        .or_else(|| mapa.get("en"))
        .or_else(|| mapa.values().next())
        .cloned()
}

#[async_trait]
impl Fonte for MangaDexFonte {
    fn id(&self) -> &str {
        "mangadex"
    }

    fn nome(&self) -> &str {
        "MangaDex (API Pública)"
    }

    fn eh_autorizada(&self) -> bool {
        true
    }

    async fn buscar_obras(&self, consulta: &str) -> Result<Vec<ObraEncontrada>, FonteError> {
        let resp = self
            .enviar_com_retry(|| {
                self.client
                    .get(format!("{}/manga", API_BASE))
                    .query(&[("title", consulta), ("limit", "15"), ("includes[]", "cover_art")])
            })
            .await?;

        if !resp.status().is_success() {
            return Err(FonteError::Rede(format!("HTTP {}", resp.status())));
        }

        let body: ListaResponse<MangaItem> = resp
            .json()
            .await
            .map_err(|e| FonteError::Desconhecido(e.to_string()))?;

        Ok(body
            .data
            .into_iter()
            .map(|m| {
                let capa_url = m
                    .relationships
                    .iter()
                    .find(|r| r.rel_type == "cover_art")
                    .and_then(|r| r.attributes.as_ref())
                    .and_then(|a| a.file_name.as_ref())
                    .map(|fname| {
                        format!("https://uploads.mangadex.org/covers/{}/{}.256.jpg", m.id, fname)
                    });
                ObraEncontrada {
                    obra_id_fonte: m.id,
                    titulo: escolher_texto(&m.attributes.title).unwrap_or_else(|| "Sem título".to_string()),
                    autor: None,
                    descricao: escolher_texto(&m.attributes.description),
                    capa_url,
                }
            })
            .collect())
    }

    async fn listar_capitulos(
        &self,
        obra_id_fonte: &str,
    ) -> Result<Vec<CapituloEncontrado>, FonteError> {
        let mut todos_brutos: Vec<FeedItem> = Vec::new();
        for page in 0..5 {
            let offset = (page * 100).to_string();
            let resp = self
                .enviar_com_retry(|| {
                    self.client
                        .get(format!("{}/manga/{}/feed", API_BASE, obra_id_fonte))
                        .query(&[
                            ("limit", "100"),
                            ("offset", offset.as_str()),
                            ("order[chapter]", "asc"),
                            ("includeExternalUrl", "0"),
                            ("translatedLanguage[]", "pt-br"),
                            ("translatedLanguage[]", "en"),
                            ("translatedLanguage[]", "ja"),
                        ])
                })
                .await?;

            if !resp.status().is_success() {
                if todos_brutos.is_empty() {
                    return Err(FonteError::Rede(format!("HTTP {}", resp.status())));
                }
                break;
            }

            let body: ListaResponse<FeedItem> = resp
                .json()
                .await
                .map_err(|e| FonteError::Desconhecido(e.to_string()))?;
            let qtd = body.data.len();
            todos_brutos.extend(body.data);
            if qtd < 100 {
                break;
            }
        }

        Ok(deduplicar_capitulos_mangadex(todos_brutos))
    }

    async fn obter_capitulo(&self, capitulo_id_fonte: &str) -> Result<Vec<u8>, FonteError> {
        let resp = self
            .enviar_com_retry(|| {
                self.client
                    .get(format!("{}/at-home/server/{}", API_BASE, capitulo_id_fonte))
            })
            .await?;

        if !resp.status().is_success() {
            return Err(FonteError::Rede(format!("HTTP {}", resp.status())));
        }

        let at_home: AtHomeResponse = resp
            .json()
            .await
            .map_err(|e| FonteError::Desconhecido(e.to_string()))?;

        if at_home.chapter.data.is_empty() {
            return Err(FonteError::Desconhecido(
                "Capítulo sem páginas disponíveis na fonte (link externo ou indisponível)."
                    .to_string(),
            ));
        }

        let mut buffer = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buffer);
            let options = FileOptions::default();

            for (idx, arquivo) in at_home.chapter.data.iter().enumerate() {
                let url_img = format!(
                    "{}/data/{}/{}",
                    at_home.base_url, at_home.chapter.hash, arquivo
                );
                let img_resp = self
                    .client
                    .get(&url_img)
                    .send()
                    .await
                    .map_err(|e| FonteError::Rede(e.to_string()))?;
                if !img_resp.status().is_success() {
                    return Err(FonteError::Rede(format!(
                        "Falha ao baixar imagem {}: HTTP {}",
                        arquivo,
                        img_resp.status()
                    )));
                }
                let bytes = img_resp
                    .bytes()
                    .await
                    .map_err(|e| FonteError::Rede(e.to_string()))?;

                let ext = arquivo.rsplit('.').next().unwrap_or("jpg");
                let nome_entrada = format!("{:04}.{}", idx + 1, ext);
                zip.start_file(nome_entrada, options)
                    .map_err(|e| FonteError::Desconhecido(e.to_string()))?;
                zip.write_all(&bytes)
                    .map_err(|e| FonteError::Desconhecido(e.to_string()))?;
            }

            zip.finish().map_err(|e| FonteError::Desconhecido(e.to_string()))?;
        }

        Ok(buffer.into_inner())
    }
}

fn deduplicar_capitulos_mangadex(itens: Vec<FeedItem>) -> Vec<CapituloEncontrado> {
    let mut out: Vec<CapituloEncontrado> = Vec::new();
    let mut indices: std::collections::HashMap<(String, String), usize> =
        std::collections::HashMap::new();

    for c in itens {
        let cap_raw = c
            .attributes
            .chapter
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let num = cap_raw.parse::<f32>().ok().map(|n| n.trunc() as i32);
        let idioma = c.attributes.translated_language.as_deref().map(|lang| {
            match lang.to_lowercase().as_str() {
                "en" => "ENG".to_string(),
                "pt-br" | "pt" => "PT".to_string(),
                "ja" | "jp" => "JPN".to_string(),
                outro => outro.to_uppercase(),
            }
        });
        let titulo = c
            .attributes
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let candidato = CapituloEncontrado {
            capitulo_id_fonte: c.id.clone(),
            numero: num,
            titulo: titulo.clone(),
            url: Some(format!("https://mangadex.org/chapter/{}", c.id)),
            idioma: idioma.clone(),
        };

        if cap_raw.is_empty() {
            out.push(candidato);
            continue;
        }

        let chave = (cap_raw, idioma.unwrap_or_default());
        if let Some(&idx) = indices.get(&chave) {
            if out[idx].titulo.is_none() && titulo.is_some() {
                out[idx] = candidato;
            }
        } else {
            indices.insert(chave, out.len());
            out.push(candidato);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplica_multiplas_scans_do_mesmo_capitulo_preservando_titulo_e_idiomas() {
        let itens = vec![
            FeedItem {
                id: "cap1-pt-sem-titulo".to_string(),
                attributes: FeedAttrs {
                    chapter: Some("1".to_string()),
                    title: None,
                    translated_language: Some("pt-br".to_string()),
                },
            },
            FeedItem {
                id: "cap1-pt-com-titulo".to_string(),
                attributes: FeedAttrs {
                    chapter: Some("1".to_string()),
                    title: Some("O Sonho Profético".to_string()),
                    translated_language: Some("pt-br".to_string()),
                },
            },
            FeedItem {
                id: "cap1-en".to_string(),
                attributes: FeedAttrs {
                    chapter: Some("1".to_string()),
                    title: Some("The Prophetic Dream".to_string()),
                    translated_language: Some("en".to_string()),
                },
            },
            FeedItem {
                id: "cap1-5-pt".to_string(),
                attributes: FeedAttrs {
                    chapter: Some("1.5".to_string()),
                    title: Some("Extra".to_string()),
                    translated_language: Some("pt-br".to_string()),
                },
            },
        ];

        let res = deduplicar_capitulos_mangadex(itens);
        assert_eq!(res.len(), 3);
        assert_eq!(res[0].capitulo_id_fonte, "cap1-pt-com-titulo");
        assert_eq!(res[0].idioma.as_deref(), Some("PT"));
        assert_eq!(res[1].capitulo_id_fonte, "cap1-en");
        assert_eq!(res[1].idioma.as_deref(), Some("ENG"));
        assert_eq!(res[2].capitulo_id_fonte, "cap1-5-pt");
    }
}
