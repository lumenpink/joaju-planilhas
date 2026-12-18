//! Render HTML estático para a borda (docs/dev/render-html-e-cli.md, fuxico#67).
//! Escape de conteúdo de terceiro, valores pt-BR agrupados,
//! truncamento com aviso e CLI por stdin.

use std::io::Write;
use std::process::{Command, Stdio};

use joaju_planilhas::{renderizar_html, LimitesRender, Planilha};

fn fixture() -> Planilha {
    let mut p = Planilha::nova("contas").unwrap();
    p.renomear_aba(0, "dezembro").unwrap();
    p.definir_celula(0, 1, 1, "item").unwrap();
    p.definir_celula(0, 1, 2, "valor").unwrap();
    p.definir_celula(0, 2, 1, "<script>alert(1)</script>")
        .unwrap();
    p.definir_celula(0, 2, 2, "1.655,35").unwrap();
    p.definir_celula(0, 3, 1, "beta & \"cia\"").unwrap();
    p.definir_celula(0, 3, 2, "844,65").unwrap();
    p.definir_celula(0, 4, 1, "total").unwrap();
    p.definir_celula(0, 4, 2, "=SUM(B2:B3)").unwrap();
    let segunda = p.nova_aba().unwrap();
    p.renomear_aba(segunda, "resumo <b>").unwrap();
    p.definir_celula(segunda, 1, 1, "oi").unwrap();
    p
}

#[test]
fn renderiza_abas_e_valores_pt_agrupados() {
    let html = renderizar_html(&fixture(), &LimitesRender::default());
    assert!(html.contains("dezembro"), "{html}");
    assert!(html.contains("1.655,35"), "{html}");
    // Fórmula aparece pelo resultado calculado, não pela fórmula.
    assert!(html.contains("2.500,00"), "{html}");
    assert!(!html.contains("SUM"), "{html}");
    assert!(html.contains("planilha-tabela"), "{html}");
}

#[test]
fn escapa_texto_de_celula_e_nome_de_aba() {
    let html = renderizar_html(&fixture(), &LimitesRender::default());
    assert!(!html.contains("<script>"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
    assert!(html.contains("beta &amp; &quot;cia&quot;"), "{html}");
    assert!(html.contains("resumo &lt;b&gt;"), "{html}");
}

#[test]
fn trunca_com_aviso_nos_limites() {
    let mut p = Planilha::nova("grande").unwrap();
    for linha in 1..=10 {
        for coluna in 1..=6 {
            p.definir_celula(0, linha, coluna, "x").unwrap();
        }
    }
    let limites = LimitesRender {
        max_linhas: 3,
        max_colunas: 2,
    };
    let html = renderizar_html(&p, &limites);
    assert!(html.contains("planilha-truncada"), "{html}");
    assert!(html.contains("7 linha"), "{html}");
    assert!(html.contains("4 coluna"), "{html}");
    assert_eq!(html.matches("<tr>").count(), 3, "{html}");
}

#[test]
fn cli_render_le_xlsx_do_stdin() {
    let bytes = fixture().salvar_xlsx_bytes().unwrap();
    let mut filho = Command::new(env!("CARGO_BIN_EXE_joaju-planilhas"))
        .arg("render")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    filho.stdin.take().unwrap().write_all(&bytes).unwrap();
    let saida = filho.wait_with_output().unwrap();
    assert!(
        saida.status.success(),
        "{:?}",
        String::from_utf8_lossy(&saida.stderr)
    );
    let html = String::from_utf8(saida.stdout).unwrap();
    assert!(html.contains("2.500,00"), "{html}");
    assert!(!html.contains("<script>"), "{html}");
}

#[test]
fn cli_render_recusa_lixo_com_erro() {
    let mut filho = Command::new(env!("CARGO_BIN_EXE_joaju-planilhas"))
        .arg("render")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    filho
        .stdin
        .take()
        .unwrap()
        .write_all(b"isto nao e xlsx")
        .unwrap();
    let saida = filho.wait_with_output().unwrap();
    assert!(!saida.status.success());
    assert!(saida.stdout.is_empty());
    assert!(!saida.stderr.is_empty());
}
