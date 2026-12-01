//! Resolução de Identidade de Obras (`WorkIdentityResolver`).
//!
//! Relaciona registros externos à mesma obra interna (`ObraId`) usando identificadores
//! externos, títulos normalizados, títulos alternativos, autores, ano e idioma,
//! impedindo fusão automática de homônimos ambíguos.

use std::collections::HashSet;

use mam_core::ObraId;
use serde::{Deserialize, Serialize};

/// Metadados de um registro candidato (externo ou local) para resolução de identidade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityCandidate {
    pub fonte_id: String,
    pub id_externo: String,
    pub titulo_principal: String,
    #[serde(default)]
    pub titulos_alternativos: Vec<String>,
    #[serde(default)]
    pub autores: Vec<String>,
    pub ano: Option<i32>,
    pub idioma: Option<String>,
}

/// Registro local existente na biblioteca para comparação.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExistingWorkProfile {
    pub obra_id: ObraId,
    pub titulo_principal: String,
    #[serde(default)]
    pub titulos_alternativos: Vec<String>,
    #[serde(default)]
    pub autores: Vec<String>,
    pub ano: Option<i32>,
    pub idioma: Option<String>,
    /// Pares `(fonte_id, id_externo)` já vinculados a esta obra.
    #[serde(default)]
    pub ids_externos: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityMatchOutcome {
    AssociadaAutomatica,
    RevisaoPendente,
    NovaObra,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityMatchDecision {
    pub outcome: IdentityMatchOutcome,
    pub obra_id: Option<ObraId>,
    pub confianca: f64,
    pub evidencias: Vec<String>,
}

pub struct WorkIdentityResolver;

impl WorkIdentityResolver {
    fn normalizar_texto(s: &str) -> String {
        s.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn tokens(s: &str) -> HashSet<String> {
        Self::normalizar_texto(s)
            .split_whitespace()
            .map(str::to_string)
            .collect()
    }

    fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
        if a.is_empty() || b.is_empty() {
            return 0.0;
        }
        let inter = a.intersection(b).count() as f64;
        let uni = a.union(b).count() as f64;
        if uni == 0.0 {
            0.0
        } else {
            inter / uni
        }
    }

    /// Avalia um candidato externo contra os perfis locais existentes.
    /// Nunca funde automaticamente obras homônimas com autores ou anos divergentes.
    pub fn resolver(
        candidato: &IdentityCandidate,
        existentes: &[ExistingWorkProfile],
    ) -> IdentityMatchDecision {
        let mut melhor: Option<(ObraId, f64, Vec<String>, bool)> = None;

        let mut titulos_cand = vec![Self::normalizar_texto(&candidato.titulo_principal)];
        for alt in &candidato.titulos_alternativos {
            let n = Self::normalizar_texto(alt);
            if !n.is_empty() && !titulos_cand.contains(&n) {
                titulos_cand.push(n);
            }
        }
        let autores_cand: HashSet<String> = candidato
            .autores
            .iter()
            .map(|a| Self::normalizar_texto(a))
            .filter(|a| !a.is_empty())
            .collect();

        for perfil in existentes {
            let mut evidencias = Vec::new();
            // 1. Identificador externo exato na mesma fonte
            if perfil
                .ids_externos
                .iter()
                .any(|(f, id)| f == &candidato.fonte_id && id == &candidato.id_externo)
            {
                return IdentityMatchDecision {
                    outcome: IdentityMatchOutcome::AssociadaAutomatica,
                    obra_id: Some(perfil.obra_id),
                    confianca: 0.99,
                    evidencias: vec![format!(
                        "id_externo_exato:{}:{}",
                        candidato.fonte_id, candidato.id_externo
                    )],
                };
            }

            let mut titulos_perf = vec![Self::normalizar_texto(&perfil.titulo_principal)];
            for alt in &perfil.titulos_alternativos {
                let n = Self::normalizar_texto(alt);
                if !n.is_empty() && !titulos_perf.contains(&n) {
                    titulos_perf.push(n);
                }
            }

            let mut sim_titulo = 0.0f64;
            for tc in &titulos_cand {
                for tp in &titulos_perf {
                    if !tc.is_empty() && tc == tp {
                        sim_titulo = 1.0;
                    } else {
                        let s = Self::jaccard(&Self::tokens(tc), &Self::tokens(tp));
                        if s > sim_titulo {
                            sim_titulo = s;
                        }
                    }
                }
            }
            if sim_titulo == 0.0 {
                continue;
            }
            if sim_titulo >= 0.99 {
                evidencias.push("titulo_ou_alternativo_exato".to_string());
            } else {
                evidencias.push(format!("similaridade_titulo:{:.2}", sim_titulo));
            }

            let autores_perf: HashSet<String> = perfil
                .autores
                .iter()
                .map(|a| Self::normalizar_texto(a))
                .filter(|a| !a.is_empty())
                .collect();

            let mut conflito_homonimo = false;
            let mut bonus_autor = 0.0f64;
            if !autores_cand.is_empty() && !autores_perf.is_empty() {
                if autores_cand.intersection(&autores_perf).next().is_some() {
                    bonus_autor = 0.25;
                    evidencias.push("autor_coincidente".to_string());
                } else {
                    conflito_homonimo = true;
                    evidencias.push("conflito_autor_homonimo".to_string());
                }
            }

            let mut bonus_ano = 0.0f64;
            if let (Some(ac), Some(ap)) = (candidato.ano, perfil.ano) {
                if ac == ap {
                    bonus_ano = 0.1;
                    evidencias.push("ano_coincidente".to_string());
                } else if (ac - ap).abs() >= 2 {
                    conflito_homonimo = true;
                    evidencias.push("conflito_ano_homonimo".to_string());
                }
            }

            let score = (sim_titulo * 0.65 + bonus_autor + bonus_ano).clamp(0.0, 0.98);
            let substituir = match &melhor {
                None => true,
                Some((_, s_prev, _, _)) => score > *s_prev,
            };
            if substituir {
                melhor = Some((perfil.obra_id, score, evidencias, conflito_homonimo));
            }
        }

        match melhor {
            Some((obra_id, score, evidencias, conflito_homonimo)) => {
                if conflito_homonimo && score >= 0.45 {
                    IdentityMatchDecision {
                        outcome: IdentityMatchOutcome::RevisaoPendente,
                        obra_id: Some(obra_id),
                        confianca: score.min(0.75),
                        evidencias,
                    }
                } else if score >= 0.85 {
                    IdentityMatchDecision {
                        outcome: IdentityMatchOutcome::AssociadaAutomatica,
                        obra_id: Some(obra_id),
                        confianca: score,
                        evidencias,
                    }
                } else if score >= 0.55 {
                    IdentityMatchDecision {
                        outcome: IdentityMatchOutcome::RevisaoPendente,
                        obra_id: Some(obra_id),
                        confianca: score,
                        evidencias,
                    }
                } else {
                    IdentityMatchDecision {
                        outcome: IdentityMatchOutcome::NovaObra,
                        obra_id: None,
                        confianca: score,
                        evidencias,
                    }
                }
            }
            None => IdentityMatchDecision {
                outcome: IdentityMatchOutcome::NovaObra,
                obra_id: None,
                confianca: 0.0,
                evidencias: Vec::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mam_core::CaminhoRelativo;
    use mam_database::Database;

    #[test]
    fn associa_por_titulo_alternativo_e_bloqueia_homonimos_divergentes() {
        let obra_medaka = ObraId::new();
        let existentes = vec![ExistingWorkProfile {
            obra_id: obra_medaka,
            titulo_principal: "Medaka Box".to_string(),
            titulos_alternativos: vec!["めだかボックス".to_string()],
            autores: vec!["Nisio Isin".to_string()],
            ano: Some(2009),
            idioma: Some("ja".to_string()),
            ids_externos: vec![("mangadex".to_string(), "md-medaka".to_string())],
        }];

        // Mesma obra vinda de outra fonte com título alternativo + mesmo autor + ano
        let cand_igual = IdentityCandidate {
            fonte_id: "mangafire".to_string(),
            id_externo: "mf-99".to_string(),
            titulo_principal: "めだかボックス".to_string(),
            titulos_alternativos: vec!["Medaka Box".to_string()],
            autores: vec!["Nisio Isin".to_string()],
            ano: Some(2009),
            idioma: Some("pt-br".to_string()),
        };
        let dec_igual = WorkIdentityResolver::resolver(&cand_igual, &existentes);
        assert_eq!(dec_igual.outcome, IdentityMatchOutcome::AssociadaAutomatica);
        assert_eq!(dec_igual.obra_id, Some(obra_medaka));

        // Obra homônima ("Medaka Box") mas com autor e ano diferentes -> NÃO funde automaticamente
        let cand_homonimo = IdentityCandidate {
            fonte_id: "outra-fonte".to_string(),
            id_externo: "of-77".to_string(),
            titulo_principal: "Medaka Box".to_string(),
            titulos_alternativos: Vec::new(),
            autores: vec!["Outro Autor".to_string()],
            ano: Some(2022),
            idioma: Some("pt-br".to_string()),
        };
        let dec_hom = WorkIdentityResolver::resolver(&cand_homonimo, &existentes);
        assert_eq!(dec_hom.outcome, IdentityMatchOutcome::RevisaoPendente);
        assert_ne!(dec_hom.outcome, IdentityMatchOutcome::AssociadaAutomatica);
    }

    #[tokio::test]
    async fn historico_vinculo_e_desvinculo_multifonte_no_sqlite() {
        let base = std::env::temp_dir().join(format!("mam_id_db_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        let db = Database::abrir(base.join("database.db"), base.clone())
            .await
            .unwrap();

        let obra_id = ObraId::new();
        db.criar_obra(
            obra_id,
            "Tensei Shitara Slime Datta Ken".to_string(),
            CaminhoRelativo::from_str("Manga/Slime".to_string()),
            Some("mangadex".to_string()),
        )
        .await
        .unwrap();

        db.vincular_obra_fonte(
            obra_id,
            "mangadex",
            "md-slime",
            Some("https://mangadex.org/title/md-slime"),
            0.99,
            "id_externo",
            "[\"id_externo_exato\"]",
        )
        .await
        .unwrap();
        db.vincular_obra_fonte(
            obra_id,
            "nexusmangas",
            "tensei-shitara-slime-datta-ken",
            Some("https://www.nexusmangas.com/obra/tensei-shitara-slime-datta-ken"),
            0.92,
            "titulo_autor",
            "[\"titulo_exato\"]",
        )
        .await
        .unwrap();

        assert_eq!(
            db.buscar_obra_por_fonte_externa("nexusmangas", "tensei-shitara-slime-datta-ken")
                .await
                .unwrap(),
            Some(obra_id)
        );
        let fontes = db.listar_fontes_da_obra(obra_id).await.unwrap();
        assert_eq!(fontes.len(), 2);

        assert!(db
            .desvincular_obra_fonte(obra_id, "nexusmangas", "tensei-shitara-slime-datta-ken", None)
            .await
            .unwrap());
        let hist = db.listar_historico_associacoes(obra_id).await.unwrap();
        assert_eq!(hist.len(), 3);
        assert_eq!(hist[0].0, "vinculada");
        assert_eq!(hist[1].0, "vinculada");
        assert_eq!(hist[2].0, "desvinculada");

        let _ = std::fs::remove_dir_all(&base);
    }
}
