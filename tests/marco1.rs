//! Marco 1 (docs/dev/marco1-crate-minima-xlsx.md): fixture XLSX anonimizada gerada em teste,
//! sem nenhum dado real. Valores pt-BR, SUMIF/IF, ida e volta.

use joaju_planilhas::{Planilha, Valor};

/// Fixture anonimizada: itens fictícios com categoria e valor.
fn fixture() -> Planilha {
    let mut p = Planilha::nova("fixture-anonimizada").unwrap();
    let linhas = [
        ("item", "categoria", "valor"),
        ("alfa", "fixo", "1.655,35"),
        ("beta", "variavel", "344,65"),
        ("gama", "fixo", "500,00"),
    ];
    for (i, (item, categoria, valor)) in linhas.iter().enumerate() {
        let linha = i as i32 + 1;
        p.definir_celula(0, linha, 1, item).unwrap();
        p.definir_celula(0, linha, 2, categoria).unwrap();
        p.definir_celula(0, linha, 3, valor).unwrap();
    }
    // Total geral e total só da categoria "fixo" (SUMIF), veredito (IF).
    p.definir_celula(0, 5, 3, "=SUM(C2:C4)").unwrap();
    p.definir_celula(0, 6, 3, "=SUMIF(B2:B4;\"fixo\";C2:C4)")
        .unwrap();
    p.definir_celula(0, 7, 3, "=IF(C5>2000;\"acima\";\"abaixo\")")
        .unwrap();
    p
}

#[test]
fn le_valores_e_calculados_em_pt() {
    let p = fixture();
    assert_eq!(p.valor(0, 2, 3).unwrap(), Valor::Numero(1655.35));
    assert_eq!(p.valor(0, 2, 1).unwrap(), Valor::Texto("alfa".into()));
    assert_eq!(p.valor(0, 5, 3).unwrap(), Valor::Numero(2500.0));
    assert_eq!(p.valor(0, 6, 3).unwrap(), Valor::Numero(2155.35));
    assert_eq!(p.valor(0, 7, 3).unwrap(), Valor::Texto("acima".into()));
    assert_eq!(p.valor(0, 9, 9).unwrap(), Valor::Vazia);
}

#[test]
fn exibicao_pt_agrupa_milhares_e_usa_virgula() {
    let p = fixture();
    assert_eq!(p.valor_formatado(0, 2, 3).unwrap(), "1.655,35");
    assert_eq!(p.valor_formatado(0, 5, 3).unwrap(), "2.500,00");
}

#[test]
fn conteudo_preserva_formula_localizada() {
    let p = fixture();
    assert_eq!(p.conteudo(0, 5, 3).unwrap(), "=SUM(C2:C4)");
    assert_eq!(p.conteudo(0, 6, 3).unwrap(), "=SUMIF(B2:B4;\"fixo\";C2:C4)");
}

#[test]
fn ida_e_volta_por_bytes_preserva_formula_e_valor() {
    let p = fixture();
    let bytes = p.salvar_xlsx_bytes().unwrap();
    assert_eq!(&bytes[..2], b"PK", "XLSX é um zip");

    let reaberta = Planilha::abrir_xlsx_bytes(&bytes, "fixture-anonimizada").unwrap();
    assert_eq!(reaberta.valor(0, 5, 3).unwrap(), Valor::Numero(2500.0));
    assert_eq!(reaberta.valor(0, 6, 3).unwrap(), Valor::Numero(2155.35));
    assert_eq!(reaberta.conteudo(0, 5, 3).unwrap(), "=SUM(C2:C4)");
    assert_eq!(reaberta.valor_formatado(0, 2, 3).unwrap(), "1.655,35");
}

#[test]
fn ida_e_volta_por_caminho_sobrescreve() {
    let dir = std::env::temp_dir().join(format!("joaju-planilhas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let caminho = dir.join("fixture.xlsx");

    fixture().salvar_xlsx(&caminho).unwrap();
    // Salvar de novo por cima não pode falhar: conflito é da casca.
    fixture().salvar_xlsx(&caminho).unwrap();

    let reaberta = Planilha::abrir_xlsx(&caminho).unwrap();
    assert_eq!(reaberta.valor(0, 5, 3).unwrap(), Valor::Numero(2500.0));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn editar_recalcula_dependentes() {
    let mut p = fixture();
    p.definir_celula(0, 3, 3, "844,65").unwrap();
    assert_eq!(p.valor(0, 5, 3).unwrap(), Valor::Numero(3000.0));
}

#[test]
fn abas_criar_renomear_buscar_e_dimensao() {
    let mut p = fixture();
    assert_eq!(p.abas().len(), 1);
    let indice = p.nova_aba().unwrap();
    p.renomear_aba(indice, "resumo").unwrap();
    p.definir_celula(indice, 1, 1, "=Sheet1!C5").unwrap();
    assert_eq!(p.aba_por_nome("resumo"), Some(indice));
    assert_eq!(p.aba_por_nome("inexistente"), None);
    assert_eq!(p.valor(indice, 1, 1).unwrap(), Valor::Numero(2500.0));

    let dim = p.dimensao(0).unwrap();
    assert_eq!((dim.linha_min, dim.linha_max), (1, 7));
    assert_eq!((dim.coluna_min, dim.coluna_max), (1, 3));

    // Múltiplas abas sobrevivem à ida e volta.
    let bytes = p.salvar_xlsx_bytes().unwrap();
    let reaberta = Planilha::abrir_xlsx_bytes(&bytes, "fixture").unwrap();
    assert_eq!(reaberta.abas().len(), 2);
    assert_eq!(reaberta.aba_por_nome("resumo"), Some(indice));
}

#[test]
fn desfazer_e_refazer() {
    let mut p = Planilha::nova("undo").unwrap();
    p.definir_celula(0, 1, 1, "10,5").unwrap();
    assert!(p.pode_desfazer());
    p.desfazer().unwrap();
    assert_eq!(p.valor(0, 1, 1).unwrap(), Valor::Vazia);
    assert!(p.pode_refazer());
    p.refazer().unwrap();
    assert_eq!(p.valor(0, 1, 1).unwrap(), Valor::Numero(10.5));
}

#[test]
fn bytes_invalidos_dao_erro_nao_panico() {
    assert!(Planilha::abrir_xlsx_bytes(b"isto nao e xlsx", "x").is_err());
    assert!(Planilha::abrir_xlsx_bytes(b"", "x").is_err());
}

#[test]
fn celula_fora_da_aba_dao_erro() {
    let p = fixture();
    assert!(p.valor(99, 1, 1).is_err());
    assert!(p.dimensao(99).is_err());
}
