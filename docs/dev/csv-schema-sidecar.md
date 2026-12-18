# CSV com schema sidecar e validação (marco 3, parte da crate)

- Status: implementada nesta entrega (ticket #3, guarda-chuva lumen/joaju#98)
- Data: 2026-12-12
- Origem: SPEC-002 seção 5 e DISC-003 do ecossistema de arquivos Tulipa
- Documento vivo migrado de `docs/specs/SPEC-002-csv-schema-sidecar.md`
  no ticket #11 (GOSPLAN-005); conteúdo preservado.

## Objetivo

CSV é a fonte dos geradores (pedigree, tabelas): grade em modo CSV, sem
fórmula, salvando CSV limpo com diff legível. O schema opcional ao lado
declara colunas, tipos e vocabulário permitido e vira checagem na
digitação e lista suspensa **na grade** — a grade é do Mandu e está
bloqueada aguardando autorização da Lumen. Este documento entrega a metade
da crate: abrir CSV, validar contra o schema com erros localizados por
célula, checar valor avulso (o que a grade chama a cada digitação e de
onde sai o vocabulário da lista suspensa) e salvar limpo com diff.

No XLSX, validação de dados continua sendo o buraco conhecido do
IronCalc (não implementada upstream): limitação aceita e registrada,
como manda o joaju#98 — no inventário real da Lumen (849 fórmulas,
9 funções) não apareceu uso. Reavaliar quando o upstream implementar.

## Formato do schema

`nome.csv` + `nome.schema.toml` ao lado (sidecar opcional; sem ele, CSV
abre como texto livre):

```toml
gerador = "pedigree"   # opcional: quem consome o arquivo (prévia na grade)
cabecalho = true       # opcional, padrão true: primeira linha nomeia as colunas

[[coluna]]
nome = "nome"
tipo = "texto"         # texto | inteiro | numero | logico | data | vocabulario
obrigatoria = true     # opcional, padrão false

[[coluna]]
nome = "sexo"
tipo = "vocabulario"
valores = ["M", "F"]   # obrigatório em vocabulario, proibido nos demais

[[coluna]]
nome = "idade"
tipo = "inteiro"
minimo = 0             # opcional, só inteiro/numero
maximo = 130
```

O parser é próprio e estrito de propósito (sem dependência nova):
chave desconhecida, tipo desconhecido, coluna duplicada, `valores`
fora de `vocabulario`, `minimo > maximo` e schema sem coluna são erro
com a linha do arquivo. Só o subconjunto de TOML acima é aceito
(strings básicas, booleanos, números, array de strings numa linha,
comentários com `#`).

## Validação

- Com `cabecalho = true`, a primeira linha precisa nomear as colunas do
  schema, na ordem; divergência é erro localizado na linha 1. Sem
  cabeçalho, os dados começam na linha 1.
- Cada célula de dado é checada: obrigatória vazia, tipo, vocabulário
  (comparação exata, sensível a caixa), faixa `minimo`/`maximo`.
  Espaços nas pontas são ignorados na checagem de tipo/vocabulário.
- `numero` aceita pt-BR (`1.655,35`, `344,65`) e decimal com ponto
  (`1655.35`); com vírgula, ponto é separador de milhar. `inteiro` é
  `-?\d+`. `logico` aceita `true/false/sim/não/nao/1/0` sem caixa.
  `data` é `AAAA-MM-DD` de calendário de verdade (30 de fevereiro não
  passa). `texto` aceita qualquer coisa não vazia.
- Linha com células a mais que o schema: erro por célula excedente.
  Linha curta: célula ausente conta como vazia.
- Erro é `ErroValidacao { linha, coluna, nome_coluna, valor, mensagem }`,
  linha e coluna 1-based contando o cabeçalho, com `Display` no formato
  `L3 C2 (sexo): ...`. Validação devolve **todos** os erros, não para no
  primeiro.
- `Esquema::validar_valor(nome_coluna, valor)` checa um valor avulso
  (linha 0 no erro): é a checagem na digitação da grade.
  `ColunaSchema::valores` é a fonte da lista suspensa.

## CSV limpo e diff

- Abertura detecta o delimitador (`;`, `,` ou tab) pela primeira linha;
  padrão `;`. Aspas RFC 4180 (campo entre aspas, `""` escapa, quebra de
  linha dentro do campo), CRLF e BOM são aceitos. Aspa não fechada é erro.
- Salvar limpo: mesmo delimitador, LF, aspa só onde precisa (delimitador,
  aspa, quebra de linha ou espaço nas pontas no campo), células vazias no
  fim da linha omitidas, linhas vazias no fim do arquivo omitidas, quebra
  de linha final. É o formato que dá diff legível no Git/Mocambo.
- `diferencas()` compara com o conteúdo como aberto, célula a célula
  (vazio e ausente contam igual); `diff_legivel()` rende uma linha por
  célula alterada: `L2 C3: "antes" -> "depois"` (`(vazio)` para vazio).
- `para_planilha(nome)` entrega a tabela como `Planilha` (uma aba, valores
  digitados em pt), para quem quiser fórmula por cima ou salvar XLSX.

## API pública

- `TabelaCsv::abrir_csv_texto/abrir_csv_bytes/abrir_csv(caminho)`,
  `abrir_csv_com_schema(caminho) -> (TabelaCsv, Option<Esquema>)`,
  `caminho_schema(caminho_csv) -> PathBuf`
- `celula/definir_celula` (1-based), `total_linhas/total_colunas`,
  `delimitador`, `linhas`
- `validar(&Esquema) -> Vec<ErroValidacao>`, `salvar_csv_texto`,
  `salvar_csv(caminho)`, `diferencas`, `diff_legivel`, `para_planilha`
- `Esquema::de_toml(texto)`, `de_arquivo(caminho)`, `coluna(nome)`,
  `validar_valor(nome, valor)`; `ColunaSchema`, `TipoColuna`,
  `ErroValidacao`, `DiferencaCsv`
- `Erro` ganha variantes `Csv(String)` e `Schema(String)`

## Fora de escopo

Grade, lista suspensa desenhada e prévia do gerador (Mandu, bloqueado);
validação de dados dentro do XLSX (upstream IronCalc); fórmula em CSV.
