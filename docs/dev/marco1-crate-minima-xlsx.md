# Marco 1: crate mínima de planilhas (XLSX)

- Status: implementada no marco 1 (ticket #1, guarda-chuva lumen/joaju#97)
- Data: 2026-12-12
- Origem: SPEC-002 e ADR-005 do ecossistema de arquivos Tulipa
- Documento vivo migrado de `docs/specs/SPEC-001-marco1-crate-minima.md`
  no ticket #11 (GOSPLAN-005); conteúdo preservado.

## Objetivo

Crate `joaju-planilhas` mínima, sem interface: abrir XLSX, ler células
e valores calculados, editar células e salvar XLSX, encapsulando o
IronCalc `0.9.1-pt.1` do registro local `lumen`. A grade interativa é
o marco 2, no Mandu; CSV com esquema, migração do Sheets e bloco
embutido em Markdown são marcos seguintes e não entram aqui.

## Decisões

- **Locale pt por padrão**: decimal com vírgula, separador de
  argumentos `;` e agrupamento de milhares na exibição, conforme
  decisão da Lumen registrada na SPEC-002. Fuso `America/Sao_Paulo`.
  Verificado em 2026-12-12: a `0.9.1-pt.1` traz locale `pt`, mas não
  idioma `pt` (`Invalid language: pt`); nomes de função seguem em
  inglês (`SUM`, `SUMIF`, `IF`) com separador `;` até o upstream
  ganhar o idioma.
- **XLSX é o formato de depósito**: fórmulas e múltiplas abas
  preservadas na ida e volta pelo IronCalc.
- **Bytes primeiro, caminho depois**: a casca do Mandu entrega bytes e
  recebe bytes (SPEC-002, seção 2); por isso a API principal é
  `abrir_xlsx_bytes`/`salvar_xlsx_bytes`, com variantes de caminho
  como conveniência.
- **Avaliar ao abrir**: valores calculados vêm prontos mesmo quando o
  arquivo não marca `fullCalcOnLoad`.
- **Salvar sobrescreve**: diferente do `save_to_xlsx` do IronCalc, que
  recusa arquivo existente; quem decide conflito é a casca (cópia de
  conflito por hash), não a engine.
- **Escape hatch nomeado**: `user_model()`/`user_model_mut()` expõem o
  `UserModel` do IronCalc para a grade do marco 2 não ficar refém de
  uma API mínima; o tipo é re-exportado pela crate.
- **Publicação só no registro local** da Gambi (`publish = ["lumen"]`),
  nunca no crates.io oficial.

## API pública (marco 1)

- `Planilha::nova(nome)`, `Planilha::abrir_xlsx_bytes(bytes, nome)`,
  `Planilha::abrir_xlsx(caminho)`
- `salvar_xlsx_bytes() -> Vec<u8>`, `salvar_xlsx(caminho)`
- `valor(aba, linha, coluna) -> Valor` (`Vazia`, `Numero`, `Texto`,
  `Logico`), `valor_formatado(...) -> String` (exibição pt),
  `conteudo(...) -> String` (fórmula/entrada localizada)
- `definir_celula(aba, linha, coluna, entrada)` com recálculo,
  `avaliar()`
- `abas() -> Vec<Aba>`, `aba_por_nome(nome)`, `nova_aba()`,
  `renomear_aba(aba, nome)`, `dimensao(aba) -> Dimensao`
- `desfazer()`, `refazer()`, `pode_desfazer()`, `pode_refazer()`
- `Erro` próprio (`IronCalc(String)`, `Io`), linhas e colunas 1-based
  como no IronCalc e nas planilhas.

## Testes

Fixture XLSX anonimizada gerada em teste (sem dados reais): valores
pt-BR, `SUMIF`/`IF`, agrupamento de milhares na exibição,
ida e volta por bytes e por caminho preservando fórmula e valor
calculado, múltiplas abas, desfazer/refazer e erro em bytes inválidos.

## Fora de escopo

Grade/interface (Mandu, marco 2), CSV e `schema.toml` (marco 3),
conversor de migração do Sheets (marco 4), bloco `planilha` em
Markdown e renderização estática (marco 5), storage Mocambo (marco 6).
