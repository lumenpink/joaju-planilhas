# Migração do Google Sheets (marco 4, parte da crate)

- Status: implementada nesta entrega (ticket #4, guarda-chuva lumen/joaju#99)
- Data: 2026-12-12
- Origem: SPEC-002 seção 6 e DISC-003 do ecossistema de arquivos Tulipa
- Documento vivo migrado de `docs/specs/SPEC-003-migracao-sheets.md`
  no ticket #11 (GOSPLAN-005); conteúdo preservado.

## Objetivo

Conversor mecânico aprendido no protótipo da Las Cuentas (202 de 217
fórmulas idênticas ao centavo; divergências eram artefato da conversão
manual): exportar do Sheets como XLSX — a conversão de locale vem
pronta, não reconstruir célula a célula — e então, na crate, converter
nomes de aba, limitar ranges e conferir valores calculados contra os
esperados antes de dar a migração por feita.

## Regras de conversão

### Nome de aba

Nome de aba com barra (`12/26`) é inválido no Excel. Regra
(`nome_aba_excel`): cada caractere proibido no Excel (`\ / ? * [ ] :`)
vira `-` (`12/26` → `12-26`); espaços e apóstrofos nas pontas são
removidos; nome vazio vira `aba`; teto de 31 caracteres do Excel.
Colisão depois da conversão (duas abas virando o mesmo nome, comparação
sem caixa como no Excel) ganha sufixo `-2`, `-3`… O relatório registra
o mapa de nomes renomeados.

Referências em fórmula a nome que só existe na forma pré-conversão
(`'12/26'!B2`) são reescritas para a aba convertida (`'12-26'!B2`),
mesmo quando o XLSX exportado já traz a aba convertida e só a fórmula
guardou o nome velho.

### Ranges abertos e ranges além dos dados

Range aberto estilo Sheets (`B2:B`) não existe no IronCalc: a fórmula
fica guardada e o valor calculado é `#VALUE!` (verificado na
0.9.1-pt.1). Range fechado gigante é a outra armadilha: no protótipo,
`B2:B100000` travou a avaliação por mais de 49 min e `B2:B1000`
avaliou em 0,03 s. Regra: **o limite sai do tamanho real da aba, nunca
de um número gigante fixo**.

- `B2:B` → `B2:B<última linha ocupada da aba alvo>` (nunca antes da
  linha inicial do range).
- `B:B` → `B1:B<última linha ocupada>`.
- `2:2` → `A2:<última coluna ocupada>2`.
- Range fechado que passa do tamanho real (`B2:B100000` numa aba de
  4 linhas) é cortado no tamanho real, na linha e na coluna. O valor
  calculado não muda — células além dos dados são vazias — e cada
  corte entra no relatório, então nada é silencioso. Quem contava com
  o range largo para dados futuros vê a reescrita no relatório e
  decide.
- "Tamanho real" é a última linha/coluna ocupada da aba alvo
  (dimensão), contando fórmulas — menos a própria célula da fórmula
  quando ela cairia dentro do range cortado: total em `B10` com
  `=SUM(B2:B)` vira `=SUM(B2:B9)`, nunca referência circular.
- Texto entre aspas dentro da fórmula não é tocado (`"B2:B"` continua
  texto). `$` de coluna/linha é preservado.
- Range para aba inexistente (nem na forma convertida) fica como está:
  o erro calculado (`#ERROR!`/`#REF!`) é o diagnóstico, não cabe à migração inventar aba.

### Conferência de valores

`conferir_valores(&[ValorEsperado])` compara o valor calculado com o
esperado vindo do Sheets: número com tolerância (padrão meio centavo,
0,005 — a conferência "ao centavo" do protótipo), texto e lógico
exatos, vazia com vazia. Devolve total, idênticos e divergências
localizadas (aba, linha, coluna, esperado, obtido). É o passo que
separa "converteu" de "migrou".

### Não avaliar antes de migrar

Abrir XLSX avalia (marco 1). Num arquivo com `B2:B100000` isso é o
travamento de 49 min **antes** de a migração poder cortar o range. Por
isso `migrar_sheets_xlsx_bytes(bytes, nome, esperados)` abre sem
avaliar, migra, avalia e confere; `abrir_xlsx_bytes_sem_avaliar` é a
peça pública por baixo dela, documentada como caminho de migração.

## API pública

- `Planilha::migrar_sheets() -> RelatorioMigracao` (sobre planilha já
  aberta; reavalia no fim)
- `Planilha::migrar_sheets_xlsx_bytes(bytes, nome, esperados)
  -> (Planilha, RelatorioMigracao)` (abre sem avaliar, migra, confere)
- `Planilha::abrir_xlsx_bytes_sem_avaliar(bytes, nome)`
- `Planilha::conferir_valores(&[ValorEsperado]) -> RelatorioConferencia`
- `nome_aba_excel(nome) -> String`
- `ValorEsperado::numero/texto/celula(aba, "C5", valor)`,
  `RelatorioMigracao { abas_renomeadas, formulas_reescritas, conferencia }`,
  `ReescritaFormula { aba, celula, antes, depois }`,
  `RelatorioConferencia { total, identicos, divergencias }`, `Divergencia`

## Testes

Fixture anonimizada gerada em teste reproduzindo as duas armadilhas:
aba `12-26` (forma convertida) com fórmula referenciando `'12/26'!B2:B`
(range aberto + nome com barra) e `=SUM(B2:B)` na própria aba, range
fechado além dos dados, texto entre aspas intocado e conferência com
divergência proposital. O corte de `B2:B100000` é testado na função de
reescrita pura, sem avaliar o range gigante — avaliar é justamente o
travamento que a migração evita.

## Fora de escopo

Baixar do Sheets (exportação é manual/API do Google, fora da crate);
migrar a Las Cuentas de verdade (prova com dado real é decisão e
execução com a Lumen, não fixture); funções que o IronCalc não tem.
