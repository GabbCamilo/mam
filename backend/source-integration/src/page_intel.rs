//! Reconhecimento Estruturado de Páginas (`PageIntelligence`).
//!
//! Classifica páginas web de forma determinística (sem assumir layout único) em:
//! `Obra`, `Volume`, `Capitulo`, `Busca`, `RuidoIrrelevante` ou `InsuficienteAmbiguo`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageType {
    Obra,
    Volume,
    Capitulo,
    Busca,
    RuidoIrrelevante,
    InsuficienteAmbiguo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageClassification {
    pub tipo: PageType,
    pub confianca: f32,
    pub sinais: Vec<String>,
    pub tem_navegacao_leitura: bool,
}

pub struct PageIntelligence;

impl PageIntelligence {
    /// Classifica uma página a partir da URL e do HTML bruto (tratado como dado não confiável).
    pub fn classificar(url: &str, html: &str) -> PageClassification {
        let u_lower = url.trim().to_lowercase();
        let h_lower = html.to_lowercase();
        let mut sinais = Vec::new();

        // 1. Ruído institucional / login / erro evidente
        let eh_ruido_url = [
            "/login",
            "/register",
            "/privacy",
            "/terms",
            "/dmca",
            "/contact",
            "/about",
            "/faq",
        ]
        .iter()
        .any(|p| u_lower.contains(p));
        let tem_just_a_moment =
            h_lower.contains("<title>just a moment") || h_lower.contains("/cdn-cgi/challenge-platform/");
        if eh_ruido_url || tem_just_a_moment {
            sinais.push(if tem_just_a_moment {
                "challenge_protecao".to_string()
            } else {
                "rota_institucional_ou_auth".to_string()
            });
            return PageClassification {
                tipo: PageType::RuidoIrrelevante,
                confianca: 0.92,
                sinais,
                tem_navegacao_leitura: false,
            };
        }

        if html.trim().len() < 40 {
            sinais.push("html_vazio_ou_minimo".to_string());
            return PageClassification {
                tipo: PageType::InsuficienteAmbiguo,
                confianca: 0.25,
                sinais,
                tem_navegacao_leitura: false,
            };
        }

        // 2. Sinais de página de busca
        let eh_busca_url = u_lower.contains("?s=")
            || u_lower.contains("?q=")
            || u_lower.contains("?text=")
            || u_lower.contains("/search")
            || u_lower.contains("/filter?");
        if eh_busca_url {
            sinais.push("url_parametro_busca".to_string());
            return PageClassification {
                tipo: PageType::Busca,
                confianca: 0.85,
                sinais,
                tem_navegacao_leitura: false,
            };
        }

        // 3. Contagem de imagens de leitura vs links de capítulos
        let qtd_imgs = h_lower.matches("<img").count();
        let qtd_links_cap = ["/chapter/", "/chapters/", "/capitulo/", "/capitulo-", "/read/"]
            .iter()
            .map(|p| h_lower.matches(p).count())
            .sum::<usize>();
        let tem_nav_leitura = h_lower.contains("next")
            || h_lower.contains("próximo")
            || h_lower.contains("proximo")
            || h_lower.contains("prev")
            || h_lower.contains("anterior");

        let url_capitulo = [
            "/chapter/",
            "/chapters/",
            "/capitulo/",
            "/capitulo-",
            "/chapter-",
            "/read/",
            "/viewer",
            "episode_no=",
            "chapter_id=",
        ]
        .iter()
        .any(|p| u_lower.contains(p));

        let url_volume = u_lower.contains("/volume/") || u_lower.contains("/vol-");
        let url_obra = [
            "/title/",
            "/manga/",
            "/series/",
            "/obra/",
            "/comic/",
            "/webtoon/",
        ]
        .iter()
        .any(|p| u_lower.contains(p));

        if url_capitulo || (qtd_imgs >= 5 && qtd_links_cap <= 2 && !url_obra) {
            if url_capitulo {
                sinais.push("url_padrao_capitulo".to_string());
            }
            if qtd_imgs >= 5 {
                sinais.push(format!("sequencia_imagens:{}", qtd_imgs));
            }
            return PageClassification {
                tipo: PageType::Capitulo,
                confianca: if url_capitulo && qtd_imgs >= 3 { 0.95 } else { 0.82 },
                sinais,
                tem_navegacao_leitura: tem_nav_leitura,
            };
        }

        if url_volume {
            sinais.push("url_padrao_volume".to_string());
            return PageClassification {
                tipo: PageType::Volume,
                confianca: 0.84,
                sinais,
                tem_navegacao_leitura: tem_nav_leitura,
            };
        }

        let tem_cards_cap = h_lower.contains("cap. ") || h_lower.contains("capítulo ");
        if url_obra || qtd_links_cap >= 2 || tem_cards_cap {
            if url_obra {
                sinais.push("url_padrao_obra".to_string());
            }
            if qtd_links_cap >= 2 {
                sinais.push(format!("links_capitulo:{}", qtd_links_cap));
            }
            if tem_cards_cap {
                sinais.push("cards_capitulo_dom".to_string());
            }
            return PageClassification {
                tipo: PageType::Obra,
                confianca: if url_obra { 0.92 } else { 0.80 },
                sinais,
                tem_navegacao_leitura: tem_nav_leitura,
            };
        }

        sinais.push("sem_sinais_suficientes".to_string());
        PageClassification {
            tipo: PageType::InsuficienteAmbiguo,
            confianca: 0.35,
            sinais,
            tem_navegacao_leitura: tem_nav_leitura,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifica_fixtures_diversas_sem_layout_unico() {
        let obra = PageIntelligence::classificar(
            "https://www.nexusmangas.com/obra/tensei-shitara-slime-datta-ken",
            "<html><body><h1>Slime</h1><div>Cap. 148</div><div>Cap. 147</div></body></html>",
        );
        assert_eq!(obra.tipo, PageType::Obra);
        assert!(obra.confianca >= 0.85);

        let cap = PageIntelligence::classificar(
            "https://exemplo.org/capitulo/slime/148",
            "<html><body><a href='/prev'>Anterior</a><img src='1.jpg'><img src='2.jpg'><img src='3.jpg'><a href='/next'>Próximo</a></body></html>",
        );
        assert_eq!(cap.tipo, PageType::Capitulo);
        assert!(cap.tem_navegacao_leitura);

        let ruido = PageIntelligence::classificar(
            "https://exemplo.org/privacy-policy",
            "<html><body><p>Política de privacidade do site e termos de uso.</p></body></html>",
        );
        assert_eq!(ruido.tipo, PageType::RuidoIrrelevante);

        let ambiguo = PageIntelligence::classificar(
            "https://exemplo.org/pagina-desconhecida",
            "<html><body><div>Conteúdo genérico sem capítulos nem imagens</div></body></html>",
        );
        assert_eq!(ambiguo.tipo, PageType::InsuficienteAmbiguo);
    }
}
