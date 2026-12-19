//! Console de desenvolvimento (feature `dev-console`, **fora** dos pacotes distribuídos).
//!
//! Lê comandos de `<dados>/dev/cmd.txt` (um por linha; o arquivo é apagado ao ser lido) e
//! acrescenta as respostas em `<dados>/dev/out.txt`. Serve para investigar o jogo ao vivo
//! (objetos, propriedades, funções) sem recompilar nem reiniciar a cada pergunta:
//!
//! ```text
//! find <texto> [texto...]            objetos cujo nome completo contém todos os textos
//! names <texto> [texto...]           nomes do FNamePool que contêm todos os textos (até 8000;
//!                                    inclui os caminhos dos assets do jogo)
//! inst <ClasseCurta>                 instâncias vivas da classe (e subclasses)
//! props <alvo> [filtro]              propriedades com valor
//! funcs <alvo> [filtro]              funções com parâmetros
//! call <alvo> <Função> [p=v ...]     chama na game thread e mostra os parâmetros de volta
//! trace on|off|dump [filtro]         funções que passaram pelo ProcessEvent
//! dump <pasta>                       headers do SDK (ver `dump.rs`)
//! mem <hex> [bytes]                  memória crua conferida, com os FNames possíveis
//! near <raio cm> [texto]             atores perto do jogador (classe, distância, oculto, colisão)
//! map spawn <classe> [escala]        cria um ator da classe 3 m à frente do jogador
//! map list                           atores do mapa criados pelo mod (servidor e console)
//! map clear                          destrói os atores criados pelo console
//! export <raio cm>                   o que a exportação do mapa enviaria ao servidor
//! classes <regex>                    classes carregadas cujo nome casa com a expressão
//! wait [segundos]                    espera (padrão 1 s) antes da próxima linha do cmd.txt
//! ```
//!
//! `<alvo>`: endereço em hex, `ClasseCurta` (primeira instância viva) ou `cdo:ClasseCurta`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use arcantia_sdk::ue::{FName, reflection};

use super::call::{RawArray, UeString};
use super::memory::read_checked;
use super::{Engine, ObjectPtr, RF_CLASS_DEFAULT_OBJECT, hooks};
use crate::handoff::config::ModConfig;

const FFIELD_CLASS: usize = 0x08;
const FPROPERTY_FLAGS: usize = 0x40;
const PROP_EXTRA: usize = 0x78;
const CPF_RETURN: u64 = 0x400;
const CPF_OUT: u64 = 0x100;

static TRACING: AtomicBool = AtomicBool::new(false);
static TRACE: Mutex<Option<HashMap<usize, (u64, usize)>>> = Mutex::new(None);

/// Chamado pelo detour do ProcessEvent.
pub fn trace(this: usize, function: usize) {
    if TRACING.load(Ordering::Relaxed)
        && let Ok(mut t) = TRACE.try_lock()
    {
        let e = t
            .get_or_insert_with(HashMap::new)
            .entry(function)
            .or_insert((0, this));
        e.0 += 1;
        e.1 = this;
    }
}

struct Prop {
    name: String,
    kind: String,
    offset: usize,
    size: usize,
    flags: u64,
    field: usize,
}

/// Inicia a thread do console.
pub fn spawn() {
    let _ = std::thread::Builder::new()
        .name("arcantia-console".into())
        .spawn(|| {
            let Some(dir) = crate::data_dir().map(|d| d.join("dev")) else {
                return;
            };
            let _ = std::fs::create_dir_all(&dir);
            let say = |text: &str| {
                use std::io::Write as _;
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join("out.txt"))
                {
                    let _ = writeln!(f, "{text}");
                }
            };
            let engine = loop {
                match Engine::init(&ModConfig::default()) {
                    Ok(e) => break Arc::new(e),
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                }
            };
            // SAFETY: endereço validado em `Engine::init`.
            let hook = unsafe { hooks::install(engine.process_event) };
            say(&format!(
                "pronto: {} objetos, hook {hook:?}",
                engine.objects.len()
            ));
            let cmd = dir.join("cmd.txt");
            loop {
                std::thread::sleep(Duration::from_millis(100));
                let Ok(text) = std::fs::read_to_string(&cmd) else {
                    continue;
                };
                if std::fs::remove_file(&cmd).is_err() {
                    continue;
                }
                for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                    say(&format!("> {line}"));
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        run(&engine, line)
                    })) {
                        Ok(Ok(out)) => say(&out),
                        Ok(Err(e)) => say(&format!("ERRO: {e:#}")),
                        Err(_) => say("PÂNICO"),
                    }
                }
                say("--fim--");
            }
        });
}

fn run(engine: &Arc<Engine>, line: &str) -> Result<String> {
    let args = split(line);
    let arg = |i: usize| args.get(i).map(String::as_str);
    let mut out = String::new();
    match arg(0).unwrap_or("") {
        "find" => {
            let mut n = 0;
            for i in 0..engine.objects.len() {
                // SAFETY: objetos do próprio GObjects.
                let Some((obj, name)) = (unsafe {
                    engine
                        .objects
                        .get(i)
                        .and_then(|o| Some((o, engine.full_name(o)?)))
                }) else {
                    continue;
                };
                if args[1..].iter().all(|a| name.contains(a.as_str())) {
                    let _ = writeln!(out, "{obj:x} {name}");
                    n += 1;
                    if n >= 80 {
                        break;
                    }
                }
            }
        }
        // Nomes do FNamePool (inclui os caminhos de todos os assets do jogo).
        "names" => {
            let mut n = 0;
            engine.names.for_each(|name| {
                if args[1..].iter().all(|a| name.contains(a.as_str())) {
                    let _ = writeln!(out, "{name}");
                    n += 1;
                }
                n < 8000
            });
        }
        "inst" => {
            for obj in instances(engine, arg(1).context("classe")?)
                .into_iter()
                .map(|o| (o, label(engine, o)))
                // Modelos de widget e subobjetos de classe não são telas abertas.
                .filter(|(_, n)| !n.contains("WidgetTree") && !n.contains("Default__"))
                .take(300)
            {
                let _ = writeln!(out, "{:x} {}", obj.0, obj.1);
            }
        }
        "props" => {
            let obj = target(engine, arg(1).context("alvo")?)?;
            let filter = arg(2).unwrap_or("").to_lowercase();
            let _ = writeln!(out, "{obj:x} {}", label(engine, obj));
            for p in class_props(engine, obj) {
                if p.name.to_lowercase().contains(&filter) {
                    let _ = writeln!(
                        out,
                        "  +{:x} {} {} = {}",
                        p.offset,
                        p.kind,
                        p.name,
                        value(engine, &p, obj + p.offset, 1)
                    );
                }
            }
        }
        "funcs" => {
            let obj = target(engine, arg(1).context("alvo")?)?;
            let filter = arg(2).unwrap_or("").to_lowercase();
            for (func, name) in functions(engine, obj) {
                if name.to_lowercase().contains(&filter) {
                    let params: Vec<String> = props(engine, func)
                        .iter()
                        .map(|p| {
                            let tag = if p.flags & CPF_RETURN != 0 {
                                "->"
                            } else if p.flags & CPF_OUT != 0 {
                                "&"
                            } else {
                                ""
                            };
                            format!("{tag}{} {}", p.kind, p.name)
                        })
                        .collect();
                    let _ = writeln!(out, "  {name}({})", params.join(", "));
                }
            }
        }
        "call" => {
            let obj = target(engine, arg(1).context("alvo")?)?;
            let wanted = arg(2).context("função")?;
            let func = functions(engine, obj)
                .into_iter()
                .find(|(_, n)| n == wanted)
                .map(|(f, _)| f)
                .context("função não existe nesta classe")?;
            let size: i32 = read_checked(func + reflection::USTRUCT_PROPERTIES_SIZE).unwrap_or(0);
            let mut buf = vec![0u8; usize::try_from(size).unwrap_or(0).max(8) + 16];
            let list = props(engine, func);
            let mut strings = Vec::new();
            for a in &args[3..] {
                let (k, v) = a.split_once('=').context("use parâmetro=valor")?;
                let p = list
                    .iter()
                    .find(|p| p.name == k)
                    .with_context(|| format!("sem parâmetro {k}"))?;
                let bytes = encode(engine, p, v, &mut strings)?;
                buf[p.offset..p.offset + bytes.len()].copy_from_slice(&bytes);
            }
            let names: Vec<(usize, String)> = args[3..]
                .iter()
                .filter_map(|a| a.split_once('='))
                .filter_map(|(k, v)| {
                    let p = list.iter().find(|p| p.name == k)?;
                    (p.kind == "NameProperty").then(|| (p.offset, v.to_owned()))
                })
                .collect();
            let (tx, rx) = mpsc::sync_channel(1);
            let e = Arc::clone(engine);
            hooks::run_on_game_thread(move || {
                let keep = strings;
                for (off, text) in names {
                    // SAFETY: estamos na game thread.
                    if let Ok(n) = unsafe { e.make_name(&text) } {
                        buf[off..off + 4].copy_from_slice(&n.comparison_index.to_le_bytes());
                        buf[off + 4..off + 8].copy_from_slice(&n.number.to_le_bytes());
                    }
                }
                // SAFETY: game thread; objeto vivo e buffer com o tamanho da UFunction.
                unsafe { e.process_event_raw(obj, func, buf.as_mut_ptr()) };
                drop(keep);
                let _ = tx.send(buf);
            });
            let buf = rx
                .recv_timeout(Duration::from_secs(60))
                .context("game thread não respondeu")?;
            for p in &list {
                let _ = writeln!(
                    out,
                    "  {} {} = {}",
                    p.kind,
                    p.name,
                    value(engine, p, buf.as_ptr() as usize + p.offset, 0)
                );
            }
        }
        "trace" => match arg(1) {
            Some("on") => {
                if let Ok(mut t) = TRACE.lock() {
                    *t = None;
                }
                TRACING.store(true, Ordering::Relaxed);
            }
            Some("off") => TRACING.store(false, Ordering::Relaxed),
            _ => {
                let filter = arg(2).unwrap_or("").to_lowercase();
                let items: Vec<(usize, (u64, usize))> = TRACE
                    .lock()
                    .ok()
                    .and_then(|t| {
                        t.as_ref()
                            .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
                    })
                    .unwrap_or_default();
                let mut lines: Vec<String> = items
                    .iter()
                    .map(|(f, (n, this))| format!("{n:>7} {} [{this:x}]", label(engine, *f)))
                    .filter(|l| l.to_lowercase().contains(&filter))
                    .collect();
                lines.sort();
                out = lines.join("\n");
            }
        },
        "dump" => out = super::dump::dump(engine, std::path::Path::new(arg(1).context("pasta")?))?,
        // Memória crua (leitura conferida): `mem <hex> [bytes]`, 16 bytes por linha, com o
        // FName que cada par de u32 formaria (para achar mapas nativos sem reflexão).
        "mem" => {
            let start =
                usize::from_str_radix(arg(1).context("endereço")?.trim_start_matches("0x"), 16)?;
            let len: usize = arg(2).unwrap_or("256").parse::<usize>()?.min(16 * 1024);
            for line in (start..start + len).step_by(16) {
                let Some(bytes) = read_checked::<[u8; 16]>(line) else {
                    let _ = writeln!(out, "{line:x} ilegível");
                    break;
                };
                let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                let names: Vec<String> = [0usize, 8]
                    .iter()
                    .map(|&o| {
                        // Bytes quaisquer: só leituras conferidas no pool de nomes.
                        let id = u32::from_le_bytes([
                            bytes[o],
                            bytes[o + 1],
                            bytes[o + 2],
                            bytes[o + 3],
                        ]);
                        engine.names.entry_checked(id).unwrap_or_else(|| "-".into())
                    })
                    .collect();
                let _ = writeln!(out, "{line:x} {} | {}", hex.join(" "), names.join(" "));
            }
        }
        "near" => {
            out = near(
                engine,
                arg(1).unwrap_or("1500").parse()?,
                arg(2).unwrap_or(""),
            )?
        }
        "map" | "export" | "classes" => out = crate::game::ue_bridge::map::dev::run(engine, &args)?,
        "wait" => std::thread::sleep(Duration::from_secs(arg(1).unwrap_or("1").parse()?)),
        other => bail!("comando desconhecido: {other}"),
    }
    Ok(out)
}

/// Atores a até `radius` cm do jogador (pela posição da raiz; raízes presas a outro componente
/// mostram a posição relativa e podem ficar de fora), do mais perto ao mais longe.
fn near(engine: &Engine, radius: f32, filter: &str) -> Result<String> {
    use arcantia_sdk::engine::{actor, scene_component};
    use arcantia_sdk::types::FVector;

    let location = |a: ObjectPtr| -> Option<FVector> {
        let root: usize = read_checked(a + actor::offsets::ROOT_COMPONENT)?;
        if root == 0 {
            return None;
        }
        read_checked(root + scene_component::offsets::RELATIVE_LOCATION)
    };
    let player = instances(engine, "Biped_Player")
        .into_iter()
        .filter(|&p| !label(engine, p).contains("Default__"))
        .find_map(location)
        .context("jogador não encontrado")?;
    let class = engine
        .find_class(actor::FULL_NAME)
        .context("classe Actor")?;
    let bit = |a: ObjectPtr, f: arcantia_sdk::BitField| {
        read_checked::<u8>(a + f.offset).map_or('?', |b| if b & f.mask() != 0 { 'S' } else { 'n' })
    };
    let mut found: Vec<(f32, String)> = engine
        .instances_of(class)
        .into_iter()
        .filter_map(|a| {
            let p = location(a)?;
            let d =
                ((p.x - player.x).powi(2) + (p.y - player.y).powi(2) + (p.z - player.z).powi(2))
                    .sqrt();
            if d > radius {
                return None;
            }
            // SAFETY: cabeçalhos de objetos vivos do GObjects.
            let class_name = unsafe {
                engine
                    .header(a)
                    .and_then(|h| engine.name_of(h.class_private as ObjectPtr))
            }?;
            let name = label(engine, a);
            if !filter.is_empty() && !name.contains(filter) && !class_name.contains(filter) {
                return None;
            }
            Some((
                d,
                format!(
                    "{d:6.0} {a:x} {class_name} oculto={} colisão={} {} ({:.0} {:.0} {:.0})",
                    bit(a, actor::offsets::B_HIDDEN),
                    bit(a, actor::offsets::B_ACTOR_ENABLE_COLLISION),
                    name.rsplit('.').next().unwrap_or(&name),
                    p.x,
                    p.y,
                    p.z
                ),
            ))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = format!(
        "jogador ({:.0} {:.0} {:.0})\n",
        player.x, player.y, player.z
    );
    for (_, line) in found.iter().take(400) {
        let _ = writeln!(out, "{line}");
    }
    Ok(out)
}

/// Separa por espaços, respeitando aspas duplas.
fn split(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn label(engine: &Engine, obj: ObjectPtr) -> String {
    if !engine.is_live(obj) {
        return format!("<morto {obj:x}>");
    }
    // SAFETY: cabeçalho legível; a cadeia de outers é mantida pela engine.
    unsafe { engine.full_name(obj) }.unwrap_or_else(|| "<sem nome>".into())
}

fn instances(engine: &Engine, short: &str) -> Vec<ObjectPtr> {
    engine
        .find_class_named(short)
        .map(|c| engine.instances_of(c))
        .unwrap_or_default()
}

fn target(engine: &Engine, text: &str) -> Result<ObjectPtr> {
    if let Some(short) = text.strip_prefix("cdo:") {
        let class = engine.find_class_named(short).context("classe")?;
        return (0..engine.objects.len())
            .find_map(|i| {
                // SAFETY: objetos do GObjects.
                unsafe {
                    let obj = engine.objects.get(i)?;
                    let h = engine.header(obj)?;
                    (h.class_private as usize == class
                        && h.object_flags & RF_CLASS_DEFAULT_OBJECT != 0)
                        .then_some(obj)
                }
            })
            .context("CDO não encontrado");
    }
    if let Ok(ptr) = usize::from_str_radix(text.trim_start_matches("0x"), 16)
        && engine.is_live(ptr)
    {
        return Ok(ptr);
    }
    instances(engine, text)
        .into_iter()
        .next()
        .with_context(|| format!("nenhuma instância de {text}"))
}

fn fname(engine: &Engine, addr: usize) -> String {
    let Some(name) = read_checked::<FName>(addr) else {
        return "?".into();
    };
    // SAFETY: o pool de nomes foi validado em `Engine::init`.
    unsafe { engine.names.resolve(name) }.unwrap_or_else(|| "?".into())
}

/// Propriedades diretas de uma `UStruct`.
fn props(engine: &Engine, strukt: usize) -> Vec<Prop> {
    let mut out = Vec::new();
    let mut f: usize =
        read_checked(strukt + reflection::USTRUCT_CHILD_PROPERTIES).unwrap_or_default();
    while f != 0 && out.len() < 2000 {
        let class: usize = read_checked(f + FFIELD_CLASS).unwrap_or_default();
        out.push(Prop {
            name: fname(engine, f + reflection::FFIELD_NAME),
            kind: fname(engine, class),
            offset: read_checked::<i32>(f + reflection::FPROPERTY_OFFSET).unwrap_or(0) as usize,
            size: read_checked::<i32>(f + reflection::FPROPERTY_ELEMENT_SIZE).unwrap_or(0) as usize,
            flags: read_checked(f + FPROPERTY_FLAGS).unwrap_or(0),
            field: f,
        });
        f = read_checked(f + reflection::FFIELD_NEXT).unwrap_or(0);
    }
    out
}

fn class_chain(obj: ObjectPtr) -> Vec<usize> {
    let mut out = Vec::new();
    let mut c: usize = read_checked(obj + 0x10).unwrap_or(0);
    while c != 0 && out.len() < 64 {
        out.push(c);
        c = read_checked(c + reflection::USTRUCT_SUPER).unwrap_or(0);
    }
    out
}

fn class_props(engine: &Engine, obj: ObjectPtr) -> Vec<Prop> {
    class_chain(obj)
        .into_iter()
        .flat_map(|c| props(engine, c))
        .collect()
}

fn functions(engine: &Engine, obj: ObjectPtr) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for class in class_chain(obj) {
        let mut f: usize = read_checked(class + reflection::USTRUCT_CHILDREN).unwrap_or(0);
        while f != 0 && out.len() < 20_000 {
            out.push((f, fname(engine, f + 0x18)));
            f = read_checked(f + reflection::UFIELD_NEXT).unwrap_or(0);
        }
    }
    out
}

fn value(engine: &Engine, p: &Prop, addr: usize, depth: usize) -> String {
    macro_rules! num {
        ($t:ty) => {
            read_checked::<$t>(addr).map_or("?".into(), |v| v.to_string())
        };
    }
    match p.kind.as_str() {
        "BoolProperty" => {
            let byte = read_checked::<u8>(p.field + PROP_EXTRA + 1).unwrap_or(0) as usize;
            let mask = read_checked::<u8>(p.field + PROP_EXTRA + 3).unwrap_or(0xFF);
            read_checked::<u8>(addr + byte).map_or("?".into(), |v| (v & mask != 0).to_string())
        }
        "ByteProperty" | "EnumProperty" if p.size == 1 => num!(u8),
        "IntProperty" => num!(i32),
        "UInt32Property" => num!(u32),
        "Int64Property" => num!(i64),
        "UInt64Property" => num!(u64),
        "FloatProperty" => num!(f32),
        "DoubleProperty" => num!(f64),
        "NameProperty" => fname(engine, addr),
        "StrProperty" => string(addr),
        "ObjectProperty" | "ClassProperty" => match read_checked::<usize>(addr) {
            Some(0) | None => "nulo".into(),
            Some(o) => format!("{o:x} {}", label(engine, o)),
        },
        "StructProperty" if depth < 3 => {
            let s: usize = read_checked(p.field + PROP_EXTRA).unwrap_or(0);
            let inner: Vec<String> = props(engine, s)
                .iter()
                .take(40)
                .map(|q| {
                    format!(
                        "{}={}",
                        q.name,
                        value(engine, q, addr + q.offset, depth + 1)
                    )
                })
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        "ArrayProperty" => {
            let Some(a) = read_checked::<RawArray>(addr) else {
                return "?".into();
            };
            let field: usize = read_checked(p.field + PROP_EXTRA).unwrap_or(0);
            let class: usize = read_checked(field + FFIELD_CLASS).unwrap_or(0);
            let inner = Prop {
                name: String::new(),
                kind: fname(engine, class),
                offset: 0,
                size: read_checked::<i32>(field + reflection::FPROPERTY_ELEMENT_SIZE).unwrap_or(0)
                    as usize,
                flags: 0,
                field,
            };
            let items: Vec<String> = (0..a.num.clamp(0, 24) as usize)
                .map(|i| value(engine, &inner, a.data + i * inner.size, depth + 1))
                .collect();
            format!("[{}; {}]", a.num, items.join(" | "))
        }
        kind => {
            let bytes: Vec<String> = (0..p.size.min(16))
                .filter_map(|i| read_checked::<u8>(addr + i))
                .map(|b| format!("{b:02x}"))
                .collect();
            format!("<{kind} {}>", bytes.join(""))
        }
    }
}

fn string(addr: usize) -> String {
    let Some(a) = read_checked::<RawArray>(addr) else {
        return "?".into();
    };
    let n = a.num.clamp(0, 512) as usize;
    let units: Vec<u16> = (0..n.saturating_sub(1))
        .filter_map(|i| read_checked::<u16>(a.data + i * 2))
        .collect();
    format!("{:?}", String::from_utf16_lossy(&units))
}

fn encode(engine: &Engine, p: &Prop, v: &str, keep: &mut Vec<UeString>) -> Result<Vec<u8>> {
    Ok(match p.kind.as_str() {
        "BoolProperty" => vec![u8::from(v == "true" || v == "1")],
        "ByteProperty" | "EnumProperty" => vec![v.parse::<u8>()?],
        "IntProperty" => v.parse::<i32>()?.to_le_bytes().to_vec(),
        "FloatProperty" => v.parse::<f32>()?.to_le_bytes().to_vec(),
        "NameProperty" => vec![0; 8], // preenchido na game thread
        "ObjectProperty" | "ClassProperty" => {
            let ptr = if v == "0" { 0 } else { target(engine, v)? };
            ptr.to_le_bytes().to_vec()
        }
        "StrProperty" => {
            let s = UeString::new(v);
            let a = s.as_fstring();
            keep.push(s);
            let mut b = a.data.to_le_bytes().to_vec();
            b.extend(a.num.to_le_bytes());
            b.extend(a.max.to_le_bytes());
            b
        }
        // Vetores e afins: floats separados por vírgula.
        "StructProperty" => v
            .split(',')
            .map(|f| f.parse::<f32>().map(f32::to_le_bytes))
            .collect::<Result<Vec<_>, _>>()?
            .concat(),
        other => bail!("tipo {other} não suportado"),
    })
}
