# CI e espelho no GitHub

Contrato permanente de como a CI do joaju-planilhas se divide entre
as duas forjas. Parte da migração de CI externa (onda 2, ticket #9),
no desenho fechado da fábrica: checks fora de casa, publicação em
casa.

## Canônica

A forja canônica é a Gambi (`gambi.2lp.in/lumen/joaju-planilhas`):
tickets, PRs, ciclo cccp e releases nascem e fecham lá. O GitHub
(`github.com/lumenpink/joaju-planilhas`) é espelho público (vitrine)
e runner externo de checks, alimentado por push mirror da Gambi
(conferido sincronizado na main `65f643c` em 2026-12-18, depois do
cadastro do PAT nos campos de autorização do espelho — ticket #8).

Issues e PRs vivem na Gambi; merge é ato exclusivo da forja.

## Workflows

- `.forgejo/workflows/ci.yml` — workflow canônico da Gambi, com
  dois jobs:
  - `check-and-test` — checks: configuração do registro `lumen`
    (com token), `cargo fmt --check`,
    `cargo clippy --all-targets -- -D warnings`, `cargo test`,
    `bash tests/audit_gitops_cascade.sh` e `cccp check --strict`,
    no contêiner `gost-ci-cross`.
  - `publish-and-cascade` — publish exclusivo de casa: `cargo
    publish` da crate no registro `lumen` e notificação da cascata
    pro Kombinat, com credencial interna da fábrica. Só roda em
    push pra main ou tag `v*`.
- `.github/workflows/ci.yml` — espelho de checks pro GitHub Actions.
  Contém **somente** os passos de verificação do job
  `check-and-test` do canônico, na mesma ordem e com os mesmos
  comandos, rodando no contêiner
  `ghcr.io/lumenpink/gost-ci-cross:latest` (a mesma imagem
  hermética, publicada no GHCR pela família gost-ci), sem segredos
  e sem nenhum passo de publicação. O job tem a guarda
  `if: github.server_url == 'https://github.com'`: se a Forgejo ler
  este arquivo pelo fallback, o job é pulado sem custo. Logo após
  o checkout, o passo
  `git config --global --add safe.directory "$GITHUB_WORKSPACE"`
  registra o workspace pro git do contêiner (sem isso ele recusa o
  diretório por *dubious ownership* nos passos que usam git, como
  o `cccp check`).

A imagem dos dois jobs do workflow canônico também passa a ser
lida do GHCR (`ghcr.io/lumenpink/gost-ci-cross:latest`, mesma tag
`latest`): o host muda, a imagem é a mesma, e o publish continua
em casa.

O Actions do espelho está habilitado no GitHub (conferido em
2026-12-18: `enabled: true`).

## Dependências e registro

As dependências `ironcalc` e `ironcalc_base` vêm do registro
interno `lumen` da Gambi. Por isso o passo de configuração do
registro do job canônico é espelhado — **sem token** (a leitura do
registro é pública) — e grava a configuração em **dois** lugares,
`$HOME/.cargo/config.toml` e `$CARGO_HOME/config.toml`: em job de
contêiner no GitHub, o `HOME` é temporário e a imagem fixa
`CARGO_HOME` em outro caminho; gravar só no `$HOME` faz o cargo
não ler a configuração (lição do quati#26).

Nem o canônico nem o espelho trazem o par `no_proxy`/`NO_PROXY`
em `env`: no GitHub, as duas chaves juntas no mesmo mapa `env`
invalidam o workflow inteiro (o compilador de workflows trata
chaves de `env` sem distinguir caixa).

## Regra de sincronia

Quem muda os passos de verificação muda os dois arquivos no mesmo
ciclo, mantendo comandos e ordem idênticos. Os passos de publish
(`publish-and-cascade`: publish da crate e cascata Kombinat)
existem só no workflow canônico. O teste de contrato
`tests/github_workflow_test.rs` trava essa equivalência.
