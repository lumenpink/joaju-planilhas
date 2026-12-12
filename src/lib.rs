//! Engine de planilhas do Joaju sobre o IronCalc com locale pt.
//!
//! Marcos 1, 3 e 4 da SPEC-002 do ecossistema de arquivos Tulipa, na
//! parte da crate: abrir XLSX, ler células e valores calculados, editar
//! e salvar XLSX; CSV com schema sidecar e validação localizada
//! (joaju#98); migração do Google Sheets com conferência de valores
//! (joaju#99). Sem interface: a grade interativa é do Mandu (marco 2,
//! que consome esta crate direto e desenha a lista suspensa a partir do
//! vocabulário do schema); a renderização estática de planilha embutida
//! é do Joaju (marco 5).
//!
//! Locale pt por padrão: decimal com vírgula, separador de argumentos
//! `;` e agrupamento de milhares na exibição. Nomes de função seguem
//! em inglês (`SUM`, `SUMIF`, `IF`): a versão `0.9.1-pt.1` do
//! IronCalc no registro local traz o locale pt, ainda não o idioma pt.
//!
//! ```
//! use joaju_planilhas::{Planilha, Valor};
//!
//! let mut planilha = Planilha::nova("contas").unwrap();
//! planilha.definir_celula(0, 1, 1, "1.655,35").unwrap();
//! planilha.definir_celula(0, 2, 1, "344,65").unwrap();
//! planilha.definir_celula(0, 3, 1, "=SUM(A1:A2)").unwrap();
//! assert_eq!(planilha.valor(0, 3, 1).unwrap(), Valor::Numero(2000.0));
//! assert_eq!(planilha.valor_formatado(0, 3, 1).unwrap(), "2.000,00");
//! let bytes = planilha.salvar_xlsx_bytes().unwrap();
//! let reaberta = Planilha::abrir_xlsx_bytes(&bytes, "contas").unwrap();
//! assert_eq!(reaberta.valor(0, 3, 1).unwrap(), Valor::Numero(2000.0));
//! ```

use std::fmt;
use std::io::Cursor;
use std::path::Path;

use ironcalc_base::cell::CellValue;

mod csv_schema;
mod migracao;
mod render_html;

pub use csv_schema::{ColunaSchema, DiferencaCsv, ErroValidacao, Esquema, TabelaCsv, TipoColuna};
pub use migracao::{
    nome_aba_excel, Divergencia, ReescritaFormula, RelatorioConferencia, RelatorioMigracao,
    ValorEsperado,
};
pub use render_html::{renderizar_html, LimitesRender};

/// `UserModel` do IronCalc, re-exportado para a grade do Mandu
/// (marco 2) usar o mesmo tipo sem depender do IronCalc direto.
pub use ironcalc_base::UserModel;

/// Locale padrão da crate: português, decimal com vírgula e
/// agrupamento de milhares na exibição.
pub const LOCALE: &str = "pt";
/// Fuso padrão da crate.
pub const FUSO: &str = "America/Sao_Paulo";
/// Idioma de nomes de função. Ainda `en`: a `0.9.1-pt.1` traz o
/// locale pt, mas não o idioma pt.
pub const IDIOMA: &str = "en";

/// Erro da engine de planilhas.
#[derive(Debug)]
pub enum Erro {
    /// Erro vindo do IronCalc (parse de XLSX, célula/aba inválida...).
    IronCalc(String),
    /// Erro de leitura/escrita de arquivo.
    Io(std::io::Error),
    /// Erro de parse de CSV.
    Csv(String),
    /// Erro no schema sidecar (`nome.schema.toml`).
    Schema(String),
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Erro::IronCalc(msg) => write!(f, "erro do IronCalc: {msg}"),
            Erro::Io(e) => write!(f, "erro de arquivo: {e}"),
            Erro::Csv(msg) => write!(f, "erro de CSV: {msg}"),
            Erro::Schema(msg) => write!(f, "erro no schema: {msg}"),
        }
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Erro::IronCalc(_) | Erro::Csv(_) | Erro::Schema(_) => None,
            Erro::Io(e) => Some(e),
        }
    }
}

impl From<String> for Erro {
    fn from(msg: String) -> Self {
        Erro::IronCalc(msg)
    }
}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Erro::Io(e)
    }
}

/// Valor calculado de uma célula.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    /// Célula vazia.
    Vazia,
    /// Número (o valor guardado, sem formatação).
    Numero(f64),
    /// Texto, incluindo erros de fórmula como `#NAME?`.
    Texto(String),
    /// Valor lógico.
    Logico(bool),
}

impl From<CellValue> for Valor {
    fn from(valor: CellValue) -> Self {
        match valor {
            CellValue::None => Valor::Vazia,
            CellValue::Number(n) => Valor::Numero(n),
            CellValue::String(s) => Valor::Texto(s),
            CellValue::Boolean(b) => Valor::Logico(b),
        }
    }
}

/// Uma aba da planilha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aba {
    /// Índice da aba, 0-based, como usado nos demais métodos.
    pub indice: u32,
    /// Nome da aba.
    pub nome: String,
    /// Estado (`visible`, `hidden`, ...), como o IronCalc reporta.
    pub estado: String,
}

/// Retângulo ocupado de uma aba, linhas e colunas 1-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimensao {
    /// Primeira linha ocupada.
    pub linha_min: i32,
    /// Última linha ocupada.
    pub linha_max: i32,
    /// Primeira coluna ocupada.
    pub coluna_min: i32,
    /// Última coluna ocupada.
    pub coluna_max: i32,
}

/// Uma planilha viva sobre o `UserModel` do IronCalc.
///
/// Linhas e colunas são 1-based (A1 é linha 1, coluna 1); abas são
/// 0-based. Edições recalculam os dependentes e entram no histórico
/// de desfazer/refazer.
pub struct Planilha {
    inner: UserModel<'static>,
}

impl fmt::Debug for Planilha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Planilha")
            .field("nome", &self.nome())
            .field("abas", &self.abas())
            .finish()
    }
}

impl Planilha {
    /// Planilha nova, vazia, com uma aba, locale pt.
    pub fn nova(nome: &str) -> Result<Self, Erro> {
        // O nome é clonado pelo IronCalc; o literal só satisfaz a
        // assinatura com lifetime do `new_empty`.
        let mut inner = UserModel::new_empty("planilha", LOCALE, FUSO, IDIOMA)?;
        inner.set_name(nome);
        Ok(Self { inner })
    }

    /// Abre um XLSX a partir dos bytes e avalia, para os valores
    /// calculados virem prontos mesmo sem `fullCalcOnLoad` no arquivo.
    /// É o caminho da casca do Mandu, que entrega bytes e recebe bytes.
    pub fn abrir_xlsx_bytes(bytes: &[u8], nome: &str) -> Result<Self, Erro> {
        let model = ironcalc::import::load_from_xlsx_bytes(bytes, nome, LOCALE, FUSO, IDIOMA)
            .map_err(|e| Erro::IronCalc(e.to_string()))?;
        let mut planilha = Self::de_modelo(model);
        planilha.avaliar();
        Ok(planilha)
    }

    /// Planilha a partir do modelo do IronCalc, sem avaliar.
    pub(crate) fn de_modelo(model: ironcalc_base::Model<'static>) -> Self {
        Self {
            inner: UserModel::from_model(model),
        }
    }

    /// Abre um XLSX de um caminho. O nome da planilha é o nome do
    /// arquivo sem extensão.
    pub fn abrir_xlsx(caminho: impl AsRef<Path>) -> Result<Self, Erro> {
        let caminho = caminho.as_ref();
        let bytes = std::fs::read(caminho)?;
        let nome = caminho
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "planilha".to_string());
        Self::abrir_xlsx_bytes(&bytes, &nome)
    }

    /// Serializa a planilha como XLSX, preservando fórmulas e abas.
    pub fn salvar_xlsx_bytes(&self) -> Result<Vec<u8>, Erro> {
        let cursor =
            ironcalc::export::save_xlsx_to_writer(self.inner.get_model(), Cursor::new(Vec::new()))
                .map_err(|e| Erro::IronCalc(e.to_string()))?;
        Ok(cursor.into_inner())
    }

    /// Salva como XLSX num caminho, sobrescrevendo se já existir.
    /// Regra de conflito é da casca (cópia de conflito por hash), não
    /// da engine.
    pub fn salvar_xlsx(&self, caminho: impl AsRef<Path>) -> Result<(), Erro> {
        std::fs::write(caminho, self.salvar_xlsx_bytes()?)?;
        Ok(())
    }

    /// Nome da planilha.
    pub fn nome(&self) -> String {
        self.inner.get_name()
    }

    /// Renomeia a planilha.
    pub fn definir_nome(&mut self, nome: &str) {
        self.inner.set_name(nome);
    }

    /// Valor calculado da célula.
    pub fn valor(&self, aba: u32, linha: i32, coluna: i32) -> Result<Valor, Erro> {
        let valor = self
            .inner
            .get_model()
            .get_cell_value_by_index(aba, linha, coluna)?;
        Ok(Valor::from(valor))
    }

    /// Valor como exibido em pt: vírgula decimal e agrupamento de
    /// milhares. O valor guardado não muda.
    pub fn valor_formatado(&self, aba: u32, linha: i32, coluna: i32) -> Result<String, Erro> {
        Ok(self.inner.get_formatted_cell_value(aba, linha, coluna)?)
    }

    /// Conteúdo da célula como entrada localizada: a fórmula, se
    /// houver, senão o valor digitado. Vazio se a célula está vazia.
    pub fn conteudo(&self, aba: u32, linha: i32, coluna: i32) -> Result<String, Erro> {
        Ok(self.inner.get_cell_content(aba, linha, coluna)?)
    }

    /// Define o conteúdo de uma célula como a usuária digitaria em pt
    /// (`1.655,35`, texto, `=SUM(A1:A2)`, `=IF(A1>0;"sim";"não")`) e
    /// recalcula os dependentes.
    pub fn definir_celula(
        &mut self,
        aba: u32,
        linha: i32,
        coluna: i32,
        entrada: &str,
    ) -> Result<(), Erro> {
        Ok(self.inner.set_user_input(aba, linha, coluna, entrada)?)
    }

    /// Força a reavaliação de todas as fórmulas.
    pub fn avaliar(&mut self) {
        self.inner.evaluate();
    }

    /// Abas da planilha, na ordem.
    pub fn abas(&self) -> Vec<Aba> {
        self.inner
            .get_worksheets_properties()
            .into_iter()
            .enumerate()
            .map(|(indice, props)| Aba {
                indice: indice as u32,
                nome: props.name,
                estado: props.state,
            })
            .collect()
    }

    /// Índice da aba com esse nome, se existir.
    pub fn aba_por_nome(&self, nome: &str) -> Option<u32> {
        self.abas()
            .into_iter()
            .find(|aba| aba.nome == nome)
            .map(|aba| aba.indice)
    }

    /// Cria uma aba nova e devolve o índice dela.
    pub fn nova_aba(&mut self) -> Result<u32, Erro> {
        self.inner.new_sheet()?;
        Ok(self.inner.get_selected_sheet())
    }

    /// Renomeia uma aba.
    pub fn renomear_aba(&mut self, aba: u32, nome: &str) -> Result<(), Erro> {
        Ok(self.inner.rename_sheet(aba, nome)?)
    }

    /// Retângulo ocupado da aba. Não é barato em aba grande: o
    /// IronCalc varre as células para calcular.
    pub fn dimensao(&self, aba: u32) -> Result<Dimensao, Erro> {
        let worksheet = self
            .inner
            .get_model()
            .workbook
            .worksheets
            .get(aba as usize)
            .ok_or_else(|| Erro::IronCalc(format!("aba inexistente: {aba}")))?;
        let dim = worksheet.dimension();
        Ok(Dimensao {
            linha_min: dim.min_row,
            linha_max: dim.max_row,
            coluna_min: dim.min_column,
            coluna_max: dim.max_column,
        })
    }

    /// Desfaz a última edição, se houver.
    pub fn desfazer(&mut self) -> Result<(), Erro> {
        Ok(self.inner.undo()?)
    }

    /// Refaz a última edição desfeita, se houver.
    pub fn refazer(&mut self) -> Result<(), Erro> {
        Ok(self.inner.redo()?)
    }

    /// Se há edição para desfazer.
    pub fn pode_desfazer(&self) -> bool {
        self.inner.can_undo()
    }

    /// Se há edição para refazer.
    pub fn pode_refazer(&self) -> bool {
        self.inner.can_redo()
    }

    /// Escape hatch para a grade do Mandu: o `UserModel` do IronCalc
    /// por baixo, com seleção, clipboard, autofill e formatação.
    pub fn user_model(&self) -> &UserModel<'static> {
        &self.inner
    }

    /// Escape hatch mutável; ver [`Planilha::user_model`].
    pub fn user_model_mut(&mut self) -> &mut UserModel<'static> {
        &mut self.inner
    }
}
