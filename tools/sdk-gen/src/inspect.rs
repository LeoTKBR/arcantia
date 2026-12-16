//! Comandos de consulta para humanos e agentes: `inspect` e `find`.

use std::fmt::Write as _;

use anyhow::{Result, bail};
use regex::RegexBuilder;

use crate::model::{Decl, Sdk};

/// Mostra uma classe/struct com toda a cadeia de herança (offsets absolutos).
pub fn inspect(sdk: &Sdk, query: &str, functions: bool, only_own: bool) -> Result<String> {
    let found = sdk.find(query);
    let decl = match found.as_slice() {
        [] => {
            if let Some(e) = sdk
                .enums
                .values()
                .find(|e| e.name.eq_ignore_ascii_case(query))
            {
                let mut out = format!(
                    "{} {} ({}) — {}\n",
                    e.label,
                    e.full_name(),
                    e.underlying,
                    e.file
                );
                for (name, value) in &e.variants {
                    writeln!(out, "  {name} = {value}")?;
                }
                return Ok(out);
            }
            bail!("nada encontrado para {query:?}. Tente `find {query}`.")
        }
        [one] => *one,
        many => {
            let names: Vec<String> = many.iter().map(|d| d.full_name()).collect();
            bail!("nome ambíguo; use Pacote.Nome: {}", names.join(", "))
        }
    };

    let chain = if only_own {
        vec![decl]
    } else {
        sdk.chain(decl)
    };
    let mut out = String::new();
    for d in chain {
        writeln!(
            out,
            "== {} {} ({}) size=0x{:x} inherited=0x{:x} — {}",
            d.label,
            d.full_name(),
            d.cpp_name,
            d.size,
            d.inherited,
            d.file
        )?;
        for f in d.fields.iter().filter(|f| !f.is_pad) {
            let bits = f
                .bits
                .map(|(b, w)| format!(" bit {b}..{}", b + w))
                .unwrap_or_default();
            writeln!(
                out,
                "  0x{:04x} [0x{:02x}{bits}] {} {}",
                f.offset, f.size, f.ty, f.name
            )?;
        }
        if functions {
            for func in &d.functions {
                let kind = if func.is_delegate { "delegate" } else { "fn" };
                writeln!(
                    out,
                    "  {kind} {} — {} ({})",
                    func.signature, func.full_name, func.flags
                )?;
            }
        } else if !d.functions.is_empty() {
            writeln!(out, "  ({} funções; use --functions)", d.functions.len())?;
        }
    }
    Ok(out)
}

/// Lista declarações (e opcionalmente campos/funções) cujo nome casa com a regex.
pub fn find(sdk: &Sdk, pattern: &str, members: bool, limit: usize) -> Result<String> {
    let re = RegexBuilder::new(pattern).case_insensitive(true).build()?;
    let mut out = String::new();
    let mut count = 0usize;
    let mut push = |line: String, out: &mut String| -> bool {
        count += 1;
        if count <= limit {
            out.push_str(&line);
            out.push('\n');
        }
        count < limit
    };

    for d in sdk.decls.values() {
        if (re.is_match(&d.full_name()) || re.is_match(&d.cpp_name))
            && !push(
                format!("{} {} ({})", d.label, d.full_name(), d.cpp_name),
                &mut out,
            )
        {
            break;
        }
        if members && !search_members(d, &re, &mut |l| push(l, &mut out)) {
            break;
        }
    }
    for e in sdk.enums.values() {
        if re.is_match(&e.full_name()) && !push(format!("{} {}", e.label, e.full_name()), &mut out)
        {
            break;
        }
    }
    if count > limit {
        writeln!(out, "... (limite de {limit} resultados; use --limit)")?;
    }
    if out.is_empty() {
        out.push_str("nenhum resultado\n");
    }
    Ok(out)
}

fn search_members(d: &Decl, re: &regex::Regex, push: &mut dyn FnMut(String) -> bool) -> bool {
    for f in d
        .fields
        .iter()
        .filter(|f| !f.is_pad && re.is_match(&f.name))
    {
        if !push(format!(
            "  {}::{} @0x{:x} : {}",
            d.full_name(),
            f.name,
            f.offset,
            f.ty
        )) {
            return false;
        }
    }
    for func in d.functions.iter().filter(|f| re.is_match(&f.name)) {
        if !push(format!("  {} — {}", func.full_name, func.signature)) {
            return false;
        }
    }
    true
}
