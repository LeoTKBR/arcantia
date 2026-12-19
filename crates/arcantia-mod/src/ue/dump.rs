//! Gera os headers do SDK a partir do jogo **em execução** (feature `dev-console`).
//!
//! Lê a reflexão da Unreal (classes, structs, enums, propriedades e assinaturas de funções) e
//! escreve no formato que o `tools/sdk-gen` interpreta. Só metadados de tipos: nenhum asset,
//! código ou conteúdo do jogo é copiado. Comando do console: `dump <pasta>`.
//!
//! Uma classe de Blueprint só existe enquanto está carregada: rode em mais de um lugar do jogo
//! (título e mundo) com a mesma pasta. Um arquivo já escrito ganha as declarações novas.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use arcantia_sdk::ue::{FName, reflection};

use super::call::RawArray;
use super::memory::{read, readable_until};
use super::{Engine, ObjectPtr, RF_CLASS_DEFAULT_OBJECT};

const FFIELD_CLASS: usize = 0x08;
const FPROPERTY_ARRAY_DIM: usize = 0x38;
const FPROPERTY_FLAGS: usize = 0x40;
/// Primeiro campo próprio das subclasses de `FProperty`.
const EXTRA: usize = 0x78;
/// `UEnum::Names` (`TArray<TPair<FName, int64>>`).
const UENUM_NAMES: usize = 0x40;

const CPF_PARM: u64 = 0x80;
const CPF_OUT: u64 = 0x100;
const CPF_RETURN: u64 = 0x400;

const FUNCTION_FLAGS: &[(u32, &str)] = &[
    (0x0000_0001, "Final"),
    (0x0000_0002, "RequiredAPI"),
    (0x0000_0004, "BlueprintAuthorityOnly"),
    (0x0000_0008, "BlueprintCosmetic"),
    (0x0000_0040, "Net"),
    (0x0000_0080, "NetReliable"),
    (0x0000_0100, "NetRequest"),
    (0x0000_0200, "Exec"),
    (0x0000_0400, "Native"),
    (0x0000_0800, "Event"),
    (0x0000_1000, "NetResponse"),
    (0x0000_2000, "Static"),
    (0x0000_4000, "NetMulticast"),
    (0x0000_8000, "UbergraphFunction"),
    (0x0001_0000, "MulticastDelegate"),
    (0x0002_0000, "Public"),
    (0x0004_0000, "Private"),
    (0x0008_0000, "Protected"),
    (0x0010_0000, "Delegate"),
    (0x0020_0000, "NetServer"),
    (0x0040_0000, "HasOutParms"),
    (0x0080_0000, "HasDefaults"),
    (0x0100_0000, "NetClient"),
    (0x0200_0000, "DLLImport"),
    (0x0400_0000, "BlueprintCallable"),
    (0x0800_0000, "BlueprintEvent"),
    (0x1000_0000, "BlueprintPure"),
    (0x4000_0000, "Const"),
    (0x8000_0000, "NetValidate"),
];

thread_local! {
    /// Regiões legíveis já conferidas (início → fim): o dump lê milhões de campos e uma consulta
    /// ao sistema por leitura levaria minutos.
    static READABLE: RefCell<BTreeMap<usize, usize>> = const { RefCell::new(BTreeMap::new()) };
}

/// Lê um valor conferindo a região (com cache). Só para o dump: os tipos refletidos não são
/// liberados durante os poucos segundos em que ele roda.
fn read_checked<T: Copy>(addr: usize) -> Option<T> {
    let end = addr.checked_add(size_of::<T>())?;
    let ok = READABLE.with_borrow_mut(|map| {
        if map
            .range(..=addr)
            .next_back()
            .is_some_and(|(_, e)| *e >= end)
        {
            return true;
        }
        match readable_until(addr) {
            Some(limit) if limit >= end => {
                map.insert(addr & !0xFFF, limit);
                true
            }
            _ => false,
        }
    });
    if !ok {
        return None;
    }
    // SAFETY: a região foi confirmada como legível.
    unsafe { read(addr) }
}

struct Prop {
    name: String,
    kind: String,
    field: usize,
    offset: usize,
    size: usize,
    dim: usize,
    flags: u64,
}

struct Dumper<'a> {
    engine: &'a Engine,
    actor: ObjectPtr,
    names: RefCell<HashMap<u64, String>>,
}

/// Escreve os headers em `dir`. Retorna um resumo.
pub fn dump(engine: &Engine, dir: &Path) -> Result<String> {
    std::fs::create_dir_all(dir)?;
    let d = Dumper {
        engine,
        actor: engine.find_class("Engine.Actor").context("Engine.Actor")?,
        names: RefCell::default(),
    };
    // Arquivo → declarações em ordem (nome completo → texto).
    let mut files: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let (mut classes, mut structs, mut enums) = (0, 0, 0);
    for i in 0..engine.objects.len() {
        // SAFETY: objetos do próprio GObjects.
        let Some((obj, header)) = (unsafe {
            engine
                .objects
                .get(i)
                .and_then(|o| Some((o, engine.header(o)?)))
        }) else {
            continue;
        };
        if header.object_flags & RF_CLASS_DEFAULT_OBJECT != 0 {
            continue;
        }
        let kind = d.name(header.class_private as usize);
        let (file, text) = if kind == "ScriptStruct" || kind == "UserDefinedStruct" {
            structs += 1;
            (
                format!("{}_struct.h", d.package(obj)),
                d.strukt(obj, &kind, false),
            )
        } else if kind == "Enum" || kind == "UserDefinedEnum" {
            enums += 1;
            (
                format!("{}_struct.h", d.package(obj)),
                d.enumeration(obj, &kind),
            )
        } else if kind == "Class" || kind.ends_with("GeneratedClass") {
            classes += 1;
            (
                format!("{}_classes.h", d.package(obj)),
                d.strukt(obj, &kind, true),
            )
        } else {
            continue;
        };
        let name = d.name(obj);
        // Classes temporárias de recompilação/carga não são tipos do jogo.
        if ["SKEL_", "REINST_", "TRASH_", "PLACEHOLDER"]
            .iter()
            .any(|p| name.starts_with(p))
        {
            continue;
        }
        files
            .entry(sanitize(&file))
            .or_default()
            .entry(name)
            .or_insert(text);
    }
    let mut written = 0;
    for (file, decls) in &files {
        let path = dir.join(file);
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let known: BTreeSet<&str> = old.lines().filter(|l| l.starts_with("// ")).collect();
        let mut out = old.clone();
        for text in decls.values() {
            let title = text.lines().next().unwrap_or("");
            if !known.contains(title) {
                out.push_str(text);
                out.push('\n');
            }
        }
        if out != old {
            std::fs::write(&path, out)?;
            written += 1;
        }
    }
    Ok(format!(
        "{classes} classes, {structs} structs, {enums} enums; {written} arquivos gravados"
    ))
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect()
}

impl Dumper<'_> {
    fn fname(&self, addr: usize) -> String {
        let (Some(n), Some(key)) = (read_checked::<FName>(addr), read_checked::<u64>(addr)) else {
            return String::new();
        };
        self.names
            .borrow_mut()
            .entry(key)
            // SAFETY: o pool de nomes foi validado em `Engine::init`.
            .or_insert_with(|| unsafe { self.engine.names.resolve(n) }.unwrap_or_default())
            .clone()
    }

    fn name(&self, obj: usize) -> String {
        if obj == 0 {
            return String::new();
        }
        self.fname(obj + 0x18)
    }

    /// Nome curto do pacote (`/Script/Engine` → `Engine`).
    fn package(&self, obj: usize) -> String {
        let mut cur = obj;
        for _ in 0..16 {
            match read_checked::<usize>(cur + 0x20) {
                Some(outer) if outer != 0 => cur = outer,
                _ => break,
            }
        }
        let name = self.name(cur);
        name.rsplit('/').next().unwrap_or(&name).to_owned()
    }

    fn is_actor(&self, class: usize) -> bool {
        let mut cur = class;
        for _ in 0..64 {
            if cur == self.actor {
                return true;
            }
            match read_checked::<usize>(cur + reflection::USTRUCT_SUPER) {
                Some(next) if next != 0 => cur = next,
                _ => break,
            }
        }
        false
    }

    fn cpp_class(&self, class: usize) -> String {
        if class == 0 {
            return "UObject".into();
        }
        let prefix = if self.is_actor(class) { 'A' } else { 'U' };
        format!("{prefix}{}", ident(&self.name(class)))
    }

    fn props(&self, strukt: usize) -> Vec<Prop> {
        let mut out = Vec::new();
        let mut f: usize = read_checked(strukt + reflection::USTRUCT_CHILD_PROPERTIES).unwrap_or(0);
        while f != 0 && out.len() < 4000 {
            out.push(self.prop(f));
            f = read_checked(f + reflection::FFIELD_NEXT).unwrap_or(0);
        }
        out
    }

    fn prop(&self, f: usize) -> Prop {
        let int = |off: usize| {
            read_checked::<i32>(f + off)
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(0)
        };
        Prop {
            name: self.fname(f + reflection::FFIELD_NAME),
            kind: self.fname(read_checked(f + FFIELD_CLASS).unwrap_or(0)),
            field: f,
            offset: int(reflection::FPROPERTY_OFFSET),
            size: int(reflection::FPROPERTY_ELEMENT_SIZE),
            dim: int(FPROPERTY_ARRAY_DIM).max(1),
            flags: read_checked(f + FPROPERTY_FLAGS).unwrap_or(0),
        }
    }

    fn ptr(&self, p: &Prop, extra: usize) -> usize {
        read_checked(p.field + EXTRA + extra).unwrap_or(0)
    }

    fn inner(&self, p: &Prop, extra: usize) -> String {
        let f = self.ptr(p, extra);
        if f == 0 {
            return "char".into();
        }
        self.ty(&self.prop(f))
    }

    fn ty(&self, p: &Prop) -> String {
        let class = |extra| self.cpp_class(self.ptr(p, extra));
        match p.kind.as_str() {
            "BoolProperty" => "bool".into(),
            "Int8Property" => "int8_t".into(),
            "Int16Property" => "int16_t".into(),
            "IntProperty" => "int32_t".into(),
            "Int64Property" => "int64_t".into(),
            "UInt16Property" => "uint16_t".into(),
            "UInt32Property" => "uint32_t".into(),
            "UInt64Property" => "uint64_t".into(),
            "FloatProperty" => "float".into(),
            "DoubleProperty" => "double".into(),
            "ByteProperty" => match self.ptr(p, 0) {
                0 => "char".into(),
                e => format!("enum class {}", ident(&self.name(e))),
            },
            "EnumProperty" => format!("enum class {}", ident(&self.name(self.ptr(p, 8)))),
            "NameProperty" => "struct FName".into(),
            "StrProperty" => "struct FString".into(),
            "TextProperty" => "struct FText".into(),
            "ObjectProperty" => format!("struct {}*", class(0)),
            "ClassProperty" => "struct UObject*".into(),
            "WeakObjectProperty" => format!("struct TWeakObjectPtr<struct {}>", class(0)),
            "LazyObjectProperty" => format!("struct TLazyObjectPtr<struct {}>", class(0)),
            "SoftObjectProperty" => format!("struct TSoftObjectPtr<{}>", class(0)),
            "SoftClassProperty" => format!("struct TSoftClassPtr<{}>", class(8)),
            "InterfaceProperty" => {
                format!(
                    "struct TScriptInterface<I{}>",
                    ident(&self.name(self.ptr(p, 0)))
                )
            }
            "StructProperty" => format!("struct F{}", ident(&self.name(self.ptr(p, 0)))),
            "ArrayProperty" => format!("struct TArray<{}>", self.inner(p, 0)),
            "SetProperty" => format!("struct TSet<{}>", self.inner(p, 0)),
            "MapProperty" => format!("struct TMap<{}, {}>", self.inner(p, 0), self.inner(p, 8)),
            "DelegateProperty" => "struct FDelegate".into(),
            "MulticastInlineDelegateProperty" => "struct FMulticastInlineDelegate".into(),
            "MulticastSparseDelegateProperty" => "struct FMulticastSparseDelegate".into(),
            "FieldPathProperty" => "struct FFieldPath".into(),
            _ => "char".into(),
        }
    }

    fn strukt(&self, obj: usize, kind: &str, is_class: bool) -> String {
        let name = self.name(obj);
        let parent: usize = read_checked(obj + reflection::USTRUCT_SUPER).unwrap_or(0);
        let size_of = |s: usize| -> usize {
            read_checked::<i32>(s + reflection::USTRUCT_PROPERTIES_SIZE)
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(0)
        };
        let size = size_of(obj);
        let inherited = if parent == 0 { 0 } else { size_of(parent) };
        let cpp = |o: usize| {
            if is_class {
                self.cpp_class(o)
            } else {
                format!("F{}", ident(&self.name(o)))
            }
        };
        let mut out = format!(
            "// {kind} {}.{name}\n// Size: 0x{size:x} (Inherited: 0x{inherited:x})\nstruct {}",
            self.package(obj),
            cpp(obj)
        );
        if parent != 0 {
            let _ = write!(out, " : {}", cpp(parent));
        }
        out.push_str(" {\n");
        self.fields(obj, inherited, size, &mut out);
        if is_class {
            self.functions(obj, &mut out);
        }
        out.push_str("};\n");
        out
    }

    fn fields(&self, obj: usize, inherited: usize, size: usize, out: &mut String) {
        let mut list = self.props(obj);
        list.sort_by_key(|p| (p.offset, self.bit(p).map_or(0, |b| b.1)));
        let mut cursor = inherited;
        // Byte de bitfield em andamento: (offset, próximo bit).
        let mut bits: Option<(usize, u8)> = None;
        let close = |bits: &mut Option<(usize, u8)>, out: &mut String| {
            if let Some((off, next)) = bits.take()
                && next < 8
            {
                let _ = writeln!(
                    out,
                    "\tchar pad_{off:X}_{next} : {}; // 0x{off:x}(0x01)",
                    8 - next
                );
            }
        };
        let pad = |from: usize, to: usize, out: &mut String| {
            if to > from {
                let n = to - from;
                let _ = writeln!(
                    out,
                    "\tchar pad_{from:X}[0x{n:x}]; // 0x{from:x}(0x{n:02x})"
                );
            }
        };
        for p in &list {
            if let Some((byte, bit)) = self.bit(p) {
                if bits.is_none_or(|(o, _)| o != byte) {
                    close(&mut bits, out);
                    pad(cursor, byte, out);
                    bits = Some((byte, 0));
                    cursor = cursor.max(byte + 1);
                }
                let next = bits.map_or(0, |(_, n)| n);
                if bit > next {
                    let _ = writeln!(
                        out,
                        "\tchar pad_{byte:X}_{next} : {}; // 0x{byte:x}(0x01)",
                        bit - next
                    );
                }
                let _ = writeln!(out, "\tchar {} : 1; // 0x{byte:x}(0x01)", p.name);
                bits = Some((byte, bit + 1));
                continue;
            }
            close(&mut bits, out);
            pad(cursor, p.offset, out);
            let total = p.size * p.dim;
            let dim = if p.dim > 1 {
                format!("[0x{:x}]", p.dim)
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                "\t{} {}{dim}; // 0x{:x}(0x{total:02x})",
                self.ty(p),
                p.name,
                p.offset
            );
            cursor = cursor.max(p.offset + total);
        }
        close(&mut bits, out);
        pad(cursor, size, out);
    }

    /// `(offset do byte, índice do bit)` de um booleano em bitfield.
    fn bit(&self, p: &Prop) -> Option<(usize, u8)> {
        if p.kind != "BoolProperty" {
            return None;
        }
        let byte = read_checked::<u8>(p.field + EXTRA + 1)?;
        let mask = read_checked::<u8>(p.field + EXTRA + 3)?;
        (mask != 0xFF && mask != 0)
            .then(|| (p.offset + usize::from(byte), mask.trailing_zeros() as u8))
    }

    fn functions(&self, obj: usize, out: &mut String) {
        let mut f: usize = read_checked(obj + reflection::USTRUCT_CHILDREN).unwrap_or(0);
        let mut seen = 0;
        let owner = format!("{}.{}", self.package(obj), self.name(obj));
        let mut first = true;
        while f != 0 && seen < 8000 {
            seen += 1;
            let next = read_checked(f + reflection::UFIELD_NEXT).unwrap_or(0);
            let kind = self.name(read_checked(f + 0x10).unwrap_or(0));
            if kind.ends_with("Function") {
                if first {
                    out.push('\n');
                    first = false;
                }
                self.function(f, &kind, &owner, out);
            }
            f = next;
        }
    }

    fn function(&self, f: usize, kind: &str, owner: &str, out: &mut String) {
        let name = self.name(f);
        let mut ret = "void".to_owned();
        let mut params = Vec::new();
        for p in self.props(f).iter().filter(|p| p.flags & CPF_PARM != 0) {
            let ty = self.ty(p);
            if p.flags & CPF_RETURN != 0 {
                ret = ty;
            } else {
                let by_ref = if p.flags & CPF_OUT != 0 { "&" } else { "" };
                params.push(format!("{ty}{by_ref} {}", p.name));
            }
        }
        let raw: u32 = read_checked(f + reflection::UFUNCTION_FLAGS).unwrap_or(0);
        let flags: Vec<&str> = FUNCTION_FLAGS
            .iter()
            .filter(|(bit, _)| raw & bit != 0)
            .map(|(_, n)| *n)
            .collect();
        let native: usize = read_checked(f + reflection::UFUNCTION_FUNC).unwrap_or(0);
        let kind = if kind == "Function" {
            "Function"
        } else {
            "DelegateFunction"
        };
        let _ = writeln!(
            out,
            "\t{ret} {name}({}); // {kind} {owner}.{name} // ({}) // @ game+0x{:x}",
            params.join(", "),
            flags.join("|"),
            native.saturating_sub(self.engine.image.base)
        );
    }

    fn enumeration(&self, obj: usize, kind: &str) -> String {
        let name = self.name(obj);
        let mut variants = Vec::new();
        if let Some(a) = read_checked::<RawArray>(obj + UENUM_NAMES) {
            for i in 0..usize::try_from(a.num).unwrap_or(0).min(8192) {
                let full = self.fname(a.data + i * 16);
                let value: i64 = read_checked(a.data + i * 16 + 8).unwrap_or(0);
                let short = full.rsplit("::").next().unwrap_or(&full).to_owned();
                variants.push((ident(&short), value));
            }
        }
        let wide = variants.iter().any(|(_, v)| !(0..=256).contains(v));
        let mut out = format!(
            "// {kind} {}.{name}\nenum class {} : {} {{\n",
            self.package(obj),
            ident(&name),
            if wide { "int32" } else { "uint8" }
        );
        let last = variants.len().saturating_sub(1);
        for (i, (n, v)) in variants.iter().enumerate() {
            let comma = if i == last { "" } else { "," };
            let _ = writeln!(out, "\t{n} = {v}{comma}");
        }
        out.push_str("};\n");
        out
    }
}

/// Nome sem espaços (o formato do dump usa um token só para tipos).
fn ident(name: &str) -> String {
    name.replace(' ', "_")
}
