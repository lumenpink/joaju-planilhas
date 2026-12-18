# joaju-planilhas

Engine de planilhas do Joaju sobre o IronCalc com locale pt: abrir
XLSX, ler células e valores calculados, editar e salvar XLSX; CSV com
schema sidecar e validação; migração do Google Sheets com conferência
de valores. Sem
interface — a grade interativa vive no Mandu, a renderização estática
de planilha embutida vive no Joaju (SPEC-002/ADR-005 do ecossistema de
arquivos Tulipa).

Publicação somente no registro local da Gambi, nunca no crates.io
oficial:

```toml
[dependencies]
joaju-planilhas = { version = "=0.1.0-dev.3", registry = "lumen" }
```

```rust
use joaju_planilhas::{Planilha, Valor};

let mut planilha = Planilha::nova("contas")?;
planilha.definir_celula(0, 1, 1, "1.655,35")?;
planilha.definir_celula(0, 2, 1, "344,65")?;
planilha.definir_celula(0, 3, 1, "=SUM(A1:A2)")?;
assert_eq!(planilha.valor(0, 3, 1)?, Valor::Numero(2000.0));
let bytes = planilha.salvar_xlsx_bytes()?;
# Ok::<(), joaju_planilhas::Erro>(())
```

Locale pt por padrão: decimal com vírgula, separador de argumentos
`;`, agrupamento de milhares na exibição (`valor_formatado`). Nomes
de função em inglês (`SUM`, `SUMIF`, `IF`) por enquanto: a
`0.9.1-pt.1` traz o locale pt, ainda não o idioma pt. XLSX é
o formato de depósito; fórmulas e múltiplas abas são preservadas na
ida e volta.

Render estático para a borda (fuxico#67): `renderizar_html` na
biblioteca e o binário `joaju-planilhas render` (XLSX por stdin ou
arquivo, fragmento HTML escapado e truncado com aviso no stdout).

Marcos entregues na crate: 1 (XLSX mínimo), 3 na parte da crate (CSV
com schema sidecar `nome.schema.toml`: colunas, tipos e vocabulário
virando validação localizada por célula e checagem de valor avulso
para a grade desenhar a lista suspensa; salvar CSV limpo com diff
legível) e 4 na parte da crate (migração do Sheets: `12/26` → `12-26`
com mapa, ranges abertos `B2:B` limitados ao tamanho real da aba,
conferência de valores contra esperados). Próximos marcos (grade no
Mandu, bloco embutido) estão na SPEC-002 do ecossistema; os contratos
desta crate são os documentos de marco em `docs/dev/`.

```rust
use joaju_planilhas::{Esquema, TabelaCsv};

let esquema = Esquema::de_toml(
    "[[coluna]]\nnome = \"sexo\"\ntipo = \"vocabulario\"\nvalores = [\"M\", \"F\"]\n",
)?;
let tabela = TabelaCsv::abrir_csv_texto("sexo\nX\n")?;
let erros = tabela.validar(&esquema);
assert_eq!(erros.len(), 1);
assert_eq!((erros[0].linha, erros[0].coluna), (2, 1));
# Ok::<(), joaju_planilhas::Erro>(())
```

Licença Apache-2.0.

Orgulhosamente produzido por uma [travesti latina](https://travesti.2lp.in/pt/) 🏳️‍⚧️ :)
Joaju Planilhas v0.1.0-dev.3 • por [Lumen Pink](https://lumen.pink) • Brasil 🇧🇷 • [Apache-2.0](LICENSE)
