//! Marco 3, parte da crate (docs/dev/csv-schema-sidecar.md): CSV com schema sidecar,
//! validação localizada, salvar limpo com diff. Fixture anonimizada
//! no espírito do heredograma (sexo/afetado), sem dado real.

use joaju_planilhas::{Esquema, TabelaCsv, TipoColuna, Valor};

const SCHEMA: &str = r#"
gerador = "pedigree"
cabecalho = true

[[coluna]]
nome = "nome"
tipo = "texto"
obrigatoria = true

[[coluna]]
nome = "sexo"
tipo = "vocabulario"
obrigatoria = true
valores = ["M", "F"]

[[coluna]]
nome = "afetado"
tipo = "vocabulario"
valores = ["sim", "não"]

[[coluna]]
nome = "idade"
tipo = "inteiro"
minimo = 0
maximo = 130

[[coluna]]
nome = "peso"
tipo = "numero"
"#;

const CSV_VALIDO: &str = "nome;sexo;afetado;idade;peso\n\
                         alfa;M;sim;42;1.655,35\n\
                         beta;F;não;;344,65\n";

#[test]
fn schema_parseia_colunas_tipos_e_vocabulario() {
    let esquema = Esquema::de_toml(SCHEMA).unwrap();
    assert_eq!(esquema.gerador.as_deref(), Some("pedigree"));
    assert!(esquema.cabecalho);
    assert_eq!(esquema.colunas.len(), 5);
    let sexo = esquema.coluna("sexo").unwrap();
    assert_eq!(sexo.tipo, TipoColuna::Vocabulario);
    assert!(sexo.obrigatoria);
    assert_eq!(sexo.valores, vec!["M".to_string(), "F".to_string()]);
    assert_eq!(esquema.coluna("idade").unwrap().maximo, Some(130.0));
    assert!(esquema.coluna("inexistente").is_none());
}

#[test]
fn csv_valido_passa_sem_erros() {
    let esquema = Esquema::de_toml(SCHEMA).unwrap();
    let tabela = TabelaCsv::abrir_csv_texto(CSV_VALIDO).unwrap();
    assert_eq!(tabela.delimitador(), ';');
    assert_eq!(tabela.total_linhas(), 3);
    assert_eq!(tabela.celula(2, 1), Some("alfa"));
    assert_eq!(tabela.validar(&esquema), Vec::new());
}

#[test]
fn erros_sao_localizados_por_celula_e_vem_todos() {
    let esquema = Esquema::de_toml(SCHEMA).unwrap();
    let csv = "nome;sexo;afetado;idade;peso\n\
               alfa;X;talvez;quarenta;pesado\n\
               ;F;sim;200;10,5\n";
    let tabela = TabelaCsv::abrir_csv_texto(csv).unwrap();
    let erros = tabela.validar(&esquema);
    let posicoes: Vec<(usize, usize)> = erros.iter().map(|e| (e.linha, e.coluna)).collect();
    assert_eq!(
        posicoes,
        vec![(2, 2), (2, 3), (2, 4), (2, 5), (3, 1), (3, 4)]
    );
    assert_eq!(erros[0].nome_coluna.as_deref(), Some("sexo"));
    assert_eq!(erros[0].valor, "X");
    assert!(erros[0].mensagem.contains("M"), "{}", erros[0].mensagem);
    assert!(format!("{}", erros[0]).starts_with("L2 C2 (sexo):"));
    assert!(
        erros[4].mensagem.contains("obrigat"),
        "{}",
        erros[4].mensagem
    );
    assert!(erros[5].mensagem.contains("130"), "{}", erros[5].mensagem);
}

#[test]
fn cabecalho_divergente_e_erro_na_linha_1() {
    let esquema = Esquema::de_toml(SCHEMA).unwrap();
    let tabela =
        TabelaCsv::abrir_csv_texto("nome;genero;afetado;idade;peso\nalfa;M;sim;1;2\n").unwrap();
    let erros = tabela.validar(&esquema);
    assert_eq!(erros.len(), 1);
    assert_eq!((erros[0].linha, erros[0].coluna), (1, 2));
}

#[test]
fn validar_valor_avulso_e_a_checagem_da_digitacao() {
    let esquema = Esquema::de_toml(SCHEMA).unwrap();
    assert!(esquema.validar_valor("sexo", "F").is_ok());
    let erro = esquema.validar_valor("sexo", "x").unwrap_err();
    assert_eq!(erro.linha, 0);
    assert_eq!(erro.coluna, 2);
    assert!(esquema.validar_valor("idade", "42").is_ok());
    assert!(esquema.validar_valor("idade", "4,2").is_err());
    assert!(esquema.validar_valor("nome", "").is_err(), "obrigatória");
    assert!(esquema.validar_valor("peso", "").is_ok(), "opcional");
    assert!(esquema.validar_valor("coluna-que-nao-existe", "x").is_err());
}

#[test]
fn tipos_logico_e_data_de_calendario() {
    let esquema = Esquema::de_toml(
        "[[coluna]]\nnome = \"ativo\"\ntipo = \"logico\"\n\
         [[coluna]]\nnome = \"nascimento\"\ntipo = \"data\"\n",
    )
    .unwrap();
    let ok =
        TabelaCsv::abrir_csv_texto("ativo;nascimento\nsim;2024-02-29\nFALSE;1979-10-05\n").unwrap();
    assert_eq!(ok.validar(&esquema), Vec::new());
    let ruim = TabelaCsv::abrir_csv_texto("ativo;nascimento\ntalvez;2026-02-30\n").unwrap();
    let erros = ruim.validar(&esquema);
    assert_eq!(erros.len(), 2);
    assert_eq!((erros[0].linha, erros[0].coluna), (2, 1));
    assert_eq!((erros[1].linha, erros[1].coluna), (2, 2));
}

#[test]
fn schema_invalido_da_erro_com_linha() {
    assert!(Esquema::de_toml("[[coluna]]\nnome = \"x\"\ntipo = \"cor\"\n").is_err());
    assert!(
        Esquema::de_toml("[[coluna]]\nnome = \"x\"\ntipo = \"texto\"\ncor = \"azul\"\n").is_err()
    );
    assert!(Esquema::de_toml("[[coluna]]\nnome = \"x\"\ntipo = \"vocabulario\"\n").is_err());
    assert!(
        Esquema::de_toml("[[coluna]]\nnome = \"x\"\ntipo = \"texto\"\nvalores = [\"a\"]\n")
            .is_err()
    );
    assert!(
        Esquema::de_toml("gerador = \"pedigree\"\n").is_err(),
        "sem coluna"
    );
    let erro = Esquema::de_toml("[[coluna]]\nnome = \"x\"\ntipo = \"cor\"\n").unwrap_err();
    assert!(format!("{erro}").contains("linha 3"), "{erro}");
}

#[test]
fn sidecar_ao_lado_do_csv_e_opcional() {
    let dir = std::env::temp_dir().join(format!("joaju-csv-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("familia.csv");
    std::fs::write(&csv, CSV_VALIDO).unwrap();

    assert_eq!(
        TabelaCsv::caminho_schema(&csv),
        dir.join("familia.schema.toml")
    );
    let (_, sem_schema) = TabelaCsv::abrir_csv_com_schema(&csv).unwrap();
    assert!(sem_schema.is_none(), "sem sidecar abre como texto livre");

    std::fs::write(dir.join("familia.schema.toml"), SCHEMA).unwrap();
    let (tabela, com_schema) = TabelaCsv::abrir_csv_com_schema(&csv).unwrap();
    let esquema = com_schema.expect("sidecar presente");
    assert_eq!(tabela.validar(&esquema), Vec::new());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn salvar_limpo_normaliza_e_diff_mostra_a_celula() {
    // CRLF, aspas desnecessárias, linha vazia no fim: sai limpo.
    let sujo = "nome;sexo\r\n\"alfa\";M\r\nbeta;F\r\n\r\n";
    let mut tabela = TabelaCsv::abrir_csv_texto(sujo).unwrap();
    assert_eq!(tabela.salvar_csv_texto(), "nome;sexo\nalfa;M\nbeta;F\n");
    assert_eq!(tabela.diff_legivel(), "", "normalizar não é diferença");

    tabela.definir_celula(2, 2, "F");
    tabela.definir_celula(4, 1, "gama");
    let diferencas = tabela.diferencas();
    assert_eq!(diferencas.len(), 2);
    assert_eq!((diferencas[0].linha, diferencas[0].coluna), (2, 2));
    assert_eq!(diferencas[0].antes.as_deref(), Some("M"));
    assert_eq!(diferencas[0].depois.as_deref(), Some("F"));
    assert_eq!(
        tabela.diff_legivel(),
        "L2 C2: \"M\" -> \"F\"\nL4 C1: (vazio) -> \"gama\"\n"
    );
    assert_eq!(
        tabela.salvar_csv_texto(),
        "nome;sexo\nalfa;F\nbeta;F\ngama\n"
    );
}

#[test]
fn aspas_e_delimitador_virgula() {
    let tabela =
        TabelaCsv::abrir_csv_texto("nome,nota\n\"alfa, a primeira\",\"disse \"\"oi\"\"\"\n")
            .unwrap();
    assert_eq!(tabela.delimitador(), ',');
    assert_eq!(tabela.celula(2, 1), Some("alfa, a primeira"));
    assert_eq!(tabela.celula(2, 2), Some("disse \"oi\""));
    assert_eq!(
        tabela.salvar_csv_texto(),
        "nome,nota\n\"alfa, a primeira\",\"disse \"\"oi\"\"\"\n"
    );
    assert!(TabelaCsv::abrir_csv_texto("a;b\n\"sem fechar;b\n").is_err());
}

#[test]
fn para_planilha_leva_valores_em_pt() {
    let tabela = TabelaCsv::abrir_csv_texto(CSV_VALIDO).unwrap();
    let planilha = tabela.para_planilha("familia").unwrap();
    assert_eq!(planilha.valor(0, 2, 5).unwrap(), Valor::Numero(1655.35));
    assert_eq!(
        planilha.valor(0, 2, 1).unwrap(),
        Valor::Texto("alfa".into())
    );
}
