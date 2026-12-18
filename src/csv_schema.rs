//! CSV com schema sidecar (docs/dev/csv-schema-sidecar.md, joaju#98): abrir CSV,
//! validar contra `nome.schema.toml` com erros localizados por célula,
//! checar valor avulso para a grade e salvar CSV limpo com diff legível.
//!
//! Sem dependência nova: parser de CSV (RFC 4180) e do subconjunto de
//! TOML do schema são próprios e estritos — schema errado é erro com
//! linha, não comportamento emergente.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::{Erro, Planilha};

/// Tipo declarado de uma coluna do schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoColuna {
    /// Texto livre.
    Texto,
    /// Inteiro (`-?\d+`).
    Inteiro,
    /// Número pt-BR (`1.655,35`) ou com ponto decimal (`1655.35`).
    Numero,
    /// `true/false/sim/não/nao/1/0`, sem caixa.
    Logico,
    /// Data `AAAA-MM-DD` de calendário.
    Data,
    /// Um dos valores do vocabulário permitido da coluna.
    Vocabulario,
}

impl TipoColuna {
    fn de_nome(nome: &str) -> Option<Self> {
        match nome {
            "texto" => Some(Self::Texto),
            "inteiro" => Some(Self::Inteiro),
            "numero" => Some(Self::Numero),
            "logico" => Some(Self::Logico),
            "data" => Some(Self::Data),
            "vocabulario" => Some(Self::Vocabulario),
            _ => None,
        }
    }

    fn nome(self) -> &'static str {
        match self {
            Self::Texto => "texto",
            Self::Inteiro => "inteiro",
            Self::Numero => "numero",
            Self::Logico => "logico",
            Self::Data => "data",
            Self::Vocabulario => "vocabulario",
        }
    }
}

/// Uma coluna declarada no schema.
#[derive(Debug, Clone, PartialEq)]
pub struct ColunaSchema {
    /// Nome da coluna (como no cabeçalho do CSV).
    pub nome: String,
    /// Tipo declarado.
    pub tipo: TipoColuna,
    /// Se célula vazia é erro.
    pub obrigatoria: bool,
    /// Vocabulário permitido (só `vocabulario`): fonte da lista
    /// suspensa da grade.
    pub valores: Vec<String>,
    /// Menor valor aceito (`inteiro`/`numero`).
    pub minimo: Option<f64>,
    /// Maior valor aceito (`inteiro`/`numero`).
    pub maximo: Option<f64>,
}

/// Erro de validação localizado numa célula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErroValidacao {
    /// Linha 1-based contando o cabeçalho; 0 em checagem de valor avulso.
    pub linha: usize,
    /// Coluna 1-based.
    pub coluna: usize,
    /// Nome da coluna do schema, quando há.
    pub nome_coluna: Option<String>,
    /// Valor encontrado na célula.
    pub valor: String,
    /// O que está errado e o que era esperado.
    pub mensagem: String,
}

impl fmt::Display for ErroValidacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.nome_coluna {
            Some(nome) => write!(
                f,
                "L{} C{} ({}): {}",
                self.linha, self.coluna, nome, self.mensagem
            ),
            None => write!(f, "L{} C{}: {}", self.linha, self.coluna, self.mensagem),
        }
    }
}

/// Schema de um CSV, vindo do sidecar `nome.schema.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Esquema {
    /// Gerador que consome o arquivo (ex.: `pedigree`), para a prévia
    /// da grade. Opcional.
    pub gerador: Option<String>,
    /// Se a primeira linha do CSV nomeia as colunas (padrão `true`).
    pub cabecalho: bool,
    /// Colunas declaradas, na ordem do CSV.
    pub colunas: Vec<ColunaSchema>,
}

impl Esquema {
    /// Parseia o schema do texto TOML (subconjunto do contrato em
    /// docs/dev/csv-schema-sidecar.md).
    pub fn de_toml(texto: &str) -> Result<Self, Erro> {
        let mut gerador = None;
        let mut cabecalho = true;
        let mut colunas: Vec<ColunaBruta> = Vec::new();

        for (indice, linha_bruta) in texto.lines().enumerate() {
            let numero = indice + 1;
            let linha = sem_comentario(linha_bruta).trim().to_string();
            if linha.is_empty() {
                continue;
            }
            if linha == "[[coluna]]" {
                colunas.push(ColunaBruta::default());
                continue;
            }
            if linha.starts_with('[') {
                return Err(erro_schema(
                    numero,
                    &format!("seção desconhecida: {linha} (só [[coluna]])"),
                ));
            }
            let Some((chave, valor)) = linha.split_once('=') else {
                return Err(erro_schema(
                    numero,
                    &format!("esperado chave = valor: {linha}"),
                ));
            };
            let chave = chave.trim();
            let valor = valor.trim();
            match colunas.last_mut() {
                None => match chave {
                    "gerador" => gerador = Some(texto_toml(valor, numero)?),
                    "cabecalho" => cabecalho = bool_toml(valor, numero)?,
                    _ => {
                        return Err(erro_schema(
                            numero,
                            &format!("chave desconhecida fora de [[coluna]]: {chave}"),
                        ))
                    }
                },
                Some(coluna) => match chave {
                    "nome" => coluna.nome = Some(texto_toml(valor, numero)?),
                    "tipo" => {
                        let nome = texto_toml(valor, numero)?;
                        coluna.tipo = Some(TipoColuna::de_nome(&nome).ok_or_else(|| {
                            erro_schema(
                                numero,
                                &format!(
                                    "tipo desconhecido: {nome} (texto, inteiro, numero, \
                                     logico, data, vocabulario)"
                                ),
                            )
                        })?);
                    }
                    "obrigatoria" => coluna.obrigatoria = bool_toml(valor, numero)?,
                    "valores" => coluna.valores = Some(array_texto_toml(valor, numero)?),
                    "minimo" => coluna.minimo = Some(numero_toml(valor, numero)?),
                    "maximo" => coluna.maximo = Some(numero_toml(valor, numero)?),
                    _ => {
                        return Err(erro_schema(
                            numero,
                            &format!("chave desconhecida em [[coluna]]: {chave}"),
                        ))
                    }
                },
            }
        }

        if colunas.is_empty() {
            return Err(Erro::Schema("schema sem nenhuma [[coluna]]".to_string()));
        }
        let mut prontas = Vec::new();
        for bruta in colunas {
            let nome = bruta
                .nome
                .ok_or_else(|| Erro::Schema("coluna sem nome no schema".to_string()))?;
            if prontas.iter().any(|c: &ColunaSchema| c.nome == nome) {
                return Err(Erro::Schema(format!("coluna duplicada no schema: {nome}")));
            }
            let tipo = bruta.tipo.unwrap_or(TipoColuna::Texto);
            let valores = bruta.valores.unwrap_or_default();
            if tipo == TipoColuna::Vocabulario && valores.is_empty() {
                return Err(Erro::Schema(format!(
                    "coluna {nome}: tipo vocabulario exige valores = [...]"
                )));
            }
            if tipo != TipoColuna::Vocabulario && !valores.is_empty() {
                return Err(Erro::Schema(format!(
                    "coluna {nome}: valores só em tipo vocabulario"
                )));
            }
            if (bruta.minimo.is_some() || bruta.maximo.is_some())
                && !matches!(tipo, TipoColuna::Inteiro | TipoColuna::Numero)
            {
                return Err(Erro::Schema(format!(
                    "coluna {nome}: minimo/maximo só em inteiro/numero"
                )));
            }
            if let (Some(minimo), Some(maximo)) = (bruta.minimo, bruta.maximo) {
                if minimo > maximo {
                    return Err(Erro::Schema(format!(
                        "coluna {nome}: minimo {minimo} maior que maximo {maximo}"
                    )));
                }
            }
            prontas.push(ColunaSchema {
                nome,
                tipo,
                obrigatoria: bruta.obrigatoria,
                valores,
                minimo: bruta.minimo,
                maximo: bruta.maximo,
            });
        }
        Ok(Self {
            gerador,
            cabecalho,
            colunas: prontas,
        })
    }

    /// Lê o schema de um caminho (`nome.schema.toml`).
    pub fn de_arquivo(caminho: impl AsRef<Path>) -> Result<Self, Erro> {
        Self::de_toml(&std::fs::read_to_string(caminho)?)
    }

    /// Coluna declarada com esse nome, se houver.
    pub fn coluna(&self, nome: &str) -> Option<&ColunaSchema> {
        self.colunas.iter().find(|c| c.nome == nome)
    }

    /// Checa um valor avulso contra a coluna: é a checagem na
    /// digitação da grade. O erro vem com `linha = 0`.
    pub fn validar_valor(&self, nome_coluna: &str, valor: &str) -> Result<(), ErroValidacao> {
        let Some((indice, coluna)) = self
            .colunas
            .iter()
            .enumerate()
            .find(|(_, c)| c.nome == nome_coluna)
        else {
            return Err(ErroValidacao {
                linha: 0,
                coluna: 0,
                nome_coluna: Some(nome_coluna.to_string()),
                valor: valor.to_string(),
                mensagem: format!("coluna não declarada no schema: {nome_coluna}"),
            });
        };
        match checar_celula(coluna, valor) {
            Some(mensagem) => Err(ErroValidacao {
                linha: 0,
                coluna: indice + 1,
                nome_coluna: Some(coluna.nome.clone()),
                valor: valor.to_string(),
                mensagem,
            }),
            None => Ok(()),
        }
    }
}

#[derive(Default)]
struct ColunaBruta {
    nome: Option<String>,
    tipo: Option<TipoColuna>,
    obrigatoria: bool,
    valores: Option<Vec<String>>,
    minimo: Option<f64>,
    maximo: Option<f64>,
}

fn erro_schema(linha: usize, mensagem: &str) -> Erro {
    Erro::Schema(format!("linha {linha}: {mensagem}"))
}

/// Remove comentário `#` fora de string.
fn sem_comentario(linha: &str) -> &str {
    let mut em_string = false;
    let mut anterior = '\0';
    for (i, c) in linha.char_indices() {
        match c {
            '"' if anterior != '\\' => em_string = !em_string,
            '#' if !em_string => return &linha[..i],
            _ => {}
        }
        anterior = c;
    }
    linha
}

fn texto_toml(valor: &str, linha: usize) -> Result<String, Erro> {
    let mut chars = valor.chars();
    if chars.next() != Some('"') {
        return Err(erro_schema(
            linha,
            &format!("esperado texto entre aspas: {valor}"),
        ));
    }
    let mut saida = String::new();
    let mut escapado = false;
    for c in chars {
        if escapado {
            saida.push(match c {
                'n' => '\n',
                't' => '\t',
                '"' => '"',
                '\\' => '\\',
                outro => {
                    return Err(erro_schema(
                        linha,
                        &format!("escape desconhecido: \\{outro}"),
                    ));
                }
            });
            escapado = false;
        } else if c == '\\' {
            escapado = true;
        } else if c == '"' {
            return Ok(saida);
        } else {
            saida.push(c);
        }
    }
    Err(erro_schema(linha, "texto sem aspa de fechamento"))
}

fn bool_toml(valor: &str, linha: usize) -> Result<bool, Erro> {
    match valor {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(erro_schema(linha, &format!("esperado true/false: {valor}"))),
    }
}

fn numero_toml(valor: &str, linha: usize) -> Result<f64, Erro> {
    valor
        .replace('_', "")
        .parse::<f64>()
        .map_err(|_| erro_schema(linha, &format!("esperado número: {valor}")))
}

fn array_texto_toml(valor: &str, linha: usize) -> Result<Vec<String>, Erro> {
    let interno = valor
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .ok_or_else(|| erro_schema(linha, &format!("esperado array [\"...\", ...]: {valor}")))?;
    let mut itens = Vec::new();
    let mut resto = interno.trim();
    while !resto.is_empty() {
        // Um item é uma string; acha o fechamento respeitando escape.
        let mut fim = None;
        let mut escapado = false;
        for (i, c) in resto.char_indices().skip(1) {
            if escapado {
                escapado = false;
            } else if c == '\\' {
                escapado = true;
            } else if c == '"' {
                fim = Some(i + 1);
                break;
            }
        }
        let Some(fim) = fim else {
            return Err(erro_schema(linha, "array com texto sem fechamento"));
        };
        itens.push(texto_toml(&resto[..fim], linha)?);
        resto = resto[fim..].trim();
        if let Some(depois) = resto.strip_prefix(',') {
            resto = depois.trim();
        } else if !resto.is_empty() {
            return Err(erro_schema(
                linha,
                &format!("esperado vírgula no array: {resto}"),
            ));
        }
    }
    Ok(itens)
}

/// Número em pt-BR (`1.655,35`) ou com ponto decimal (`1655.35`).
/// Com vírgula, ponto é milhar. Devolve `None` se não é número.
fn numero_pt(valor: &str) -> Option<f64> {
    let valor = valor.trim();
    if valor.is_empty() {
        return None;
    }
    let normalizado = if valor.contains(',') {
        valor.replace('.', "").replace(',', ".")
    } else {
        valor.to_string()
    };
    // Rejeita o que o parse aceitaria mas não é número de planilha.
    if !normalizado
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))
    {
        return None;
    }
    normalizado.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn data_valida(valor: &str) -> bool {
    let partes: Vec<&str> = valor.split('-').collect();
    if partes.len() != 3 || partes[0].len() != 4 || partes[1].len() != 2 || partes[2].len() != 2 {
        return false;
    }
    let (Ok(ano), Ok(mes), Ok(dia)) = (
        partes[0].parse::<i32>(),
        partes[1].parse::<u32>(),
        partes[2].parse::<u32>(),
    ) else {
        return false;
    };
    if !(1..=12).contains(&mes) || dia == 0 {
        return false;
    }
    let bissexto = (ano % 4 == 0 && ano % 100 != 0) || ano % 400 == 0;
    let dias_no_mes = match mes {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if bissexto => 29,
        _ => 28,
    };
    dia <= dias_no_mes
}

/// `Some(mensagem)` se a célula viola a coluna; `None` se passa.
fn checar_celula(coluna: &ColunaSchema, valor: &str) -> Option<String> {
    let aparado = valor.trim();
    if aparado.is_empty() {
        return coluna
            .obrigatoria
            .then(|| format!("coluna obrigatória vazia (tipo {})", coluna.tipo.nome()));
    }
    let numero = match coluna.tipo {
        TipoColuna::Texto => None,
        TipoColuna::Vocabulario => {
            if coluna.valores.iter().any(|v| v == aparado) {
                None
            } else {
                return Some(format!(
                    "valor fora do vocabulário permitido [{}]: {valor:?}",
                    coluna.valores.join(", ")
                ));
            }
        }
        TipoColuna::Inteiro => {
            let digitos = aparado.strip_prefix('-').unwrap_or(aparado);
            if digitos.is_empty() || !digitos.chars().all(|c| c.is_ascii_digit()) {
                return Some(format!("esperado inteiro: {valor:?}"));
            }
            aparado.parse::<f64>().ok()
        }
        TipoColuna::Numero => match numero_pt(aparado) {
            Some(n) => Some(n),
            None => return Some(format!("esperado número (ex.: 1.655,35): {valor:?}")),
        },
        TipoColuna::Logico => {
            let minusculo = aparado.to_lowercase();
            if matches!(
                minusculo.as_str(),
                "true" | "false" | "sim" | "não" | "nao" | "1" | "0"
            ) {
                None
            } else {
                return Some(format!("esperado lógico (sim/não, true/false): {valor:?}"));
            }
        }
        TipoColuna::Data => {
            if data_valida(aparado) {
                None
            } else {
                return Some(format!("esperado data AAAA-MM-DD válida: {valor:?}"));
            }
        }
    };
    if let Some(n) = numero {
        if let Some(minimo) = coluna.minimo {
            if n < minimo {
                return Some(format!("abaixo do mínimo {minimo}: {valor:?}"));
            }
        }
        if let Some(maximo) = coluna.maximo {
            if n > maximo {
                return Some(format!("acima do máximo {maximo}: {valor:?}"));
            }
        }
    }
    None
}

/// Uma célula alterada em relação ao CSV como aberto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiferencaCsv {
    /// Linha 1-based.
    pub linha: usize,
    /// Coluna 1-based.
    pub coluna: usize,
    /// Valor como aberto (`None` se a célula não existia).
    pub antes: Option<String>,
    /// Valor atual (`None` se a célula não existe mais).
    pub depois: Option<String>,
}

/// Uma tabela CSV viva: grade de texto tipado, sem fórmula.
#[derive(Debug, Clone, PartialEq)]
pub struct TabelaCsv {
    linhas: Vec<Vec<String>>,
    originais: Vec<Vec<String>>,
    delimitador: char,
}

impl TabelaCsv {
    /// Abre CSV de texto, detectando o delimitador (`;`, `,` ou tab)
    /// pela primeira linha; padrão `;`.
    pub fn abrir_csv_texto(texto: &str) -> Result<Self, Erro> {
        let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
        let delimitador = detectar_delimitador(texto);
        let linhas = parsear_csv(texto, delimitador)?;
        Ok(Self {
            originais: linhas.clone(),
            linhas,
            delimitador,
        })
    }

    /// Abre CSV de bytes UTF-8 (o caminho da casca: bytes entram, bytes saem).
    pub fn abrir_csv_bytes(bytes: &[u8]) -> Result<Self, Erro> {
        let texto = std::str::from_utf8(bytes)
            .map_err(|e| Erro::Csv(format!("CSV não é UTF-8 válido: {e}")))?;
        Self::abrir_csv_texto(texto)
    }

    /// Abre CSV de um caminho.
    pub fn abrir_csv(caminho: impl AsRef<Path>) -> Result<Self, Erro> {
        Self::abrir_csv_bytes(&std::fs::read(caminho)?)
    }

    /// Caminho do sidecar de um CSV: `nome.csv` → `nome.schema.toml`.
    pub fn caminho_schema(caminho_csv: impl AsRef<Path>) -> PathBuf {
        let caminho = caminho_csv.as_ref();
        let stem = caminho
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "planilha".to_string());
        caminho.with_file_name(format!("{stem}.schema.toml"))
    }

    /// Abre o CSV e, se houver sidecar ao lado, o schema dele. Sem
    /// sidecar devolve `None`: CSV abre como texto livre.
    pub fn abrir_csv_com_schema(
        caminho: impl AsRef<Path>,
    ) -> Result<(Self, Option<Esquema>), Erro> {
        let caminho = caminho.as_ref();
        let tabela = Self::abrir_csv(caminho)?;
        let sidecar = Self::caminho_schema(caminho);
        let esquema = if sidecar.exists() {
            Some(Esquema::de_arquivo(&sidecar)?)
        } else {
            None
        };
        Ok((tabela, esquema))
    }

    /// Delimitador detectado na abertura (preservado ao salvar).
    pub fn delimitador(&self) -> char {
        self.delimitador
    }

    /// Linhas da tabela, incluindo o cabeçalho se houver.
    pub fn linhas(&self) -> &[Vec<String>] {
        &self.linhas
    }

    /// Total de linhas, incluindo o cabeçalho se houver.
    pub fn total_linhas(&self) -> usize {
        self.linhas.len()
    }

    /// Total de colunas (a linha mais larga).
    pub fn total_colunas(&self) -> usize {
        self.linhas.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// Célula 1-based, `None` fora da tabela.
    pub fn celula(&self, linha: usize, coluna: usize) -> Option<&str> {
        self.linhas
            .get(linha.checked_sub(1)?)?
            .get(coluna.checked_sub(1)?)
            .map(String::as_str)
    }

    /// Define uma célula 1-based, expandindo a tabela se preciso.
    pub fn definir_celula(&mut self, linha: usize, coluna: usize, valor: &str) {
        if linha == 0 || coluna == 0 {
            return;
        }
        while self.linhas.len() < linha {
            self.linhas.push(Vec::new());
        }
        let registro = &mut self.linhas[linha - 1];
        while registro.len() < coluna {
            registro.push(String::new());
        }
        registro[coluna - 1] = valor.to_string();
    }

    /// Valida a tabela inteira contra o schema, devolvendo **todos**
    /// os erros localizados por célula (vazio = válido).
    pub fn validar(&self, esquema: &Esquema) -> Vec<ErroValidacao> {
        let mut erros = Vec::new();
        let primeira_dado = if esquema.cabecalho {
            match self.linhas.first() {
                None => {
                    erros.push(ErroValidacao {
                        linha: 1,
                        coluna: 1,
                        nome_coluna: None,
                        valor: String::new(),
                        mensagem: "CSV vazio, sem cabeçalho".to_string(),
                    });
                    return erros;
                }
                Some(cabecalho) => {
                    for (indice, coluna) in esquema.colunas.iter().enumerate() {
                        let encontrado = cabecalho.get(indice).map(String::as_str);
                        if encontrado != Some(coluna.nome.as_str()) {
                            erros.push(ErroValidacao {
                                linha: 1,
                                coluna: indice + 1,
                                nome_coluna: Some(coluna.nome.clone()),
                                valor: encontrado.unwrap_or_default().to_string(),
                                mensagem: format!(
                                    "cabeçalho divergente: esperado {:?}, encontrado {:?}",
                                    coluna.nome,
                                    encontrado.unwrap_or("")
                                ),
                            });
                        }
                    }
                    for (indice, extra) in cabecalho.iter().enumerate().skip(esquema.colunas.len())
                    {
                        erros.push(ErroValidacao {
                            linha: 1,
                            coluna: indice + 1,
                            nome_coluna: None,
                            valor: extra.clone(),
                            mensagem: format!("coluna de cabeçalho fora do schema: {extra:?}"),
                        });
                    }
                }
            }
            1
        } else {
            0
        };

        for (indice_linha, registro) in self.linhas.iter().enumerate().skip(primeira_dado) {
            let linha = indice_linha + 1;
            if registro.iter().all(|c| c.trim().is_empty()) {
                continue;
            }
            for (indice, coluna) in esquema.colunas.iter().enumerate() {
                let valor = registro.get(indice).map(String::as_str).unwrap_or("");
                if let Some(mensagem) = checar_celula(coluna, valor) {
                    erros.push(ErroValidacao {
                        linha,
                        coluna: indice + 1,
                        nome_coluna: Some(coluna.nome.clone()),
                        valor: valor.to_string(),
                        mensagem,
                    });
                }
            }
            for (indice, extra) in registro.iter().enumerate().skip(esquema.colunas.len()) {
                if !extra.trim().is_empty() {
                    erros.push(ErroValidacao {
                        linha,
                        coluna: indice + 1,
                        nome_coluna: None,
                        valor: extra.clone(),
                        mensagem: format!("célula fora do schema: {extra:?}"),
                    });
                }
            }
        }
        erros
    }

    /// CSV limpo: mesmo delimitador, LF, aspa só onde precisa, células
    /// vazias no fim da linha e linhas vazias no fim omitidas, quebra
    /// de linha final. É o que dá diff legível.
    pub fn salvar_csv_texto(&self) -> String {
        let mut linhas: Vec<&Vec<String>> = self.linhas.iter().collect();
        while linhas
            .last()
            .is_some_and(|l| l.iter().all(|c| c.is_empty()))
        {
            linhas.pop();
        }
        let mut saida = String::new();
        for registro in linhas {
            let mut fim = registro.len();
            while fim > 0 && registro[fim - 1].is_empty() {
                fim -= 1;
            }
            let campos: Vec<String> = registro[..fim]
                .iter()
                .map(|campo| campo_csv(campo, self.delimitador))
                .collect();
            saida.push_str(&campos.join(&self.delimitador.to_string()));
            saida.push('\n');
        }
        saida
    }

    /// Salva o CSV limpo num caminho, sobrescrevendo. Conflito é da
    /// casca, como no XLSX.
    pub fn salvar_csv(&self, caminho: impl AsRef<Path>) -> Result<(), Erro> {
        std::fs::write(caminho, self.salvar_csv_texto())?;
        Ok(())
    }

    /// Células alteradas em relação ao CSV como aberto (vazio e
    /// ausente contam igual; normalizar formato não é diferença).
    pub fn diferencas(&self) -> Vec<DiferencaCsv> {
        let total_linhas = self.linhas.len().max(self.originais.len());
        let mut diferencas = Vec::new();
        for indice_linha in 0..total_linhas {
            let antes = self.originais.get(indice_linha);
            let depois = self.linhas.get(indice_linha);
            let total_colunas = antes.map_or(0, Vec::len).max(depois.map_or(0, Vec::len));
            for indice_coluna in 0..total_colunas {
                let valor_antes = antes.and_then(|l| l.get(indice_coluna));
                let valor_depois = depois.and_then(|l| l.get(indice_coluna));
                let igual = valor_antes.map_or("", String::as_str)
                    == valor_depois.map_or("", String::as_str);
                if !igual {
                    diferencas.push(DiferencaCsv {
                        linha: indice_linha + 1,
                        coluna: indice_coluna + 1,
                        antes: valor_antes.cloned(),
                        depois: valor_depois.cloned(),
                    });
                }
            }
        }
        diferencas
    }

    /// Diff legível, uma linha por célula alterada:
    /// `L2 C3: "antes" -> "depois"`. Vazio se nada mudou.
    pub fn diff_legivel(&self) -> String {
        let mut saida = String::new();
        for diferenca in self.diferencas() {
            let antes = diferenca
                .antes
                .as_deref()
                .filter(|v| !v.is_empty())
                .map_or("(vazio)".to_string(), |v| format!("{v:?}"));
            let depois = diferenca
                .depois
                .as_deref()
                .filter(|v| !v.is_empty())
                .map_or("(vazio)".to_string(), |v| format!("{v:?}"));
            saida.push_str(&format!(
                "L{} C{}: {antes} -> {depois}\n",
                diferenca.linha, diferenca.coluna
            ));
        }
        saida
    }

    /// A tabela como `Planilha` de uma aba, valores digitados em pt
    /// (número vira número), para fórmula por cima ou salvar XLSX.
    pub fn para_planilha(&self, nome: &str) -> Result<Planilha, Erro> {
        let mut planilha = Planilha::nova(nome)?;
        for (indice_linha, registro) in self.linhas.iter().enumerate() {
            for (indice_coluna, campo) in registro.iter().enumerate() {
                if !campo.is_empty() {
                    planilha.definir_celula(
                        0,
                        indice_linha as i32 + 1,
                        indice_coluna as i32 + 1,
                        campo,
                    )?;
                }
            }
        }
        Ok(planilha)
    }
}

fn detectar_delimitador(texto: &str) -> char {
    let primeira = texto.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut contagens = [(';', 0usize), (',', 0), ('\t', 0)];
    let mut em_aspas = false;
    for c in primeira.chars() {
        match c {
            '"' => em_aspas = !em_aspas,
            _ if !em_aspas => {
                for (delimitador, contagem) in &mut contagens {
                    if c == *delimitador {
                        *contagem += 1;
                    }
                }
            }
            _ => {}
        }
    }
    contagens
        .into_iter()
        .max_by_key(|(_, contagem)| *contagem)
        .filter(|(_, contagem)| *contagem > 0)
        .map_or(';', |(delimitador, _)| delimitador)
}

fn parsear_csv(texto: &str, delimitador: char) -> Result<Vec<Vec<String>>, Erro> {
    let mut linhas: Vec<Vec<String>> = Vec::new();
    let mut registro: Vec<String> = Vec::new();
    let mut campo = String::new();
    let mut em_aspas = false;
    let mut campo_comecou = false;
    let mut chars = texto.chars().peekable();

    while let Some(c) = chars.next() {
        if em_aspas {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    campo.push('"');
                    chars.next();
                } else {
                    em_aspas = false;
                }
            } else {
                campo.push(c);
            }
        } else if c == '"' && campo.is_empty() && !campo_comecou {
            em_aspas = true;
            campo_comecou = true;
        } else if c == delimitador {
            registro.push(std::mem::take(&mut campo));
            campo_comecou = false;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            registro.push(std::mem::take(&mut campo));
            campo_comecou = false;
            linhas.push(std::mem::take(&mut registro));
        } else {
            campo.push(c);
            campo_comecou = true;
        }
    }
    if em_aspas {
        return Err(Erro::Csv("campo com aspa sem fechamento".to_string()));
    }
    if campo_comecou || !campo.is_empty() || !registro.is_empty() {
        registro.push(campo);
        linhas.push(registro);
    }
    // Linhas vazias no fim não são dado (o salvar limpo também as omite).
    while linhas
        .last()
        .is_some_and(|l| l.iter().all(|c| c.is_empty()))
    {
        linhas.pop();
    }
    Ok(linhas)
}

fn campo_csv(campo: &str, delimitador: char) -> String {
    let precisa_aspas = campo.contains(delimitador)
        || campo.contains('"')
        || campo.contains('\n')
        || campo.contains('\r')
        || campo.starts_with(' ')
        || campo.ends_with(' ');
    if precisa_aspas {
        format!("\"{}\"", campo.replace('"', "\"\""))
    } else {
        campo.to_string()
    }
}
