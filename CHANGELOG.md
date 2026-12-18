# Changelog

## 0.1.0-dev.4 — 2026-12-18

- Adequação da anatomia GOST (joaju-planilhas#11): `.gost/` adotado
  pelo rito (profile.toml SSOT Lilya 2.4.0, GOST.md, rules.toml,
  metadata.json, delivery.toml) e GOSTVER legado aposentado; `site/`
  criado no padrão da casa com banner institucional; specs de marco
  migradas de `docs/specs/` para `docs/dev/` com conteúdo preservado
  (GOSPLAN-005) e referências internas atualizadas. Sem mudança de
  comportamento da crate; `cccp check --strict` limpo (35/35).

## 0.1.0-dev.3 — 2026-12-12

- Render HTML estático e CLI (joaju-planilhas#6, para o fuxico#67):
  `renderizar_html` com abas visíveis, valores calculados formatados
  pt-BR agrupados, escape de todo conteúdo e limites de
  linhas/colunas com aviso de truncamento; binário
  `joaju-planilhas render` lê XLSX do stdin/arquivo e escreve o
  fragmento HTML, para a borda do Fuxico exibir planilha
  compartilhada sem baixar.

## 0.1.0-dev.2 — 2026-12-12

- CSV com schema sidecar (joaju#98): abrir CSV (delimitador detectado),
  `nome.schema.toml` opcional com colunas/tipos/vocabulário, validação
  com erros localizados por célula, checagem de valor avulso para a
  grade, salvar CSV limpo com diff legível e conversão para `Planilha`.
  Validação de dados no XLSX segue limitação aceita do IronCalc.
- Migração do Google Sheets (joaju#99): nome de aba inválido no Excel
  convertido (`12/26` → `12-26`, com mapa), referências ao nome velho
  reescritas, ranges abertos (`B2:B`) e além dos dados limitados ao
  tamanho real da aba, conferência de valores calculados contra
  esperados e abertura sem avaliar para não travar em range gigante.

## 0.1.0-dev.1 — 2026-12-12

- Marco 1 da SPEC-002: crate mínima sobre IronCalc 0.9.1-pt.1 do
  registro local `lumen` — abrir XLSX (bytes e caminho), ler células,
  valores calculados e exibição pt com agrupamento, editar com
  recálculo, múltiplas abas, desfazer/refazer e salvar XLSX.
