# Organização da documentação e anatomia do repo

Documento vivo. Registra as decisões do ticket #11 (adequação da
anatomia GOST) e passa a ser a referência permanente de onde mora
cada coisa neste repositório.

## Anatomia da raiz

- `.gost/profile.toml` é a fonte única (SSOT) do perfil normativo
  (Lilya, sobre Kollontai/GOST); `.gost/GOST.md` e
  `.gost/rules.toml` são gerados pelo rito (`cccp profile assemble`)
  e `.gost/metadata.json` é o manifesto canônico do Gossnab.
- `site/` é a vitrine estática do produto (GOSPLAN-007), com
  `_headers` de segurança; nenhum conteúdo de documentação é
  duplicado dentro de `site/` — a SSOT da documentação é `docs/`.
- O `GOSTVER` legado (declaração GOST 2.0.0) é aposentado pelo
  `cccp profile setup`, que migra o repo para a anatomia `.gost/`.

## Topologia da documentação

- `docs/dev/` — contratos e decisões de desenvolvimento desta crate
  (documentação viva, atualizada junto com o código).
- `docs/user/` — documentação de uso, sem jargão, quando houver.
- Spec por ticket em arquivo próprio é proibida (GOSPLAN-005):
  especificação vive nesta documentação permanente; o contexto de
  um ticket vai no corpo do commit da fase 3 e em comentário no
  próprio ticket.

## Migração das specs (ticket #11)

As quatro specs de marco, já implementadas e até aqui arquivadas em
`docs/specs/`, são documentos permanentes (contratos e decisões da
crate), não specs efêmeras de ticket. Elas migram para `docs/dev/`
com o conteúdo preservado, e `docs/specs/` deixa de existir:

| Antes (`docs/specs/`) | Depois (`docs/dev/`) |
| --- | --- |
| `SPEC-001-marco1-crate-minima.md` | `marco1-crate-minima-xlsx.md` |
| `SPEC-002-csv-schema-sidecar.md` | `csv-schema-sidecar.md` |
| `SPEC-003-migracao-sheets.md` | `migracao-google-sheets.md` |
| `SPEC-004-render-html-cli.md` | `render-html-e-cli.md` |

Referências internas no README e nos comentários de código passam a
apontar para os novos caminhos. Referências às specs do ecossistema
Tulipa (SPEC-002/ADR-005/DISC-003, que moram fora deste repo) não
mudam.

## Estado após a migração (ticket #11)

- `cccp check --strict`: 35/35 regras conformes, 0 warnings,
  0 falhas (antes: 4 falhas de anatomia e 2 warnings).
- Higiene (fase 8): `cargo fmt --check` e
  `cargo clippy --all-targets -- -D warnings` limpos.
- Mutação do diff (fase 7): `cargo mutants --in-diff` sobre o diff
  da branch não gerou mutantes — as únicas alterações em `src/` são
  comentários de documentação; nenhum mutante sobrevivente.
