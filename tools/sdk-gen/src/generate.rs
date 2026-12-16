//! Geração de `crates/hlmp-sdk/src/generated.rs`.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::bindings::Bindings;
use crate::model::{Decl, DeclKind, EnumDecl, Field, Sdk};
use crate::naming::{Unique, const_case, snake_case, type_name};

/// Nome do módulo Rust de um pacote UE (`CoreUObject` → `coreuobject`).
pub fn package_module(package: &str) -> String {
    let s: String = package
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{s}")
    } else {
        s
    }
}

struct Selection<'a> {
    decls: Vec<&'a Decl>,
    enums: Vec<&'a EnumDecl>,
    /// Nome C++ da struct → nome do tipo Rust, para structs emitidas como `repr(C)`.
    pod: HashMap<String, String>,
    /// Nome C++ do enum → caminho Rust (`pacote::EFoo`).
    enum_paths: HashMap<String, String>,
}

pub fn generate(sdk: &Sdk, bindings: &Bindings) -> Result<String> {
    let selection = select(sdk, bindings)?;
    let raw = emit(sdk, &selection)?;
    rustfmt(&raw)
}

fn select<'a>(sdk: &'a Sdk, bindings: &Bindings) -> Result<Selection<'a>> {
    let mut missing = Vec::new();
    let mut decls = Vec::new();
    for (wanted, kind) in bindings
        .classes
        .iter()
        .map(|c| (c, DeclKind::Class))
        .chain(bindings.structs.iter().map(|s| (s, DeclKind::Struct)))
    {
        match sdk.decls.get(wanted) {
            Some(d) if d.kind == kind => decls.push(d),
            Some(d) => missing.push(format!("{wanted} (é {}, não {kind:?})", d.label)),
            None => missing.push(wanted.clone()),
        }
    }
    let mut enums = Vec::new();
    for wanted in &bindings.enums {
        match sdk.enums.get(wanted) {
            Some(e) => enums.push(e),
            None => missing.push(wanted.clone()),
        }
    }
    if !missing.is_empty() {
        bail!(
            "declarações de sdk/bindings.toml não encontradas nos headers:\n  - {}\n\
             Dica: use `cargo sdk-inspect <Nome>` para achar o nome `Pacote.Nome` correto.",
            missing.join("\n  - ")
        );
    }
    decls.sort_by_key(|d| d.full_name());
    decls.dedup_by_key(|d| d.full_name());
    enums.sort_by_key(|e| e.full_name());
    enums.dedup_by_key(|e| e.full_name());

    let enum_paths = enums
        .iter()
        .map(|e| {
            (
                e.name.clone(),
                format!("{}::{}", package_module(&e.package), type_name(&e.name)),
            )
        })
        .collect();

    // Ponto fixo: uma struct é POD se todos os campos forem primitivos, enums selecionados
    // ou outras structs POD selecionadas.
    let mut selection = Selection {
        decls,
        enums,
        pod: HashMap::new(),
        enum_paths,
    };
    loop {
        let mut changed = false;
        for d in selection
            .decls
            .iter()
            .filter(|d| d.kind == DeclKind::Struct)
        {
            if selection.pod.contains_key(&d.cpp_name) || d.parent_cpp.is_some() {
                continue;
            }
            let all_pod = !d.fields.is_empty()
                && d.fields
                    .iter()
                    .all(|f| f.is_pad || pod_type(f, &selection).is_some());
            if all_pod {
                let path = format!("{}::{}", package_module(&d.package), type_name(&d.cpp_name));
                selection.pod.insert(d.cpp_name.clone(), path);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Ok(selection)
}

/// Tipo Rust de um campo, se for representável com segurança em uma struct `repr(C)`.
fn pod_type(field: &Field, selection: &Selection<'_>) -> Option<String> {
    if field.bits.is_some() {
        return None;
    }
    let base = match field.ty.as_str() {
        "float" => "f32".to_owned(),
        "double" => "f64".to_owned(),
        "int8_t" => "i8".to_owned(),
        "char" | "uint8_t" => "u8".to_owned(),
        // `bool` lido da memória do jogo com valor fora de 0/1 seria UB em Rust: usamos `u8`.
        "bool" => "u8".to_owned(),
        "int16_t" => "i16".to_owned(),
        "uint16_t" => "u16".to_owned(),
        "int32_t" => "i32".to_owned(),
        "uint32_t" => "u32".to_owned(),
        "int64_t" => "i64".to_owned(),
        "uint64_t" => "u64".to_owned(),
        other => {
            if let Some(name) = other.strip_prefix("struct ") {
                format!("crate::generated::{}", selection.pod.get(name)?)
            } else {
                let name = other.strip_prefix("enum class ")?;
                format!("crate::generated::{}", selection.enum_paths.get(name)?)
            }
        }
    };
    Some(match field.array_len {
        Some(n) => format!("[{base}; {n}]"),
        None => base,
    })
}

fn emit(sdk: &Sdk, sel: &Selection<'_>) -> Result<String> {
    let mut by_package: BTreeMap<&str, (Vec<&Decl>, Vec<&EnumDecl>)> = BTreeMap::new();
    for d in &sel.decls {
        by_package.entry(&d.package).or_default().0.push(d);
    }
    for e in &sel.enums {
        by_package.entry(&e.package).or_default().1.push(e);
    }

    let mut out = String::new();
    out.push_str(
        "// @generated por `cargo sdk-gen` a partir de `sdk/headers` + `sdk/bindings.toml`.\n\
         // NÃO EDITE À MÃO: altere `sdk/bindings.toml` (ou o gerador) e rode `cargo sdk-gen`.\n\n\
         #![allow(non_upper_case_globals, non_snake_case, non_camel_case_types, dead_code)]\n\
         #![allow(clippy::all, clippy::pedantic, missing_debug_implementations)]\n\n",
    );

    for (package, (decls, enums)) in &by_package {
        writeln!(out, "/// Pacote UE `{package}`.")?;
        writeln!(out, "pub mod {} {{", package_module(package))?;
        for e in enums {
            emit_enum(&mut out, e)?;
        }
        let mut modules = Unique::default();
        for d in decls {
            if let Some(path) = sel.pod.get(&d.cpp_name) {
                let type_ident = path.rsplit("::").next().unwrap_or(path);
                emit_pod_struct(&mut out, d, type_ident, sel)?;
            }
            let module = modules.get(snake_case(&d.name));
            emit_decl_module(&mut out, sdk, d, &module)?;
        }
        out.push_str("}\n\n");
    }

    // Reexporta os tipos POD e enums em `types` para acesso curto.
    out.push_str("/// Atalhos para os tipos `repr(C)` e enums gerados.\npub mod types {\n");
    let mut reexports: Vec<&String> = sel.pod.values().chain(sel.enum_paths.values()).collect();
    reexports.sort();
    for path in reexports {
        writeln!(out, "    pub use super::{path};")?;
    }
    out.push_str("}\n");
    Ok(out)
}

fn emit_enum(out: &mut String, e: &EnumDecl) -> Result<()> {
    let repr = match e.underlying.as_str() {
        "uint8" => "u8",
        "int32" => "i32",
        other => bail!(
            "tipo base de enum não suportado: {other} ({})",
            e.full_name()
        ),
    };
    let name = type_name(&e.name);
    writeln!(
        out,
        "/// `{} {}` (`{}`).",
        e.label,
        e.full_name(),
        e.underlying
    )?;
    writeln!(out, "///")?;
    writeln!(
        out,
        "/// Newtype em vez de `enum` Rust: valores desconhecidos lidos da memória não causam UB."
    )?;
    writeln!(out, "#[repr(transparent)]")?;
    writeln!(out, "#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]")?;
    writeln!(out, "pub struct {name}(pub {repr});")?;
    writeln!(out, "impl {name} {{")?;
    let mut unique = Unique::default();
    let mut names = Vec::new();
    for (variant, value) in &e.variants {
        let ident = unique.get(type_name(variant));
        writeln!(out, "pub const {ident}: Self = Self({value});")?;
        names.push((ident, *value));
    }
    writeln!(out, "/// Nome da variante, se conhecido.")?;
    writeln!(
        out,
        "pub const fn name(self) -> Option<&'static str> {{ match self.0 {{"
    )?;
    let mut seen = std::collections::HashSet::new();
    for (ident, value) in &names {
        if seen.insert(*value) {
            writeln!(out, "{value} => Some({ident:?}),")?;
        }
    }
    writeln!(out, "_ => None }} }}\n}}")?;
    writeln!(
        out,
        "impl core::fmt::Debug for {name} {{ fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {{ \
         match self.name() {{ Some(n) => write!(f, \"{name}::{{n}}\"), None => write!(f, \"{name}({{}})\", self.0) }} }} }}\n"
    )?;
    Ok(())
}

fn emit_pod_struct(out: &mut String, d: &Decl, ident: &str, sel: &Selection<'_>) -> Result<()> {
    writeln!(
        out,
        "/// `{} {}` — layout `repr(C)` de `0x{:x}` bytes.",
        d.label,
        d.full_name(),
        d.size
    )?;
    writeln!(out, "#[repr(C)]")?;
    writeln!(out, "#[derive(Debug, Clone, Copy, Default, PartialEq)]")?;
    writeln!(out, "pub struct {ident} {{")?;
    let mut unique = Unique::default();
    let mut asserts = Vec::new();
    let mut end = 0usize;
    for f in &d.fields {
        if f.offset > end {
            writeln!(out, "pub _pad_0x{end:x}: [u8; 0x{:x}],", f.offset - end)?;
        }
        let ty = if f.is_pad {
            format!("[u8; 0x{:x}]", f.size)
        } else {
            pod_type(f, sel).context("campo POD sem tipo")?
        };
        let field_ident = if f.is_pad {
            format!("_pad_0x{:x}", f.offset)
        } else {
            unique.get(snake_case(&f.name))
        };
        if !f.is_pad {
            writeln!(out, "/// `{} {}` @ `0x{:x}`", f.ty, f.name, f.offset)?;
            asserts.push(format!(
                "assert!(core::mem::offset_of!({ident}, {field_ident}) == 0x{:x});",
                f.offset
            ));
        }
        writeln!(out, "pub {field_ident}: {ty},")?;
        end = f.offset + f.size;
    }
    if d.size > end {
        writeln!(out, "pub _pad_0x{end:x}: [u8; 0x{:x}],", d.size - end)?;
    }
    writeln!(out, "}}")?;
    writeln!(out, "const _: () = {{")?;
    writeln!(
        out,
        "assert!(core::mem::size_of::<{ident}>() == 0x{:x});",
        d.size
    )?;
    for a in asserts {
        writeln!(out, "{a}")?;
    }
    writeln!(out, "}};\n")?;
    Ok(())
}

fn emit_decl_module(out: &mut String, sdk: &Sdk, d: &Decl, module: &str) -> Result<()> {
    let parent = sdk.parent(d).map(Decl::full_name);
    writeln!(
        out,
        "/// `{} {}` (`{}`) — tamanho `0x{:x}`{}.",
        d.label,
        d.full_name(),
        d.cpp_name,
        d.size,
        parent
            .as_ref()
            .map(|p| format!(", herda de `{p}`"))
            .unwrap_or_default()
    )?;
    writeln!(out, "///\n/// Origem: `sdk/headers/{}`.", d.file)?;
    writeln!(out, "pub mod {module} {{")?;
    writeln!(out, "pub const PACKAGE: &str = {:?};", d.package)?;
    writeln!(out, "pub const NAME: &str = {:?};", d.name)?;
    writeln!(out, "pub const FULL_NAME: &str = {:?};", d.full_name())?;
    writeln!(out, "pub const CPP_NAME: &str = {:?};", d.cpp_name)?;
    match d.object_path() {
        Some(p) => writeln!(out, "pub const OBJECT_PATH: Option<&str> = Some({p:?});")?,
        None => writeln!(out, "pub const OBJECT_PATH: Option<&str> = None;")?,
    }
    writeln!(out, "pub const SIZE: usize = 0x{:x};", d.size)?;
    match &parent {
        Some(p) => writeln!(out, "pub const SUPER: Option<&str> = Some({p:?});")?,
        None => writeln!(out, "pub const SUPER: Option<&str> = None;")?,
    }

    let fields: Vec<&Field> = d.fields.iter().filter(|f| !f.is_pad).collect();
    if !fields.is_empty() {
        writeln!(
            out,
            "/// Offsets dos campos próprios (não inclui os herdados: veja `SUPER`)."
        )?;
        writeln!(out, "pub mod offsets {{")?;
        let mut unique = Unique::default();
        for f in fields {
            let ident = unique.get(const_case(&f.name));
            writeln!(out, "/// `{} {}` (`0x{:x}` bytes)", f.ty, f.name, f.size)?;
            match f.bits {
                Some((bit, width)) => writeln!(
                    out,
                    "pub const {ident}: crate::BitField = crate::BitField {{ offset: 0x{:x}, bit: {bit}, width: {width} }};",
                    f.offset
                )?,
                None => writeln!(out, "pub const {ident}: usize = 0x{:x};", f.offset)?,
            }
        }
        writeln!(out, "}}")?;
    }

    if !d.functions.is_empty() {
        writeln!(
            out,
            "/// Funções refletidas (chamadas via `ProcessEvent`, resolvidas por nome)."
        )?;
        writeln!(out, "pub mod functions {{")?;
        let mut unique = Unique::default();
        for f in &d.functions {
            let ident = unique.get(const_case(&f.name));
            writeln!(out, "/// `{}` — `({})`", f.signature, f.flags)?;
            writeln!(
                out,
                "pub const {ident}: crate::FunctionRef = crate::FunctionRef {{ full_name: {:?}, owner: {:?}, name: {:?}, signature: {:?}, flags: {:?} }};",
                f.full_name,
                d.full_name(),
                f.name,
                f.signature,
                f.flags
            )?;
        }
        writeln!(out, "}}")?;
    }
    writeln!(out, "}}\n")?;
    Ok(())
}

/// Formata o código com o `rustfmt` do toolchain, usando o `rustfmt.toml` do repositório.
fn rustfmt(code: &str) -> Result<String> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rustfmt.toml");
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout", "--config-path"])
        .arg(&config)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("não foi possível executar `rustfmt` (rode `rustup component add rustfmt`)")?;
    child
        .stdin
        .take()
        .context("stdin do rustfmt indisponível")?
        .write_all(code.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        bail!(
            "rustfmt falhou:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)?.replace("\r\n", "\n"))
}
