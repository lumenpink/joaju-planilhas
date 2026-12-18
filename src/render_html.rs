//! Render HTML estático da planilha para exibição na borda
//! (docs/dev/render-html-e-cli.md, fuxico#67): fragmento com abas e valores formatados
//! pt-BR, escape de todo conteúdo e limites com aviso de
//! truncamento. Planilha compartilhada é conteúdo de terceiro.

use crate::{Planilha, Valor};

/// Limites de exibição por aba no render estático.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitesRender {
    /// Máximo de linhas exibidas por aba.
    pub max_linhas: usize,
    /// Máximo de colunas exibidas por aba.
    pub max_colunas: usize,
}

impl Default for LimitesRender {
    fn default() -> Self {
        Self {
            max_linhas: 500,
            max_colunas: 50,
        }
    }
}

/// Escape HTML de texto vindo da planilha (célula, nome de aba).
fn escapar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '&' => saida.push_str("&amp;"),
            '<' => saida.push_str("&lt;"),
            '>' => saida.push_str("&gt;"),
            '"' => saida.push_str("&quot;"),
            '\'' => saida.push_str("&#39;"),
            _ => saida.push(c),
        }
    }
    saida
}

/// Fragmento HTML da planilha: uma seção por aba visível, valores
/// calculados formatados em pt-BR agrupados. Sem `<html>`/`<head>`:
/// quem monta a página é a borda.
pub fn renderizar_html(planilha: &Planilha, limites: &LimitesRender) -> String {
    let mut html = String::from("<div class=\"planilha\">\n");
    for aba in planilha.abas() {
        if aba.estado != "visible" {
            continue;
        }
        html.push_str("<section class=\"planilha-aba\">\n<h2>");
        html.push_str(&escapar(&aba.nome));
        html.push_str("</h2>\n");

        let dimensao = planilha.dimensao(aba.indice).ok();
        let vazia =
            dimensao.is_none_or(|d| d.linha_max < d.linha_min || d.coluna_max < d.coluna_min);
        if vazia {
            html.push_str("<p class=\"planilha-vazia\">Aba vazia.</p>\n</section>\n");
            continue;
        }
        let dimensao = dimensao.expect("dimensão presente quando não vazia");

        let total_linhas = (dimensao.linha_max - dimensao.linha_min + 1).max(0) as usize;
        let total_colunas = (dimensao.coluna_max - dimensao.coluna_min + 1).max(0) as usize;
        let linhas = total_linhas.min(limites.max_linhas);
        let colunas = total_colunas.min(limites.max_colunas);

        html.push_str("<table class=\"planilha-tabela\">\n<tbody>\n");
        for i in 0..linhas {
            let linha = dimensao.linha_min + i as i32;
            html.push_str("<tr>");
            for j in 0..colunas {
                let coluna = dimensao.coluna_min + j as i32;
                let numerica = matches!(
                    planilha.valor(aba.indice, linha, coluna),
                    Ok(Valor::Numero(_))
                );
                let texto = planilha
                    .valor_formatado(aba.indice, linha, coluna)
                    .unwrap_or_default();
                if numerica {
                    html.push_str("<td class=\"planilha-numero\">");
                } else {
                    html.push_str("<td>");
                }
                html.push_str(&escapar(&texto));
                html.push_str("</td>");
            }
            html.push_str("</tr>\n");
        }
        html.push_str("</tbody>\n</table>\n");

        let fora_linhas = total_linhas - linhas;
        let fora_colunas = total_colunas - colunas;
        if fora_linhas > 0 || fora_colunas > 0 {
            html.push_str("<p class=\"planilha-truncada\">Exibição truncada:");
            if fora_linhas > 0 {
                html.push_str(&format!(" {fora_linhas} linha(s) fora da exibição;"));
            }
            if fora_colunas > 0 {
                html.push_str(&format!(" {fora_colunas} coluna(s) fora da exibição;"));
            }
            html.push_str(" baixe o arquivo original para ver a planilha inteira.</p>\n");
        }
        html.push_str("</section>\n");
    }
    html.push_str("</div>\n");
    html
}
