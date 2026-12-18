//! Marco 4, parte da crate (docs/dev/migracao-google-sheets.md): migração do Sheets com fixture
//! anonimizada reproduzindo aba com barra e range aberto, sem dado real.

use joaju_planilhas::{nome_aba_excel, Planilha, Valor, ValorEsperado};

/// Fixture anonimizada: aba já exportada como `12-26`, mas fórmulas
/// ainda referenciando `'12/26'` e com range aberto estilo Sheets.
fn fixture() -> Planilha {
    let mut p = Planilha::nova("fixture-migracao").unwrap();
    p.renomear_aba(0, "12-26").unwrap();
    let linhas = [("alfa", "10,00"), ("beta", "20,00"), ("gama", "30,00")];
    p.definir_celula(0, 1, 1, "item").unwrap();
    p.definir_celula(0, 1, 2, "valor").unwrap();
    for (i, (item, valor)) in linhas.iter().enumerate() {
        let linha = i as i32 + 2;
        p.definir_celula(0, linha, 1, item).unwrap();
        p.definir_celula(0, linha, 2, valor).unwrap();
    }
    // Range aberto na própria aba: antes da migração é #VALUE!.
    p.definir_celula(0, 1, 4, "=SUM(B2:B)").unwrap();
    // Range fechado além dos dados (B1000 avalia rápido; B100000 é o
    // travamento do protótipo e só entra no teste da reescrita pura).
    p.definir_celula(0, 2, 4, "=SUM(B2:B1000)").unwrap();
    // Texto entre aspas não é range e não pode ser tocado.
    p.definir_celula(0, 3, 4, "=\"B2:B\"").unwrap();

    let resumo = p.nova_aba().unwrap();
    p.renomear_aba(resumo, "resumo").unwrap();
    // Nome com barra guardado na fórmula + range aberto cruzando aba.
    p.definir_celula(resumo, 1, 1, "=SUM('12/26'!B2:B)")
        .unwrap();
    p
}

#[test]
fn regra_do_nome_de_aba() {
    assert_eq!(nome_aba_excel("12/26"), "12-26");
    assert_eq!(nome_aba_excel("a\\b?c*d[e]f:g"), "a-b-c-d-e-f-g");
    assert_eq!(nome_aba_excel("  contas  "), "contas");
    assert_eq!(nome_aba_excel(""), "aba");
    assert_eq!(nome_aba_excel(&"x".repeat(40)).len(), 31);
}

#[test]
fn antes_da_migracao_range_aberto_e_erro() {
    let p = fixture();
    assert_eq!(p.valor(0, 1, 4).unwrap(), Valor::Texto("#VALUE!".into()));
    let resumo = p.aba_por_nome("resumo").unwrap();
    assert_eq!(
        p.valor(resumo, 1, 1).unwrap(),
        Valor::Texto("#ERROR!".into())
    );
}

#[test]
fn migracao_limita_ranges_e_reescreve_nome_com_barra() {
    let mut p = fixture();
    let relatorio = p.migrar_sheets().unwrap();

    assert_eq!(p.conteudo(0, 1, 4).unwrap(), "=SUM(B2:B4)");
    assert_eq!(p.valor(0, 1, 4).unwrap(), Valor::Numero(60.0));
    assert_eq!(p.conteudo(0, 2, 4).unwrap(), "=SUM(B2:B4)");
    assert_eq!(p.valor(0, 2, 4).unwrap(), Valor::Numero(60.0));
    assert_eq!(p.conteudo(0, 3, 4).unwrap(), "=\"B2:B\"", "texto intocado");

    let resumo = p.aba_por_nome("resumo").unwrap();
    assert_eq!(p.conteudo(resumo, 1, 1).unwrap(), "=SUM('12-26'!B2:B4)");
    assert_eq!(p.valor(resumo, 1, 1).unwrap(), Valor::Numero(60.0));

    assert_eq!(relatorio.formulas_reescritas.len(), 3);
    let cruzada = relatorio
        .formulas_reescritas
        .iter()
        .find(|r| r.aba == "resumo")
        .unwrap();
    assert_eq!(cruzada.celula, "A1");
    assert_eq!(cruzada.antes, "=SUM('12/26'!B2:B)");
    assert_eq!(cruzada.depois, "=SUM('12-26'!B2:B4)");
}

#[test]
fn migracao_e_idempotente() {
    let mut p = fixture();
    p.migrar_sheets().unwrap();
    let segundo = p.migrar_sheets().unwrap();
    assert!(segundo.abas_renomeadas.is_empty());
    assert!(segundo.formulas_reescritas.is_empty());
    assert_eq!(p.valor(0, 1, 4).unwrap(), Valor::Numero(60.0));
}

#[test]
fn conferencia_conta_identicos_e_localiza_divergencia() {
    let mut p = fixture();
    p.migrar_sheets().unwrap();
    let esperados = vec![
        ValorEsperado::numero("12-26", 1, 4, 60.0),
        ValorEsperado::celula("resumo", "A1", Valor::Numero(60.004)),
        ValorEsperado::numero("12-26", 2, 4, 61.0),
        ValorEsperado::texto("12-26", 2, 1, "alfa"),
    ];
    let conferencia = p.conferir_valores(&esperados);
    assert_eq!(conferencia.total, 4);
    assert_eq!(
        conferencia.identicos, 3,
        "60,004 passa na tolerância do centavo"
    );
    assert!(!conferencia.ok());
    assert_eq!(conferencia.divergencias.len(), 1);
    let divergencia = &conferencia.divergencias[0];
    assert_eq!(divergencia.aba, "12-26");
    assert_eq!((divergencia.linha, divergencia.coluna), (2, 4));
    assert_eq!(divergencia.esperado, Valor::Numero(61.0));
    assert_eq!(divergencia.obtido, Some(Valor::Numero(60.0)));
}

#[test]
fn migrar_dos_bytes_abre_sem_avaliar_e_confere() {
    let bytes = fixture().salvar_xlsx_bytes().unwrap();
    let esperados = vec![ValorEsperado::numero("resumo", 1, 1, 60.0)];
    let (planilha, relatorio) =
        Planilha::migrar_sheets_xlsx_bytes(&bytes, "fixture-migracao", &esperados).unwrap();
    assert_eq!(planilha.valor(0, 1, 4).unwrap(), Valor::Numero(60.0));
    let conferencia = relatorio.conferencia.expect("conferência pedida");
    assert!(conferencia.ok());
    assert_eq!(conferencia.identicos, 1);
    // E o XLSX migrado salva e reabre com os valores certos.
    let migrado = planilha.salvar_xlsx_bytes().unwrap();
    let reaberta = Planilha::abrir_xlsx_bytes(&migrado, "fixture-migracao").unwrap();
    assert_eq!(reaberta.valor(0, 1, 4).unwrap(), Valor::Numero(60.0));
    assert_eq!(reaberta.aba_por_nome("12-26"), Some(0));
}
