//! `sdk-gen`: transforma o dump do Hogwarts Legacy em tipagens Rust e oferece consultas.
//!
//! ```text
//! cargo sdk-gen                      # gera crates/arcantia-sdk/src/generated.rs
//! cargo sdk-check                    # falha se generated.rs estiver desatualizado
//! cargo sdk-inspect Biped_Player     # classe + herança com offsets
//! cargo run -p arcantia-sdk-gen -- find "Wand" --members
//! ```

mod bindings;
mod generate;
mod inspect;
mod model;
mod naming;
mod parser;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Gerador de tipagens Rust a partir do dump do Hogwarts Legacy"
)]
struct Cli {
    /// Diretório com os headers do dump.
    #[arg(long, global = true, default_value_os_t = repo_path("sdk/headers-1613387"))]
    headers: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Gera o arquivo Rust a partir de `sdk/bindings.toml`.
    Generate {
        #[arg(long, default_value_os_t = repo_path("sdk/bindings.toml"))]
        bindings: PathBuf,
        #[arg(long, default_value_os_t = repo_path("crates/arcantia-sdk/src/generated.rs"))]
        out: PathBuf,
        /// Não escreve; apenas falha se o arquivo estiver desatualizado.
        #[arg(long)]
        check: bool,
    },
    /// Mostra uma classe/struct/enum (por `Pacote.Nome`, nome UE ou nome C++).
    Inspect {
        name: String,
        /// Lista também as funções.
        #[arg(long)]
        functions: bool,
        /// Não mostra a cadeia de herança.
        #[arg(long)]
        own: bool,
    },
    /// Procura declarações por regex (sem diferenciar maiúsculas).
    Find {
        pattern: String,
        /// Procura também em nomes de campos e funções.
        #[arg(long)]
        members: bool,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
}

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let sdk = parser::parse_dir(&cli.headers)?;
    if !sdk.warnings.is_empty() {
        eprintln!(
            "aviso: {} linha(s) do dump não reconhecida(s); primeiras:",
            sdk.warnings.len()
        );
        for w in sdk.warnings.iter().take(5) {
            eprintln!("  {w}");
        }
    }

    match cli.command {
        Cmd::Generate {
            bindings,
            out,
            check,
        } => {
            let bindings = bindings::Bindings::load(&bindings)?;
            let code = generate::generate(&sdk, &bindings)?;
            if check {
                let current = std::fs::read_to_string(&out)
                    .unwrap_or_default()
                    .replace("\r\n", "\n");
                if current != code {
                    bail!(
                        "{} está desatualizado. Rode `cargo sdk-gen`.",
                        out.display()
                    );
                }
                eprintln!("ok: {} está atualizado", out.display());
            } else {
                std::fs::write(&out, &code)
                    .with_context(|| format!("falha ao escrever {}", out.display()))?;
                eprintln!(
                    "gerado {} ({} classes/structs, {} enums disponíveis no dump; {} linhas)",
                    out.display(),
                    sdk.decls.len(),
                    sdk.enums.len(),
                    code.lines().count()
                );
            }
        }
        Cmd::Inspect {
            name,
            functions,
            own,
        } => {
            print!("{}", inspect::inspect(&sdk, &name, functions, own)?);
        }
        Cmd::Find {
            pattern,
            members,
            limit,
        } => {
            print!("{}", inspect::find(&sdk, &pattern, members, limit)?);
        }
    }
    Ok(())
}
