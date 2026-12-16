//! Parser do formato de header do dump (estilo "UnrealDumper"):
//!
//! ```text
//! // Class Engine.NetDriver
//! // Size: 0x760 (Inherited: 0x28)
//! struct UNetDriver : UObject {
//!     char pad_28[0x8]; // 0x28(0x08)
//!     struct FString NetConnectionClassName; // 0x30(0x10)
//!     char bClampListenServerTickRate : 1; // 0x54(0x01)
//!     void Foo(int32_t A); // Function Engine.NetDriver.Foo // (Native|Public) // @ game+0x123
//! };
//!
//! // Enum CoreUObject.EInterpCurveMode
//! enum class EInterpCurveMode : uint8 {
//!     CIM_Linear = 0,
//! };
//! ```

use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use regex::Regex;

use crate::model::{Decl, DeclKind, EnumDecl, Field, Function, Sdk};

static DECL_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^// (\w+) ([^.\s]+)\.(\S+)$").expect("regex"));
static SIZE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^// Size: 0x([0-9a-fA-F]+) \(Inherited: 0x([0-9a-fA-F]+)\)$").expect("regex")
});
static STRUCT_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^struct (\S+?)(?: : (\S+))? \{$").expect("regex"));
static ENUM_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^enum class (\S+) : (\w+) \{$").expect("regex"));
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        // O tipo é um único token (com prefixo `struct `/`enum class ` e template opcional);
        // o nome pode conter espaços e hífens em campos de Blueprint (`float Rotation Rate X ;`).
        r"^\t(?P<ty>(?:struct |enum class |class )?[\w:]+(?:<.*>)?\**) (?P<name>.+?) ?(?: : (?P<bits>\d+))?(?:\[0x(?P<arr>[0-9a-fA-F]+)\])?; // 0x(?P<off>[0-9a-fA-F]+)\(0x(?P<size>[0-9a-fA-F]+)\)$",
    )
    .expect("regex")
});
static FUNCTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\t(?P<sig>.+?); // (?P<kind>Function|DelegateFunction) (?P<full>.+?) // \((?P<flags>[^)]*)\)",
    )
    .expect("regex")
});
static ENUM_VARIANT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\t(\S+) = (-?\d+),?$").expect("regex"));

const CLASS_LABELS: &[&str] = &[
    "Class",
    "BlueprintGeneratedClass",
    "AnimBlueprintGeneratedClass",
    "WidgetBlueprintGeneratedClass",
    "AblAbilityBlueprintGeneratedClass",
    "ControlRigBlueprintGeneratedClass",
];
const STRUCT_LABELS: &[&str] = &["ScriptStruct", "UserDefinedStruct"];
const ENUM_LABELS: &[&str] = &["Enum", "UserDefinedEnum"];

/// Lê todos os `*.h` de `dir` (em ordem alfabética, para saída determinística).
pub fn parse_dir(dir: &Path) -> Result<Sdk> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("não foi possível ler {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "h"))
        .collect();
    files.sort();
    anyhow::ensure!(!files.is_empty(), "nenhum header .h em {}", dir.display());

    let mut sdk = Sdk::default();
    for path in files {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("falha ao ler {}", path.display()))?;
        let file = path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        parse_file(&text, &file, &mut sdk)
            .with_context(|| format!("falha ao interpretar {}", path.display()))?;
    }
    Ok(sdk)
}

enum Pending {
    None,
    Decl {
        kind: DeclKind,
        label: String,
        package: String,
        name: String,
    },
    Enum {
        label: String,
        package: String,
        name: String,
    },
}

/// Interpreta um header e acumula as declarações em `sdk`.
pub fn parse_file(text: &str, file: &str, sdk: &mut Sdk) -> Result<()> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r')).enumerate();
    let mut pending = Pending::None;
    let mut size = (0usize, 0usize);

    while let Some((idx, line)) = lines.next() {
        if let Some(c) = DECL_HEADER.captures(line) {
            let label = c[1].to_owned();
            let (package, name) = (c[2].to_owned(), c[3].to_owned());
            pending = if CLASS_LABELS.contains(&label.as_str()) {
                Pending::Decl {
                    kind: DeclKind::Class,
                    label,
                    package,
                    name,
                }
            } else if STRUCT_LABELS.contains(&label.as_str()) {
                Pending::Decl {
                    kind: DeclKind::Struct,
                    label,
                    package,
                    name,
                }
            } else if ENUM_LABELS.contains(&label.as_str()) {
                Pending::Enum {
                    label,
                    package,
                    name,
                }
            } else {
                Pending::None
            };
            size = (0, 0);
            continue;
        }
        if let Some(c) = SIZE_LINE.captures(line) {
            size = (hex(&c[1])?, hex(&c[2])?);
            continue;
        }

        if let Some(c) = STRUCT_OPEN.captures(line) {
            let Pending::Decl {
                kind,
                label,
                package,
                name,
            } = std::mem::replace(&mut pending, Pending::None)
            else {
                anyhow::bail!("linha {}: struct sem cabeçalho `// Class ...`", idx + 1);
            };
            let mut decl = Decl {
                kind,
                label,
                package,
                name,
                cpp_name: c[1].to_owned(),
                parent_cpp: c.get(2).map(|m| m.as_str().to_owned()),
                size: size.0,
                inherited: size.1,
                fields: Vec::new(),
                functions: Vec::new(),
                file: file.to_owned(),
            };
            let mut bit_cursor: Option<(usize, u8)> = None; // (offset, próximo bit)
            for (body_idx, body) in lines.by_ref() {
                if body == "};" {
                    break;
                }
                if body.trim().is_empty() {
                    continue;
                }
                if let Some(f) = FUNCTION.captures(body) {
                    let sig = f["sig"].to_owned();
                    let full = &f["full"];
                    // O nome pode conter espaços (funções de Blueprint): pega o último segmento.
                    let name = full.rsplit('.').next().unwrap_or(full).to_owned();
                    decl.functions.push(Function {
                        name,
                        full_name: format!("{} {}", &f["kind"], &f["full"]),
                        signature: sig,
                        flags: f["flags"].to_owned(),
                        is_delegate: &f["kind"] == "DelegateFunction",
                    });
                    continue;
                }
                if let Some(f) = FIELD.captures(body) {
                    let offset = hex(&f["off"])?;
                    let bits = match f.name("bits") {
                        Some(width) => {
                            let width: u8 = width.as_str().parse()?;
                            let start = match bit_cursor {
                                Some((off, next)) if off == offset => next,
                                _ => 0,
                            };
                            bit_cursor = Some((offset, start + width));
                            Some((start, width))
                        }
                        None => {
                            bit_cursor = None;
                            None
                        }
                    };
                    let name = f["name"].to_owned();
                    decl.fields.push(Field {
                        ty: f["ty"].to_owned(),
                        is_pad: name.starts_with("pad_"),
                        name,
                        offset,
                        size: hex(&f["size"])?,
                        array_len: f.name("arr").map(|a| hex(a.as_str())).transpose()?,
                        bits,
                    });
                    continue;
                }
                sdk.warnings.push(format!(
                    "{file}:{}: membro não reconhecido: {}",
                    body_idx + 1,
                    body.trim()
                ));
            }
            let key = decl.full_name();
            sdk.by_cpp
                .entry(decl.cpp_name.clone())
                .or_insert_with(|| key.clone());
            sdk.decls.entry(key).or_insert(decl);
            continue;
        }

        if let Some(c) = ENUM_OPEN.captures(line) {
            let Pending::Enum {
                label,
                package,
                name,
            } = std::mem::replace(&mut pending, Pending::None)
            else {
                anyhow::bail!("linha {}: enum sem cabeçalho `// Enum ...`", idx + 1);
            };
            let mut decl = EnumDecl {
                label,
                package,
                name,
                underlying: c[2].to_owned(),
                variants: Vec::new(),
                file: file.to_owned(),
            };
            for (_, body) in lines.by_ref() {
                if body == "};" {
                    break;
                }
                if let Some(v) = ENUM_VARIANT.captures(body) {
                    decl.variants.push((v[1].to_owned(), v[2].parse()?));
                }
            }
            sdk.enums.entry(decl.full_name()).or_insert(decl);
        }
    }
    Ok(())
}

fn hex(s: &str) -> Result<usize> {
    usize::from_str_radix(s, 16).with_context(|| format!("hexadecimal inválido: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "// Class Engine.NetDriver\n\
// Size: 0x760 (Inherited: 0x28)\n\
struct UNetDriver : UObject {\n\
\tchar pad_28[0x8]; // 0x28(0x08)\n\
\tstruct FString NetConnectionClassName; // 0x30(0x10)\n\
\tchar bClampListenServerTickRate : 1; // 0x54(0x01)\n\
\tchar bOther : 1; // 0x54(0x01)\n\
\tchar pad_54_2 : 6; // 0x54(0x01)\n\
\tstruct TArray<struct UNetConnection*> ClientConnections; // 0x90(0x10)\n\
\tstruct TMap<struct FName, struct FChannelDefinition> ChannelDefinitionMap; // 0x1a8(0x50)\n\
\tfloat Rotation Rate X ; // 0x1f8(0x04)\n\
\tfloat Values[0x3]; // 0x98(0x0c)\n\
\tstruct FVector K2_GetActorLocation(); // Function Engine.Actor.K2_GetActorLocation // (Final|Native|Public) // @ game+0x5881860\n\
};\n\
\n\
// Enum CoreUObject.EInterpCurveMode\n\
enum class EInterpCurveMode : uint8 {\n\
\tCIM_Linear = 0,\n\
\tCIM_MAX = 6\n\
};\n";

    #[test]
    fn parses_sample() {
        let mut sdk = Sdk::default();
        parse_file(SAMPLE, "Engine_classes.h", &mut sdk).unwrap();
        let d = &sdk.decls["Engine.NetDriver"];
        assert_eq!(d.cpp_name, "UNetDriver");
        assert_eq!(d.parent_cpp.as_deref(), Some("UObject"));
        assert_eq!(d.size, 0x760);
        assert_eq!(d.fields.len(), 9);
        assert!(d.fields[0].is_pad);
        let conn = &d.fields[1];
        assert_eq!(
            (conn.name.as_str(), conn.offset, conn.size),
            ("NetConnectionClassName", 0x30, 0x10)
        );
        assert_eq!(d.fields[2].bits, Some((0, 1)));
        assert_eq!(d.fields[3].bits, Some((1, 1)));
        assert_eq!(d.fields[4].bits, Some((2, 6)));
        assert_eq!(d.fields[5].ty, "struct TArray<struct UNetConnection*>");
        assert_eq!(
            d.fields[6].ty,
            "struct TMap<struct FName, struct FChannelDefinition>"
        );
        assert_eq!(d.fields[7].name, "Rotation Rate X");
        assert_eq!(d.fields[8].array_len, Some(3));
        assert_eq!(d.functions[0].name, "K2_GetActorLocation");
        assert_eq!(
            d.functions[0].full_name,
            "Function Engine.Actor.K2_GetActorLocation"
        );

        let e = &sdk.enums["CoreUObject.EInterpCurveMode"];
        assert_eq!(
            e.variants,
            vec![("CIM_Linear".into(), 0), ("CIM_MAX".into(), 6)]
        );
    }
}
