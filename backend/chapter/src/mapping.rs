//! Mapeamento Flexível de Volumes e Capítulos (`ChapterMapping`).
//!
//! Relaciona capítulos entre múltiplas fontes considerando numeração fracionária/textual,
//! volume, idioma, edição, data de publicação e capítulos especiais/extras,
//! sem presumir que numeração idêntica significa conteúdo idêntico.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChapterKind {
    Normal,
    Especial,
    Extra,
    Omake,
}

impl ChapterKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Especial => "especial",
            Self::Extra => "extra",
            Self::Omake => "omake",
        }
    }

    pub fn detectar(numero_texto: &str, titulo: Option<&str>) -> Self {
        let comb = format!("{} {}", numero_texto, titulo.unwrap_or("")).to_lowercase();
        if comb.contains("omake") {
            Self::Omake
        } else if comb.contains("extra") || comb.contains("bonus") {
            Self::Extra
        } else if comb.contains("especial") || comb.contains("special") || comb.contains("sidestory") {
            Self::Especial
        } else {
            Self::Normal
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalChapterRef {
    pub fonte_id: String,
    pub id_capitulo_externo: String,
    pub numero_texto: String,
    pub volume_texto: Option<String>,
    pub edicao: Option<String>,
    pub tipo: ChapterKind,
    pub idioma: Option<String>,
    pub titulo: Option<String>,
    pub url_origem: Option<String>,
    pub data_publicacao: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChapterEquivalence {
    Equivalente,
    SegmentacaoDiferente,
    EdicaoOuIdiomaDistinto,
    NaoEquivalente,
}

pub struct ChapterMapping;

impl ChapterMapping {
    fn base_inteira(num_txt: &str) -> Option<i32> {
        let head = num_txt.trim().split(['.', '-', '_']).next()?.trim();
        head.parse::<i32>().ok()
    }

    fn eh_fracionario(num_txt: &str) -> bool {
        let t = num_txt.trim();
        t.contains('.') || t.contains('-')
    }

    /// Gera chave canônica preservando tipo, número textual, edição e idioma para evitar colisões.
    pub fn chave_canonica(r: &ExternalChapterRef) -> String {
        let lang = r
            .idioma
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("und")
            .to_lowercase();
        let ed = r
            .edicao
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("padrao")
            .to_lowercase();
        format!(
            "{}:{}:{}:{}",
            r.tipo.as_str(),
            r.numero_texto.trim().to_lowercase(),
            lang,
            ed
        )
    }

    /// Compara duas referências de capítulos de fontes potencialmente distintas.
    pub fn comparar(a: &ExternalChapterRef, b: &ExternalChapterRef) -> ChapterEquivalence {
        if a.fonte_id == b.fonte_id && a.id_capitulo_externo == b.id_capitulo_externo {
            return ChapterEquivalence::Equivalente;
        }
        if a.tipo != b.tipo {
            return ChapterEquivalence::NaoEquivalente;
        }

        let na = a.numero_texto.trim().to_lowercase();
        let nb = b.numero_texto.trim().to_lowercase();
        if na == nb {
            let lang_diff = a.idioma.as_deref().map(str::to_lowercase)
                != b.idioma.as_deref().map(str::to_lowercase);
            let ed_diff = a.edicao.as_deref().map(str::to_lowercase)
                != b.edicao.as_deref().map(str::to_lowercase);
            if lang_diff || ed_diff {
                return ChapterEquivalence::EdicaoOuIdiomaDistinto;
            }
            return ChapterEquivalence::Equivalente;
        }

        // Mesma parte inteira, mas segmentação fracionária diferente (ex.: "10" vs "10.1" / "10.2")
        if let (Some(ia), Some(ib)) = (Self::base_inteira(&na), Self::base_inteira(&nb)) {
            if ia == ib && (Self::eh_fracionario(&na) || Self::eh_fracionario(&nb)) {
                return ChapterEquivalence::SegmentacaoDiferente;
            }
        }

        ChapterEquivalence::NaoEquivalente
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mam_core::{CaminhoRelativo, CapituloId, ObraId};
    use mam_database::Database;

    #[test]
    fn distingue_segmentacao_fracionaria_extras_edicao_e_idioma() {
        let cap10_pt = ExternalChapterRef {
            fonte_id: "mangadex".to_string(),
            id_capitulo_externo: "c10".to_string(),
            numero_texto: "10".to_string(),
            volume_texto: Some("2".to_string()),
            edicao: Some("tankobon".to_string()),
            tipo: ChapterKind::Normal,
            idioma: Some("pt-br".to_string()),
            titulo: Some("A Batalha".to_string()),
            url_origem: None,
            data_publicacao: None,
        };
        let cap10_1_pt = ExternalChapterRef {
            fonte_id: "nexusmangas".to_string(),
            id_capitulo_externo: "c10-1".to_string(),
            numero_texto: "10.1".to_string(),
            volume_texto: None,
            edicao: Some("revista".to_string()),
            tipo: ChapterKind::Normal,
            idioma: Some("pt-br".to_string()),
            titulo: Some("Parte 1".to_string()),
            url_origem: None,
            data_publicacao: None,
        };
        let cap10_en = ExternalChapterRef {
            fonte_id: "mangafire".to_string(),
            id_capitulo_externo: "c10-en".to_string(),
            idioma: Some("en".to_string()),
            ..cap10_pt.clone()
        };
        let cap10_extra = ExternalChapterRef {
            fonte_id: "mangadex".to_string(),
            id_capitulo_externo: "c10-ex".to_string(),
            tipo: ChapterKind::detectar("10", Some("Extra Omake")),
            ..cap10_pt.clone()
        };

        assert_eq!(
            ChapterMapping::comparar(&cap10_pt, &cap10_1_pt),
            ChapterEquivalence::SegmentacaoDiferente
        );
        assert_eq!(
            ChapterMapping::comparar(&cap10_pt, &cap10_en),
            ChapterEquivalence::EdicaoOuIdiomaDistinto
        );
        assert_eq!(
            ChapterMapping::comparar(&cap10_pt, &cap10_extra),
            ChapterEquivalence::NaoEquivalente
        );
        assert_ne!(
            ChapterMapping::chave_canonica(&cap10_pt),
            ChapterMapping::chave_canonica(&cap10_en)
        );
    }

    #[tokio::test]
    async fn persiste_e_consulta_procedencia_em_capitulos_mapeamento() {
        let base = std::env::temp_dir().join(format!("mam_chap_map_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        let db = Database::abrir(base.join("database.db"), base.clone())
            .await
            .unwrap();

        let obra_id = ObraId::new();
        let cap_id = CapituloId::new();
        let caminho = CaminhoRelativo::from_str("Manga/Slime/Capitulo_0148.cbz".to_string());
        db.criar_obra(obra_id, "Slime".to_string(), caminho.clone(), Some("nexusmangas".to_string()))
            .await
            .unwrap();
        db.criar_capitulo(cap_id, None, obra_id, 148, Some("À Terra Prometida".to_string()), caminho, 41)
            .await
            .unwrap();

        db.registrar_mapeamento_capitulo(
            cap_id,
            "nexusmangas",
            "slime-148",
            "148",
            None,
            Some("web"),
            "normal",
            Some("pt-br"),
            Some("https://www.nexusmangas.com/capitulo/tensei-shitara-slime-datta-ken/148"),
            Some("2026-11-30"),
        )
        .await
        .unwrap();

        let maps = db.listar_mapeamentos_capitulo(cap_id).await.unwrap();
        assert_eq!(maps.len(), 1);
        assert_eq!(maps[0].0, "nexusmangas");
        assert_eq!(maps[0].2, "148");
        assert_eq!(maps[0].5, "normal");

        let _ = std::fs::remove_dir_all(&base);
    }
}
