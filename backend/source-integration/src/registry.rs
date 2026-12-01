//! Registro estruturado de fontes (`SourceRegistry`), contratos declarados (`SourceContract`)
//! e normalização canônica de metadados (`MetadataRecord`) para a Global Discovery Network.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::connectors::{ConectorSiteConfig, GerenciadorConectores};
use crate::extractors::ObraExtraidaPorLink;
use crate::fonte::ObraEncontrada;
use crate::SourceError;

/// Estado operacional e de autorização de uma fonte no registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    Validada,
    IndisponivelTemporaria,
    Candidata,
    Incompativel,
    SemAutorizacao,
    Desativada,
}

impl SourceState {
    /// Apenas fontes no estado `Validada` estão aptas para coleta/arquivamento automático.
    pub fn permite_coleta(&self) -> bool {
        matches!(self, Self::Validada)
    }

    /// Fontes consultáveis em pesquisa federada (exclui candidatas, incompatíveis, não autorizadas e desativadas).
    pub fn permite_pesquisa(&self) -> bool {
        matches!(self, Self::Validada)
    }
}

/// Capacidades declaradas por um conector ou fonte programática.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceCapabilities {
    #[serde(default)]
    pub pesquisa_texto: bool,
    #[serde(default)]
    pub leitura_capitulos: bool,
    #[serde(default)]
    pub metadados_completos: bool,
    #[serde(default)]
    pub api_publica: bool,
}

/// Contrato estruturado de uma fonte conhecida no `SourceRegistry`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceContract {
    pub id: String,
    pub nome: String,
    pub dominio: Option<String>,
    pub tipo_conteudo: String,
    #[serde(default)]
    pub idiomas: Vec<String>,
    #[serde(default)]
    pub metodos_pesquisa: Vec<String>,
    pub capacidades: SourceCapabilities,
    pub versao_conector: String,
    pub compatibilidade_mam: String,
    pub limite_requisicoes_min: Option<u32>,
    pub condicoes_uso: String,
    pub estado: SourceState,
    pub ultima_verificacao: Option<String>,
}

impl SourceContract {
    /// Valida integridade mínima do contrato antes de aceitar o conector.
    pub fn validar(&self) -> Result<(), SourceError> {
        if self.id.trim().is_empty() {
            return Err(SourceError::Operacao(
                "Contrato de fonte inválido: id vazio".to_string(),
            ));
        }
        if self.nome.trim().is_empty() {
            return Err(SourceError::Operacao(
                "Contrato de fonte inválido: nome vazio".to_string(),
            ));
        }
        if self.versao_conector.trim().is_empty() {
            return Err(SourceError::Operacao(
                "Contrato de fonte inválido: versão ausente".to_string(),
            ));
        }
        Ok(())
    }

    /// Converte um conector declarativo (`sites.json` / `default_sites.json`) em contrato formal.
    pub fn from_conector_config(cfg: &ConectorSiteConfig) -> Self {
        let dominio = cfg.dominios.first().cloned();
        let mut metodos = Vec::new();
        if cfg.api_busca.is_some() || cfg.url_busca.is_some() {
            metodos.push("busca_texto".to_string());
        }
        if !cfg.padroes_url_capitulo.is_empty() {
            metodos.push("descoberta_url".to_string());
        }
        let estado = if !cfg.habilitado {
            SourceState::Desativada
        } else if cfg.tipo.eq_ignore_ascii_case("api")
            || cfg.api_busca.is_some()
            || cfg.url_busca.is_some()
            || !cfg.padroes_url_capitulo.is_empty()
        {
            SourceState::Validada
        } else {
            SourceState::Candidata
        };

        Self {
            id: cfg.id.clone(),
            nome: cfg.nome.clone(),
            dominio,
            tipo_conteudo: "manga".to_string(),
            idiomas: vec!["multi".to_string()],
            metodos_pesquisa: metodos,
            capacidades: SourceCapabilities {
                pesquisa_texto: cfg.api_busca.is_some() || cfg.url_busca.is_some(),
                leitura_capitulos: !cfg.padroes_url_capitulo.is_empty(),
                metadados_completos: cfg.api_busca.is_some(),
                api_publica: cfg.tipo.eq_ignore_ascii_case("api"),
            },
            versao_conector: cfg.versao.clone(),
            compatibilidade_mam: ">=0.1.0".to_string(),
            limite_requisicoes_min: Some(60),
            condicoes_uso: "conector-declarativo-autorizado".to_string(),
            estado,
            ultima_verificacao: None,
        }
    }
}

/// Identificador externo de uma obra em uma fonte específica.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExternalIdentifier {
    pub fonte_id: String,
    pub id_externo: String,
    pub url_externa: Option<String>,
}

/// Registro canônico normalizado de metadados de obra independente da fonte.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataRecord {
    pub titulo_principal: String,
    #[serde(default)]
    pub titulos_alternativos: Vec<String>,
    #[serde(default)]
    pub titulos_traduzidos: Vec<String>,
    #[serde(default)]
    pub autores: Vec<String>,
    #[serde(default)]
    pub artistas: Vec<String>,
    pub sinopse: Option<String>,
    #[serde(default)]
    pub idiomas: Vec<String>,
    pub ano: Option<i32>,
    pub editora: Option<String>,
    pub capa_url: Option<String>,
    #[serde(default)]
    pub identificadores_externos: Vec<ExternalIdentifier>,
    pub total_capitulos_conhecidos: usize,
}

impl MetadataRecord {
    /// Normaliza resultado do trait `Fonte` (ex.: `MangaDexFonte`) para `MetadataRecord`.
    pub fn from_obra_encontrada(fonte_id: &str, obra: &ObraEncontrada) -> Self {
        let autores = obra
            .autor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|a| vec![a.to_string()])
            .unwrap_or_default();

        Self {
            titulo_principal: obra.titulo.trim().to_string(),
            titulos_alternativos: Vec::new(),
            titulos_traduzidos: Vec::new(),
            autores,
            artistas: Vec::new(),
            sinopse: obra.descricao.clone(),
            idiomas: Vec::new(),
            ano: None,
            editora: None,
            capa_url: obra.capa_url.clone(),
            identificadores_externos: vec![ExternalIdentifier {
                fonte_id: fonte_id.to_string(),
                id_externo: obra.obra_id_fonte.clone(),
                url_externa: None,
            }],
            total_capitulos_conhecidos: 0,
        }
    }

    /// Normaliza resultado do `RegistroExtratores` (`ObraExtraidaPorLink`) para `MetadataRecord`.
    pub fn from_obra_extraida(fonte_id: &str, extraida: &ObraExtraidaPorLink) -> Self {
        let mut idiomas = Vec::new();
        for cap in &extraida.capitulos {
            if let Some(ref lang) = cap.idioma {
                let norm = lang.trim().to_lowercase();
                if !norm.is_empty() && !idiomas.contains(&norm) {
                    idiomas.push(norm);
                }
            }
        }
        Self {
            titulo_principal: extraida.titulo.trim().to_string(),
            titulos_alternativos: Vec::new(),
            titulos_traduzidos: Vec::new(),
            autores: Vec::new(),
            artistas: Vec::new(),
            sinopse: None,
            idiomas,
            ano: None,
            editora: None,
            capa_url: extraida.capa_url.clone(),
            identificadores_externos: vec![ExternalIdentifier {
                fonte_id: fonte_id.to_string(),
                id_externo: extraida.url_obra.clone(),
                url_externa: Some(extraida.url_obra.clone()),
            }],
            total_capitulos_conhecidos: extraida.capitulos.len(),
        }
    }
}

/// Registro em memória das fontes conhecidas e seus contratos.
#[derive(Debug, Default)]
pub struct SourceRegistry {
    fontes: HashMap<String, SourceContract>,
}

impl SourceRegistry {
    pub fn novo() -> Self {
        Self::default()
    }

    /// Carrega conectores do catálogo (`default_sites.json` + `System/connectors/sites.json`)
    /// e adiciona o contrato nativo do MangaDex.
    pub fn carregar_de_biblioteca(raiz_biblioteca: Option<&Path>) -> Self {
        let mut reg = Self::novo();
        let catalogo = GerenciadorConectores::carregar(raiz_biblioteca);
        for site in &catalogo.sites {
            let contrato = SourceContract::from_conector_config(site);
            let _ = reg.registrar_contrato(contrato);
        }
        // Garante contrato explícito para MangaDex API pública
        let _ = reg.registrar_contrato(Self::contrato_mangadex_padrao());
        reg
    }

    pub fn contrato_mangadex_padrao() -> SourceContract {
        SourceContract {
            id: "mangadex".to_string(),
            nome: "MangaDex (API Pública)".to_string(),
            dominio: Some("mangadex.org".to_string()),
            tipo_conteudo: "manga".to_string(),
            idiomas: vec!["pt-br".to_string(), "en".to_string(), "ja".to_string()],
            metodos_pesquisa: vec!["api_titulo".to_string(), "id_externo".to_string()],
            capacidades: SourceCapabilities {
                pesquisa_texto: true,
                leitura_capitulos: true,
                metadados_completos: true,
                api_publica: true,
            },
            versao_conector: "1.0.0".to_string(),
            compatibilidade_mam: ">=0.1.0".to_string(),
            limite_requisicoes_min: Some(60),
            condicoes_uso: "api-publica-oficial".to_string(),
            estado: SourceState::Validada,
            ultima_verificacao: None,
        }
    }

    pub fn registrar_contrato(&mut self, contrato: SourceContract) -> Result<(), SourceError> {
        contrato.validar()?;
        self.fontes.insert(contrato.id.clone(), contrato);
        Ok(())
    }

    /// Registra uma fonte recém-descoberta sempre como `Candidata` (inativa até validação).
    pub fn registrar_candidata(
        &mut self,
        id: impl Into<String>,
        nome: impl Into<String>,
        dominio: impl Into<String>,
    ) -> Result<(), SourceError> {
        let contrato = SourceContract {
            id: id.into(),
            nome: nome.into(),
            dominio: Some(dominio.into()),
            tipo_conteudo: "manga".to_string(),
            idiomas: Vec::new(),
            metodos_pesquisa: Vec::new(),
            capacidades: SourceCapabilities {
                pesquisa_texto: false,
                leitura_capitulos: false,
                metadados_completos: false,
                api_publica: false,
            },
            versao_conector: "0.0.0-candidata".to_string(),
            compatibilidade_mam: ">=0.1.0".to_string(),
            limite_requisicoes_min: None,
            condicoes_uso: "pendente-validacao".to_string(),
            estado: SourceState::Candidata,
            ultima_verificacao: None,
        };
        self.registrar_contrato(contrato)
    }

    pub fn definir_estado(&mut self, id: &str, novo_estado: SourceState) -> Result<(), SourceError> {
        let contrato = self
            .fontes
            .get_mut(id)
            .ok_or_else(|| SourceError::FonteNaoEncontrada(id.to_string()))?;
        contrato.estado = novo_estado;
        Ok(())
    }

    pub fn obter(&self, id: &str) -> Option<&SourceContract> {
        self.fontes.get(id)
    }

    pub fn listar_todas(&self) -> Vec<&SourceContract> {
        let mut lista: Vec<_> = self.fontes.values().collect();
        lista.sort_by(|a, b| a.id.cmp(&b.id));
        lista
    }

    /// Retorna apenas fontes no estado `Validada` (rejeitando candidatas, incompatíveis e não autorizadas).
    pub fn fontes_aptas_para_pesquisa(&self) -> Vec<&SourceContract> {
        self.listar_todas()
            .into_iter()
            .filter(|c| c.estado.permite_pesquisa())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_contrato_rejeita_campos_vazios_e_isola_candidatas() {
        let mut reg = SourceRegistry::carregar_de_biblioteca(None);
        assert!(reg.obter("mangadex").is_some_and(|c| c.estado == SourceState::Validada));
        assert!(reg.obter("nexusmangas").is_some_and(|c| c.estado == SourceState::Validada));

        // Fonte candidata não entra na lista apta para pesquisa
        reg.registrar_candidata("site-desconhecido", "Site Candidato", "exemplo.invalid")
            .unwrap();
        let cand = reg.obter("site-desconhecido").unwrap();
        assert_eq!(cand.estado, SourceState::Candidata);
        assert!(!cand.estado.permite_coleta());
        assert!(!reg
            .fontes_aptas_para_pesquisa()
            .iter()
            .any(|c| c.id == "site-desconhecido"));

        // Fonte marcada como SemAutorizacao também é bloqueada
        reg.definir_estado("mangadex", SourceState::SemAutorizacao).unwrap();
        assert!(!reg
            .fontes_aptas_para_pesquisa()
            .iter()
            .any(|c| c.id == "mangadex"));

        // Contrato inválido (id vazio) é rejeitado
        let mut invalido = SourceRegistry::contrato_mangadex_padrao();
        invalido.id = " ".to_string();
        assert!(reg.registrar_contrato(invalido).is_err());
    }

    #[test]
    fn normaliza_metadados_de_fonte_e_extrator() {
        let obra = ObraEncontrada {
            obra_id_fonte: "md-123".to_string(),
            titulo: "  Medaka Box  ".to_string(),
            autor: Some("Nisio Isin".to_string()),
            descricao: Some("Sinopse teste".to_string()),
            capa_url: Some("https://uploads.mangadex.org/covers/1.jpg".to_string()),
        };
        let norm_md = MetadataRecord::from_obra_encontrada("mangadex", &obra);
        assert_eq!(norm_md.titulo_principal, "Medaka Box");
        assert_eq!(norm_md.autores, vec!["Nisio Isin".to_string()]);
        assert_eq!(norm_md.identificadores_externos[0].fonte_id, "mangadex");
        assert_eq!(norm_md.identificadores_externos[0].id_externo, "md-123");

        let extraida = ObraExtraidaPorLink {
            titulo: "Tensei Shitara Slime Datta Ken".to_string(),
            capa_url: None,
            url_obra: "https://www.nexusmangas.com/obra/tensei-shitara-slime-datta-ken".to_string(),
            capitulos: vec![crate::CapituloBuscaResultado {
                fonte_id: "extrator-link".to_string(),
                obra_id_fonte: "https://www.nexusmangas.com/obra/tensei-shitara-slime-datta-ken".to_string(),
                capitulo_id_fonte: "https://www.nexusmangas.com/capitulo/tensei-shitara-slime-datta-ken/148".to_string(),
                numero: Some(148),
                titulo: Some("Cap. 148".to_string()),
                url: Some("https://www.nexusmangas.com/capitulo/tensei-shitara-slime-datta-ken/148".to_string()),
                idioma: Some("PT-BR".to_string()),
            }],
        };
        let norm_ext = MetadataRecord::from_obra_extraida("nexusmangas", &extraida);
        assert_eq!(norm_ext.total_capitulos_conhecidos, 1);
        assert_eq!(norm_ext.idiomas, vec!["pt-br".to_string()]);
        assert_eq!(norm_ext.identificadores_externos[0].fonte_id, "nexusmangas");
    }
}
