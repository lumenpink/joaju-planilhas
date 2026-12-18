//! CLI mínimo da engine de planilhas (docs/dev/render-html-e-cli.md): render estático
//! para a borda do Fuxico (fuxico#67).
//!
//! `joaju-planilhas render [--max-linhas N] [--max-colunas N] [arquivo.xlsx|-]`
//! lê XLSX do arquivo ou da entrada padrão e escreve o fragmento
//! HTML na saída padrão. Erro vai para a saída de erro com código
//! não-zero; nada parcial sai no stdout.

use std::io::{Read, Write};
use std::process::ExitCode;

use joaju_planilhas::{renderizar_html, LimitesRender, Planilha};

const USO: &str = "uso: joaju-planilhas render [--max-linhas N] [--max-colunas N] [arquivo.xlsx|-]\n     joaju-planilhas --versao | --ajuda\n";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match executar(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err((codigo, mensagem)) => {
            eprint!("{mensagem}");
            ExitCode::from(codigo)
        }
    }
}

fn executar(args: &[String]) -> Result<(), (u8, String)> {
    match args.first().map(String::as_str) {
        Some("--versao" | "-V" | "versao") => {
            println!("joaju-planilhas {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--ajuda" | "-h" | "ajuda") => {
            print!("{USO}");
            Ok(())
        }
        Some("render") => render(&args[1..]),
        _ => Err((2, USO.to_string())),
    }
}

fn render(args: &[String]) -> Result<(), (u8, String)> {
    let mut limites = LimitesRender::default();
    let mut arquivo: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--max-linhas" | "--max-colunas" => {
                let nome = args[i].clone();
                let valor = args
                    .get(i + 1)
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|v| *v > 0)
                    .ok_or_else(|| (2, format!("{nome} exige número positivo\n{USO}")))?;
                if nome == "--max-linhas" {
                    limites.max_linhas = valor;
                } else {
                    limites.max_colunas = valor;
                }
                i += 2;
            }
            outro if arquivo.is_none() => {
                arquivo = Some(outro.to_string());
                i += 1;
            }
            _ => return Err((2, USO.to_string())),
        }
    }

    let bytes = match arquivo.as_deref() {
        None | Some("-") => {
            let mut buf = Vec::new();
            std::io::stdin()
                .read_to_end(&mut buf)
                .map_err(|e| (1, format!("erro lendo a entrada padrão: {e}\n")))?;
            buf
        }
        Some(caminho) => {
            std::fs::read(caminho).map_err(|e| (1, format!("erro lendo {caminho}: {e}\n")))?
        }
    };

    let planilha = Planilha::abrir_xlsx_bytes(&bytes, "planilha")
        .map_err(|e| (1, format!("não consegui abrir a planilha: {e}\n")))?;
    let html = renderizar_html(&planilha, &limites);
    std::io::stdout()
        .write_all(html.as_bytes())
        .map_err(|e| (1, format!("erro escrevendo a saída: {e}\n")))?;
    Ok(())
}
