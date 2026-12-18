//! Migração do Google Sheets (docs/dev/migracao-google-sheets.md, joaju#99): nome de
//! aba inválido no Excel vira nome válido com mapa registrado, range
//! aberto (`B2:B`) e range além dos dados são limitados ao tamanho real
//! da aba — nunca a um número gigante fixo — e os valores calculados são
//! conferidos contra os esperados do Sheets.
//!
//! No protótipo da Las Cuentas: `B2:B100000` travou a avaliação por mais
//! de 49 min, `B2:B1000` avaliou em 0,03 s e 202 de 217 fórmulas saíram
//! idênticas ao centavo. Por isso abrir para migrar não avalia antes de
//! cortar os ranges.

use std::collections::HashMap;

use crate::{Erro, Planilha, Valor};

/// Nome de aba válido no Excel a partir do nome do Sheets: cada
/// caractere proibido (`\ / ? * [ ] :`) vira `-` (`12/26` → `12-26`),
/// espaços e apóstrofos nas pontas saem, vazio vira `aba`, teto de 31
/// caracteres.
pub fn nome_aba_excel(nome: &str) -> String {
    let convertido: String = nome
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let aparado = convertido.trim().trim_matches('\'').trim();
    let base = if aparado.is_empty() { "aba" } else { aparado };
    base.chars().take(31).collect()
}

/// Uma fórmula reescrita pela migração.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReescritaFormula {
    /// Aba da célula (nome já convertido).
    pub aba: String,
    /// Célula em notação A1.
    pub celula: String,
    /// Fórmula como estava.
    pub antes: String,
    /// Fórmula como ficou.
    pub depois: String,
}

/// Valor esperado vindo do Sheets, para conferência pós-migração.
#[derive(Debug, Clone, PartialEq)]
pub struct ValorEsperado {
    /// Nome da aba (já convertido, ex.: `12-26`).
    pub aba: String,
    /// Linha 1-based.
    pub linha: i32,
    /// Coluna 1-based.
    pub coluna: i32,
    /// Valor que o Sheets calculava.
    pub esperado: Valor,
    /// Tolerância para número (padrão meio centavo: 0,005).
    pub tolerancia: f64,
}

impl ValorEsperado {
    /// Esperado numérico com tolerância de meio centavo.
    pub fn numero(aba: &str, linha: i32, coluna: i32, valor: f64) -> Self {
        Self {
            aba: aba.to_string(),
            linha,
            coluna,
            esperado: Valor::Numero(valor),
            tolerancia: 0.005,
        }
    }

    /// Esperado em texto, comparação exata.
    pub fn texto(aba: &str, linha: i32, coluna: i32, valor: &str) -> Self {
        Self {
            aba: aba.to_string(),
            linha,
            coluna,
            esperado: Valor::Texto(valor.to_string()),
            tolerancia: 0.0,
        }
    }

    /// Esperado por célula em notação A1 (`"C5"`, `"$C$5"`).
    pub fn celula(aba: &str, celula: &str, esperado: Valor) -> Self {
        let (linha, coluna) = parsear_a1(celula).unwrap_or((0, 0));
        Self {
            aba: aba.to_string(),
            linha,
            coluna,
            esperado,
            tolerancia: 0.005,
        }
    }
}

/// Um valor calculado que não bateu com o esperado.
#[derive(Debug, Clone, PartialEq)]
pub struct Divergencia {
    /// Aba conferida.
    pub aba: String,
    /// Linha 1-based.
    pub linha: i32,
    /// Coluna 1-based.
    pub coluna: i32,
    /// Valor esperado do Sheets.
    pub esperado: Valor,
    /// Valor calculado aqui (`None` se a aba/célula não existe).
    pub obtido: Option<Valor>,
    /// Por que divergiu.
    pub mensagem: String,
}

/// Resultado da conferência de valores contra o Sheets.
#[derive(Debug, Clone, PartialEq)]
pub struct RelatorioConferencia {
    /// Valores conferidos.
    pub total: usize,
    /// Valores idênticos (número dentro da tolerância).
    pub identicos: usize,
    /// Divergências localizadas.
    pub divergencias: Vec<Divergencia>,
}

impl RelatorioConferencia {
    /// Se tudo conferiu.
    pub fn ok(&self) -> bool {
        self.divergencias.is_empty()
    }
}

/// O que a migração fez, para conferência humana: nada é silencioso.
#[derive(Debug, Clone, PartialEq)]
pub struct RelatorioMigracao {
    /// Mapa de abas renomeadas: `(nome no Sheets, nome convertido)`.
    pub abas_renomeadas: Vec<(String, String)>,
    /// Fórmulas reescritas (nome de aba e/ou limite de range).
    pub formulas_reescritas: Vec<ReescritaFormula>,
    /// Conferência de valores, quando esperados foram passados.
    pub conferencia: Option<RelatorioConferencia>,
}

/// Tamanho real ocupado de uma aba: última linha e coluna com conteúdo.
#[derive(Debug, Clone, Copy)]
struct Extensao {
    linha_max: i32,
    coluna_max: i32,
}

impl Planilha {
    /// Abre XLSX **sem avaliar**: caminho de migração, para cortar
    /// range gigante antes que a avaliação trave nele. Quem chama
    /// avalia depois (`avaliar` ou `migrar_sheets`).
    pub fn abrir_xlsx_bytes_sem_avaliar(bytes: &[u8], nome: &str) -> Result<Self, Erro> {
        let model = ironcalc::import::load_from_xlsx_bytes(
            bytes,
            nome,
            crate::LOCALE,
            crate::FUSO,
            crate::IDIOMA,
        )
        .map_err(|e| Erro::IronCalc(e.to_string()))?;
        Ok(Self::de_modelo(model))
    }

    /// Migra a planilha já aberta: renomeia abas inválidas no Excel,
    /// reescreve referências ao nome velho, limita ranges abertos e
    /// além dos dados ao tamanho real de cada aba e reavalia.
    /// Devolve o relatório do que foi feito.
    pub fn migrar_sheets(&mut self) -> Result<RelatorioMigracao, Erro> {
        let mut relatorio = RelatorioMigracao {
            abas_renomeadas: Vec::new(),
            formulas_reescritas: Vec::new(),
            conferencia: None,
        };

        // 1. Nomes de aba: converter, desempatar colisão com sufixo.
        let nomes_antes: Vec<String> = self.abas().into_iter().map(|a| a.nome).collect();
        let mut nomes_finais: Vec<String> = Vec::new();
        for (indice, nome) in nomes_antes.iter().enumerate() {
            let mut convertido = nome_aba_excel(nome);
            if nomes_finais
                .iter()
                .any(|n| n.eq_ignore_ascii_case(&convertido))
            {
                let mut sufixo = 2;
                loop {
                    let candidato = format!("{}-{sufixo}", truncar(&convertido, 28));
                    if !nomes_finais
                        .iter()
                        .any(|n| n.eq_ignore_ascii_case(&candidato))
                    {
                        convertido = candidato;
                        break;
                    }
                    sufixo += 1;
                }
            }
            if &convertido != nome {
                self.renomear_aba(indice as u32, &convertido)?;
                relatorio
                    .abas_renomeadas
                    .push((nome.clone(), convertido.clone()));
            }
            nomes_finais.push(convertido);
        }

        // 2. Extensão real de cada aba, antes de mexer em fórmula.
        let mut extensoes: HashMap<String, Extensao> = HashMap::new();
        for (indice, nome) in nomes_finais.iter().enumerate() {
            let dim = self.dimensao(indice as u32)?;
            extensoes.insert(
                nome.clone(),
                Extensao {
                    linha_max: dim.linha_max.max(1),
                    coluna_max: dim.coluna_max.max(1),
                },
            );
        }

        // 3. Reescrever fórmulas a partir de uma foto do conteúdo, para
        //    a extensão não mudar no meio do caminho.
        let mut aplicacoes: Vec<(u32, i32, i32, String)> = Vec::new();
        for (indice, nome_aba) in nomes_finais.iter().enumerate() {
            let dim = self.dimensao(indice as u32)?;
            for linha in dim.linha_min..=dim.linha_max {
                for coluna in dim.coluna_min..=dim.coluna_max {
                    let conteudo = self.conteudo(indice as u32, linha, coluna)?;
                    if !conteudo.starts_with('=') {
                        continue;
                    }
                    let reescrita = reescrever_formula(
                        &conteudo,
                        nome_aba,
                        linha,
                        coluna,
                        &nomes_finais,
                        &extensoes,
                    );
                    if reescrita != conteudo {
                        relatorio.formulas_reescritas.push(ReescritaFormula {
                            aba: nome_aba.clone(),
                            celula: celula_a1(linha, coluna),
                            antes: conteudo,
                            depois: reescrita.clone(),
                        });
                        aplicacoes.push((indice as u32, linha, coluna, reescrita));
                    }
                }
            }
        }
        for (aba, linha, coluna, formula) in aplicacoes {
            self.definir_celula(aba, linha, coluna, &formula)?;
        }
        self.avaliar();
        Ok(relatorio)
    }

    /// Migração completa a partir dos bytes do XLSX exportado do
    /// Sheets: abre sem avaliar, migra, avalia e confere os valores
    /// esperados (lista vazia pula a conferência).
    pub fn migrar_sheets_xlsx_bytes(
        bytes: &[u8],
        nome: &str,
        esperados: &[ValorEsperado],
    ) -> Result<(Self, RelatorioMigracao), Erro> {
        let mut planilha = Self::abrir_xlsx_bytes_sem_avaliar(bytes, nome)?;
        let mut relatorio = planilha.migrar_sheets()?;
        if !esperados.is_empty() {
            relatorio.conferencia = Some(planilha.conferir_valores(esperados));
        }
        Ok((planilha, relatorio))
    }

    /// Confere valores calculados contra os esperados do Sheets:
    /// número dentro da tolerância, texto/lógico/vazia exatos.
    pub fn conferir_valores(&self, esperados: &[ValorEsperado]) -> RelatorioConferencia {
        let mut relatorio = RelatorioConferencia {
            total: esperados.len(),
            identicos: 0,
            divergencias: Vec::new(),
        };
        for esperado in esperados {
            let obtido = self
                .aba_por_nome(&esperado.aba)
                .and_then(|aba| self.valor(aba, esperado.linha, esperado.coluna).ok());
            let (bate, mensagem) = match (&esperado.esperado, &obtido) {
                (Valor::Numero(e), Some(Valor::Numero(o))) => {
                    if (e - o).abs() <= esperado.tolerancia {
                        (true, String::new())
                    } else {
                        (
                            false,
                            format!("esperado {e}, calculado {o} (diferença {})", (e - o).abs()),
                        )
                    }
                }
                (e, Some(o)) if e == o => (true, String::new()),
                (e, Some(o)) => (false, format!("esperado {e:?}, calculado {o:?}")),
                (_, None) => (false, "aba ou célula inexistente".to_string()),
            };
            if bate {
                relatorio.identicos += 1;
            } else {
                relatorio.divergencias.push(Divergencia {
                    aba: esperado.aba.clone(),
                    linha: esperado.linha,
                    coluna: esperado.coluna,
                    esperado: esperado.esperado.clone(),
                    obtido,
                    mensagem,
                });
            }
        }
        relatorio
    }
}

fn truncar(texto: &str, maximo: usize) -> String {
    texto.chars().take(maximo).collect()
}

/// Coluna 1-based para letras (`1` → `A`, `27` → `AA`).
fn coluna_letras(mut coluna: i32) -> String {
    let mut letras = Vec::new();
    while coluna > 0 {
        coluna -= 1;
        letras.push((b'A' + (coluna % 26) as u8) as char);
        coluna /= 26;
    }
    letras.iter().rev().collect()
}

fn celula_a1(linha: i32, coluna: i32) -> String {
    format!("{}{}", coluna_letras(coluna), linha)
}

/// `C5`/`$C$5` → `(linha, coluna)` 1-based.
fn parsear_a1(celula: &str) -> Option<(i32, i32)> {
    let limpa: String = celula.chars().filter(|c| *c != '$').collect();
    let corte = limpa.find(|c: char| c.is_ascii_digit())?;
    let (letras, digitos) = limpa.split_at(corte);
    if letras.is_empty() || digitos.is_empty() {
        return None;
    }
    let mut coluna: i32 = 0;
    for c in letras.chars() {
        if !c.is_ascii_alphabetic() {
            return None;
        }
        coluna = coluna * 26 + (c.to_ascii_uppercase() as i32 - 'A' as i32 + 1);
    }
    Some((digitos.parse().ok()?, coluna))
}

/// Parte de um range como escrita: `($ presente, número)`, se houver.
type ParteRange = Option<(bool, i32)>;

/// Referência de range como escrita na fórmula.
#[derive(Debug, Clone)]
struct RangeEscrito {
    coluna_ini: ParteRange,
    linha_ini: ParteRange,
    coluna_fim: ParteRange,
    linha_fim: ParteRange,
}

/// Tenta ler `[$]COL[$]LINHA:[$]COL[$]LINHA` (partes podem faltar nos
/// ranges abertos) a partir de `inicio`. Devolve o range e quantos
/// bytes ele ocupa. Exige o `:` e pelo menos uma coluna ou linha de
/// cada lado, para não casar com número solto nem nome de função.
fn ler_range(texto: &str, inicio: usize) -> Option<(RangeEscrito, usize)> {
    let bytes = texto.as_bytes();
    let mut i = inicio;
    let ler_parte = |i: &mut usize| -> (ParteRange, ParteRange) {
        let mut coluna = None;
        let mut linha = None;
        let dolar_coluna = if bytes.get(*i) == Some(&b'$') {
            *i += 1;
            true
        } else {
            false
        };
        let comeco_letras = *i;
        while bytes.get(*i).is_some_and(|b| b.is_ascii_alphabetic()) {
            *i += 1;
        }
        if *i > comeco_letras {
            let letras = &texto[comeco_letras..*i];
            if letras.len() > 3 {
                return (None, None);
            }
            let mut numero = 0i32;
            for c in letras.chars() {
                numero = numero * 26 + (c.to_ascii_uppercase() as i32 - 'A' as i32 + 1);
            }
            coluna = Some((dolar_coluna, numero));
        }
        let dolar_linha = if bytes.get(*i) == Some(&b'$') {
            *i += 1;
            true
        } else {
            false
        };
        let comeco_digitos = *i;
        while bytes.get(*i).is_some_and(|b| b.is_ascii_digit()) {
            *i += 1;
        }
        if *i > comeco_digitos {
            linha = texto[comeco_digitos..*i]
                .parse::<i32>()
                .ok()
                .map(|n| (dolar_linha, n));
        }
        (coluna, linha)
    };

    let (coluna_ini, linha_ini) = ler_parte(&mut i);
    if coluna_ini.is_none() && linha_ini.is_none() {
        return None;
    }
    if bytes.get(i) != Some(&b':') {
        return None;
    }
    i += 1;
    let (coluna_fim, linha_fim) = ler_parte(&mut i);
    if coluna_fim.is_none() && linha_fim.is_none() {
        return None;
    }
    // Range precisa ser coerente: coluna com coluna ou linha com linha.
    if (coluna_ini.is_some() || linha_ini.is_some())
        && coluna_ini.is_none() != coluna_fim.is_none()
        && linha_ini.is_some()
        && linha_fim.is_some()
    {
        return None;
    }
    Some((
        RangeEscrito {
            coluna_ini,
            linha_ini,
            coluna_fim,
            linha_fim,
        },
        i - inicio,
    ))
}

/// Reescreve um range limitado à extensão da aba alvo. Devolve `None`
/// se o range já está dentro dos dados e fechado (nada a fazer).
fn limitar_range(
    range: &RangeEscrito,
    extensao: Extensao,
    celula_propria: Option<(i32, i32)>,
) -> Option<String> {
    // Linha final: aberta ou além dos dados corta na extensão, nunca
    // antes da linha inicial e nunca incluindo a própria célula.
    let linha_ini = range.linha_ini.map_or(1, |(_, n)| n);
    let mut linha_fim = range.linha_fim.map_or(extensao.linha_max, |(_, n)| n);
    let mut mudou = range.linha_ini.is_none() || range.linha_fim.is_none();
    if linha_fim > extensao.linha_max {
        linha_fim = extensao.linha_max;
        mudou = true;
    }
    if linha_fim < linha_ini {
        linha_fim = linha_ini;
        mudou = true;
    }
    let coluna_ini = range.coluna_ini.map_or(1, |(_, n)| n);
    let mut coluna_fim = range.coluna_fim.map_or(extensao.coluna_max, |(_, n)| n);
    if range.coluna_ini.is_none() || range.coluna_fim.is_none() {
        mudou = true;
    }
    if coluna_fim > extensao.coluna_max {
        coluna_fim = extensao.coluna_max;
        mudou = true;
    }
    if coluna_fim < coluna_ini {
        coluna_fim = coluna_ini;
        mudou = true;
    }
    if let Some((linha, coluna)) = celula_propria {
        if (linha_ini..=linha_fim).contains(&linha)
            && (coluna_ini..=coluna_fim).contains(&coluna)
            && (range.linha_fim.is_none() || linha_fim >= linha)
        {
            // Total logo abaixo/ao lado dos dados: corta antes de si
            // mesmo para não virar referência circular.
            if linha > linha_ini && coluna_ini == coluna_fim {
                linha_fim = linha - 1;
                mudou = true;
            } else if coluna > coluna_ini && linha_ini == linha_fim {
                coluna_fim = coluna - 1;
                mudou = true;
            }
        }
    }
    if !mudou {
        return None;
    }
    let fmt_coluna = |parte: ParteRange, numero: i32| {
        let dolar = if parte.is_some_and(|(d, _)| d) {
            "$"
        } else {
            ""
        };
        format!("{dolar}{}", coluna_letras(numero))
    };
    let fmt_linha = |parte: ParteRange, numero: i32| {
        let dolar = if parte.is_some_and(|(d, _)| d) {
            "$"
        } else {
            ""
        };
        format!("{dolar}{numero}")
    };
    Some(format!(
        "{}{}:{}{}",
        fmt_coluna(range.coluna_ini, coluna_ini),
        fmt_linha(range.linha_ini, linha_ini),
        fmt_coluna(range.coluna_fim, coluna_fim),
        fmt_linha(range.linha_fim, linha_fim),
    ))
}

/// Aba final correspondente a um nome referenciado em fórmula: o nome
/// exato, ou a forma convertida dele se ela é uma aba existente
/// (`'12/26'` → aba `12-26`).
fn aba_alvo<'a>(referenciado: &str, nomes_finais: &'a [String]) -> Option<&'a str> {
    if let Some(nome) = nomes_finais.iter().find(|n| n.as_str() == referenciado) {
        return Some(nome);
    }
    let convertido = nome_aba_excel(referenciado);
    nomes_finais
        .iter()
        .find(|n| **n == convertido)
        .map(String::as_str)
}

/// Nome de aba como referência em fórmula: entre aspas simples se
/// precisa (espaço, hífen começando número etc.), simples se não.
fn referencia_aba(nome: &str) -> String {
    let simples = !nome.is_empty()
        && nome
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        && !nome.chars().next().is_some_and(|c| c.is_ascii_digit());
    if simples {
        nome.to_string()
    } else {
        format!("'{}'", nome.replace('\'', "''"))
    }
}

/// Reescreve uma fórmula: referências a aba pelo nome velho e ranges
/// abertos/além dos dados. Texto entre aspas duplas não é tocado.
fn reescrever_formula(
    formula: &str,
    aba_atual: &str,
    linha_celula: i32,
    coluna_celula: i32,
    nomes_finais: &[String],
    extensoes: &HashMap<String, Extensao>,
) -> String {
    let bytes = formula.as_bytes();
    let mut saida = String::with_capacity(formula.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        // Texto entre aspas duplas: copia sem tocar.
        if c == '"' {
            let comeco = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    if bytes.get(i + 1) == Some(&b'"') {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            saida.push_str(&formula[comeco..i]);
            continue;
        }
        // Referência a aba: 'nome'! ou Nome!
        if c == '\'' || c.is_ascii_alphabetic() || c == '_' {
            if let Some((referenciado, consumido)) = ler_referencia_aba(formula, i) {
                let depois = i + consumido;
                if let Some(alvo) = aba_alvo(&referenciado, nomes_finais) {
                    // Range logo depois da referência usa a extensão
                    // da aba alvo; célula própria só conta se for a
                    // mesma aba.
                    if let Some((range, tamanho)) = ler_range(formula, depois) {
                        let propria = (alvo == aba_atual).then_some((linha_celula, coluna_celula));
                        if let Some(limitado) = limitar_range(&range, extensoes[alvo], propria) {
                            saida.push_str(&referencia_aba(alvo));
                            saida.push('!');
                            saida.push_str(&limitado);
                            i = depois + tamanho;
                            continue;
                        }
                    }
                    if alvo != referenciado {
                        saida.push_str(&referencia_aba(alvo));
                        saida.push('!');
                        i = depois;
                        continue;
                    }
                }
                saida.push_str(&formula[i..depois]);
                i = depois;
                continue;
            }
        }
        // Range na própria aba. Não casar no meio de nome/número.
        let anterior_ok = i == 0
            || !(bytes[i - 1].is_ascii_alphanumeric()
                || matches!(bytes[i - 1], b'_' | b'.' | b'!'));
        if anterior_ok && (c == '$' || c.is_ascii_alphabetic() || c.is_ascii_digit()) {
            if let Some((range, tamanho)) = ler_range(formula, i) {
                // Nome de função seguido de ':' não existe; mas `B2:B`
                // dentro de identificador já foi barrado acima.
                if let Some(limitado) = limitar_range(
                    &range,
                    extensoes[aba_atual],
                    Some((linha_celula, coluna_celula)),
                ) {
                    saida.push_str(&limitado);
                    i += tamanho;
                    continue;
                }
            }
        }
        // Copia um caractere UTF-8 inteiro.
        let tamanho = formula[i..].chars().next().map_or(1, char::len_utf8);
        saida.push_str(&formula[i..i + tamanho]);
        i += tamanho;
    }
    saida
}

/// Lê `'nome'!` ou `Nome!` a partir de `inicio`; devolve o nome e os
/// bytes consumidos incluindo o `!`.
fn ler_referencia_aba(texto: &str, inicio: usize) -> Option<(String, usize)> {
    let bytes = texto.as_bytes();
    if bytes[inicio] == b'\'' {
        let mut nome = String::new();
        let mut i = inicio + 1;
        loop {
            match bytes.get(i) {
                Some(b'\'') if bytes.get(i + 1) == Some(&b'\'') => {
                    nome.push('\'');
                    i += 2;
                }
                Some(b'\'') => {
                    i += 1;
                    break;
                }
                Some(_) => {
                    let tamanho = texto[i..].chars().next().map_or(1, char::len_utf8);
                    nome.push_str(&texto[i..i + tamanho]);
                    i += tamanho;
                }
                None => return None,
            }
        }
        if bytes.get(i) == Some(&b'!') {
            Some((nome, i + 1 - inicio))
        } else {
            None
        }
    } else {
        let mut i = inicio;
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
        {
            i += 1;
        }
        if i > inicio && bytes.get(i) == Some(&b'!') {
            Some((texto[inicio..i].to_string(), i + 1 - inicio))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn contexto() -> (Vec<String>, HashMap<String, Extensao>) {
        let nomes = vec!["12-26".to_string(), "resumo".to_string()];
        let mut extensoes = HashMap::new();
        extensoes.insert(
            "12-26".to_string(),
            Extensao {
                linha_max: 4,
                coluna_max: 2,
            },
        );
        extensoes.insert(
            "resumo".to_string(),
            Extensao {
                linha_max: 1,
                coluna_max: 1,
            },
        );
        (nomes, extensoes)
    }

    #[test]
    fn range_gigante_corta_na_extensao_sem_avaliar() {
        // O caso do protótipo: B2:B100000 travou 49 min. Aqui só a
        // reescrita pura é testada — avaliar é o que se evita.
        let (nomes, extensoes) = contexto();
        assert_eq!(
            reescrever_formula("=SUM(B2:B100000)", "12-26", 1, 4, &nomes, &extensoes),
            "=SUM(B2:B4)"
        );
        assert_eq!(
            reescrever_formula("=SUM(B:B)", "12-26", 1, 4, &nomes, &extensoes),
            "=SUM(B1:B4)"
        );
        assert_eq!(
            reescrever_formula("=SUM(2:2)", "12-26", 1, 4, &nomes, &extensoes),
            "=SUM(A2:B2)"
        );
    }

    #[test]
    fn range_dentro_dos_dados_nao_mexe() {
        let (nomes, extensoes) = contexto();
        assert_eq!(
            reescrever_formula(
                "=SUM(B2:B4)+SUMIF(A2:A4;\"x\";B2:B4)",
                "12-26",
                1,
                4,
                &nomes,
                &extensoes
            ),
            "=SUM(B2:B4)+SUMIF(A2:A4;\"x\";B2:B4)"
        );
    }

    #[test]
    fn total_abaixo_dos_dados_nao_vira_circular() {
        let (nomes, mut extensoes) = contexto();
        // Extensão inclui a própria célula do total em B5.
        extensoes.insert(
            "12-26".to_string(),
            Extensao {
                linha_max: 5,
                coluna_max: 2,
            },
        );
        assert_eq!(
            reescrever_formula("=SUM(B2:B)", "12-26", 5, 2, &nomes, &extensoes),
            "=SUM(B2:B4)"
        );
    }

    #[test]
    fn aba_inexistente_fica_como_esta() {
        let (nomes, extensoes) = contexto();
        assert_eq!(
            reescrever_formula("=SUM('outra'!B2:B)", "resumo", 1, 1, &nomes, &extensoes),
            "=SUM('outra'!B2:B)"
        );
    }
}
