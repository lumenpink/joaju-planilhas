# Render HTML estático e CLI para a borda

- Status: implementada nesta entrega (ticket #6, guarda-chuva
  lumen/fuxico#67)
- Data: 2026-12-12
- Origem: DISC-003 item 4 e decisão da Lumen de 2026-12-12 — planilha
  compartilhada com render na borda e download, como os Markdown.
- Documento vivo migrado de `docs/specs/SPEC-004-render-html-cli.md`
  no ticket #11 (GOSPLAN-005); conteúdo preservado.

## Por que CLI, e não o serviço Joaju

Verificado no código em 2026-12-12: o Fuxico renderiza diagramas
Joaju por HTTP (`FUXICO_JOAJU_URL`, padrão `http://joaju:3000`,
`POST /render` com JSON `code`+`engine` devolvendo SVG/HTML;
`POST /compile` para PDF). O Joaju (`lumen/joaju`) ainda não tem
engine de planilhas (`src/engine/` não tem `planilhas.rs`) nem rota
que receba XLSX binário. Inventar essa rota no serviço está fora do
escopo do fuxico#67.

O caminho mínimo sem infra nova é um binário pequeno nesta crate,
chamado pelo Fuxico como processo externo — mesmo espírito de
"renderização fora do PHP", com fallback para a página de
pré-download quando o binário não está instalado ou falha, igual ao
diagrama que degrada quando o serviço Joaju não responde. Quando o
Joaju ganhar a engine de planilhas (SPEC-002 seção 7), a borda pode
trocar o processo pelo serviço sem mudar a página.

## Contrato

Biblioteca: `renderizar_html(&Planilha, &LimitesRender) -> String`
devolve um **fragmento** HTML (sem `<html>`/`<head>`), uma
`<section class="planilha-aba">` por aba visível, com
`<h2>` do nome da aba e `<table class="planilha-tabela">`.

CLI:

```text
joaju-planilhas render [--max-linhas N] [--max-colunas N] [arquivo.xlsx|-]
```

- Sem arquivo, ou com `-`, lê os bytes do XLSX da entrada padrão.
  É o modo que a borda usa: bytes por stdin, sem arquivo temporário
  nem caminho vindo de fora.
- Fragmento HTML na saída padrão; erro na saída de erro e código de
  saída não-zero (uso errado: 2; arquivo inválido/ilegível: 1).
- `--versao`/`--ajuda` respondem sem ler entrada.

## Regras de exibição e segurança

Planilha compartilhada é conteúdo de terceiro:

- **Escape HTML de tudo**: texto de célula, nome de aba e qualquer
  valor formatado passam por escape (`& < > " '`). Nenhum HTML da
  planilha vira marcação na página.
- **Valor calculado, formatado pt-BR agrupado** (`valor_formatado`):
  fórmula aparece pelo resultado (`2.500,00`), nunca pela fórmula, e
  nada é executado além do cálculo do próprio IronCalc ao abrir.
- **Limites com aviso**: por padrão no máximo 500 linhas e 50
  colunas por aba (configuráveis no CLI). Passando do limite, o
  fragmento traz `<p class="planilha-truncada">` dizendo quantas
  linhas/colunas ficaram de fora e que o download tem o arquivo
  inteiro. A varredura para no limite: aba gigante não vira página
  gigante.
- **Aba oculta não aparece** (`estado != "visible"` é pulada); aba
  visível vazia aparece com aviso de aba vazia.
- A primeira linha ocupada não é promovida a cabeçalho: planilha não
  declara cabeçalho, inventar um mudaria o dado. Célula numérica
  ganha `class="planilha-numero"` para alinhamento na página.

## Publicação

Versão `0.1.0-dev.3` somente no registro local da Gambi, nunca no
crates.io oficial, e binário Linux x86_64 como artefato de release
na Gambi para a imagem/host do Fuxico instalar no `PATH`
(`FUXICO_PLANILHA_BIN` aponta para ele quando fora do `PATH`).
