# joaju-planilhas

Engine de planilhas do Joaju sobre o IronCalc com locale pt: abrir
XLSX, ler células e valores calculados, editar e salvar XLSX. Sem
interface — a grade interativa vive no Mandu, a renderização estática
de planilha embutida vive no Joaju (SPEC-002/ADR-005 do ecossistema de
arquivos Tulipa).

Publicação somente no registro local da Gambi, nunca no crates.io
oficial:

```toml
[dependencies]
joaju-planilhas = { version = "=0.1.0-dev.1", registry = "lumen" }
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

Marco 1 entregue: crate mínima XLSX. Próximos marcos (grade no Mandu,
CSV com esquema, migração do Sheets, bloco embutido) estão na SPEC-002
do ecossistema; a spec deste marco é
`docs/specs/SPEC-001-marco1-crate-minima.md`.

Licença Apache-2.0.
