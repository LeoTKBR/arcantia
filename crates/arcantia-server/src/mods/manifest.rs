//! Leitura da pasta de mods: manifesto, arquivos e ordem de carga. Puro, fora o acesso ao disco.
//!
//! Dois formatos: o nosso (`mod.toml`) e, se o dono ligar `[mods] compat`, recursos com
//! `package.json` e bloco `mafiahub`. Os arquivos vão para a memória aqui: depois de carregado, um
//! mod não encosta no disco. Um mod com defeito vira um erro na lista e não impede os outros.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::permissions::Permission;

/// Versão da API de `arcantia` (campo `api` do `mod.toml`).
pub const API_VERSION: u32 = 1;
const MAX_FILES: usize = 1000;
const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DEPTH: usize = 16;
const MAX_ID: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `mod.toml` e a API `arcantia`.
    Native,
    /// `package.json` com bloco `mafiahub`.
    Compat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub id: String,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// Nome da pasta.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub format: Format,
    /// Scripts a executar, em ordem.
    pub main: Vec<String>,
    pub dependencies: Vec<Dependency>,
    /// Declaradas pelo mod (ver [`super::permissions::effective`]).
    pub permissions: BTreeSet<Permission>,
    pub config: Value,
    /// Nomes que um recurso compatível promete publicar.
    pub exports: Vec<String>,
    pub warnings: Vec<String>,
}

/// Mod pronto para executar.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub manifest: Manifest,
    /// Caminho relativo à pasta do mod, com `/` → conteúdo. Só `.js`, `.cjs` e `.json`.
    pub files: BTreeMap<String, String>,
}

/// Lê todos os mods de `dir`: nome da pasta → mod ou por que não serve.
pub fn scan(dir: &Path, compat: bool) -> Result<BTreeMap<String, Result<Source, String>>, String> {
    let mut found = BTreeMap::new();
    if !dir.exists() {
        return Ok(found);
    }
    let cannot = |e| {
        format!(
            "não foi possível ler a pasta de mods {}: {e}",
            dir.display()
        )
    };
    for entry in std::fs::read_dir(dir).map_err(cannot)? {
        let path = entry.map_err(cannot)?.path();
        let id = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        // Um atalho para uma pasta vale aqui (o dono o criou); dentro do mod, não.
        if path.is_dir() && !id.starts_with('.') {
            found.insert(id.clone(), load(&path, &id, compat));
        }
    }
    Ok(found)
}

fn load(root: &Path, id: &str, compat: bool) -> Result<Source, String> {
    let read = |name: &str| {
        std::fs::read_to_string(root.join(name))
            .map(|t| t.trim_start_matches('\u{feff}').to_owned())
            .map_err(|e| format!("não foi possível ler {name}: {e}"))
    };
    let manifest = if root.join("mod.toml").is_file() {
        parse_native(id, &read("mod.toml")?)?
    } else if root.join("package.json").is_file() {
        if !compat {
            return Err(
                "recurso no formato package.json: para usá-lo, confira a licença dele e ligue \
                 compat = true em [mods] no server.toml"
                    .into(),
            );
        }
        parse_compat(id, &read("package.json")?)?
    } else {
        return Err("falta o mod.toml".into());
    };
    let mut files = BTreeMap::new();
    let mut budget = MAX_TOTAL_BYTES;
    collect(root, "", 0, &mut files, &mut budget)?;
    for main in &manifest.main {
        if !files.contains_key(main) {
            return Err(format!("o script \"{main}\" não existe"));
        }
    }
    Ok(Source { manifest, files })
}

fn collect(
    dir: &Path,
    prefix: &str,
    depth: usize,
    files: &mut BTreeMap<String, String>,
    budget: &mut u64,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("pastas demais uma dentro da outra em {prefix}"));
    }
    let cannot = |name: &str, e| format!("não foi possível ler {prefix}{name}: {e}");
    for entry in std::fs::read_dir(dir).map_err(|e| cannot("", e))? {
        let entry = entry.map_err(|e| cannot("", e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // `file_type` não segue atalhos: um que aponte para fora do mod fica de fora.
        let kind = entry.file_type().map_err(|e| cannot(&name, e))?;
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let path = format!("{prefix}{name}");
        if kind.is_dir() {
            collect(&entry.path(), &format!("{path}/"), depth + 1, files, budget)?;
        } else if kind.is_file() && has_extension(&name, &["js", "cjs", "json"]) {
            let size = entry.metadata().map_err(|e| cannot(&name, e))?.len();
            *budget = budget.checked_sub(size).ok_or_else(|| {
                format!(
                    "os scripts passam de {} MB",
                    MAX_TOTAL_BYTES / (1024 * 1024)
                )
            })?;
            let text = std::fs::read_to_string(entry.path()).map_err(|e| cannot(&name, e))?;
            files.insert(path, text.trim_start_matches('\u{feff}').to_owned());
            if files.len() > MAX_FILES {
                return Err(format!("mais de {MAX_FILES} arquivos"));
            }
        }
    }
    Ok(())
}

fn has_extension(path: &str, wanted: &[&str]) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|e| wanted.iter().any(|w| e.eq_ignore_ascii_case(w)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    api: u32,
    #[serde(default = "default_main")]
    main: Vec<String>,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    permissions: BTreeSet<Permission>,
    #[serde(default)]
    config: toml::Table,
}

fn default_main() -> Vec<String> {
    vec!["server/main.js".into()]
}

fn parse_native(folder: &str, text: &str) -> Result<Manifest, String> {
    let raw: RawManifest = toml::from_str(text).map_err(|e| format!("mod.toml inválido: {e}"))?;
    let simple = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let valid = raw.id.len() <= MAX_ID
        && raw.id.starts_with(simple)
        && raw.id.chars().all(|c| simple(c) || c == '-' || c == '_');
    if !valid {
        return Err(format!(
            "id \"{}\" inválido: use letras minúsculas sem acento, números, - e _ (até {MAX_ID})",
            raw.id
        ));
    }
    same_folder(folder, &raw.id)?;
    if raw.api != API_VERSION {
        return Err(format!(
            "o mod pede a versão {} da API; este servidor tem a {API_VERSION}",
            raw.api
        ));
    }
    Ok(Manifest {
        name: label(&raw.name, 64),
        version: label(&raw.version, 32),
        author: label(&raw.author, 64),
        description: label(&raw.description, 300),
        format: Format::Native,
        main: scripts(&raw.main)?,
        dependencies: raw
            .dependencies
            .into_iter()
            .map(|id| Dependency {
                id,
                optional: false,
            })
            .collect(),
        permissions: raw.permissions,
        config: to_json(toml::Value::Table(raw.config)),
        exports: Vec::new(),
        warnings: Vec::new(),
        id: raw.id,
    })
}

/// Recurso com `package.json`: só o que interessa ao servidor. O resto vira aviso.
fn parse_compat(folder: &str, text: &str) -> Result<Manifest, String> {
    let package: Map<String, Value> =
        serde_json::from_str(text).map_err(|e| format!("package.json inválido: {e}"))?;
    let Some(block) = package.get("mafiahub").and_then(Value::as_object) else {
        return Err("package.json sem o bloco \"mafiahub\"".into());
    };
    let text_of = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_owned();
    let id = text_of(package.get("name"));
    let simple = |c: char| c.is_ascii_alphanumeric();
    if id.len() > MAX_ID
        || !id.starts_with(simple)
        || !id.chars().all(|c| simple(c) || "-_.".contains(c))
    {
        return Err(format!("\"name\" inválido no package.json: \"{id}\""));
    }
    same_folder(folder, &id)?;

    let strings = |field: &str| -> Result<Vec<String>, String> {
        match block.get(field) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::String(one)) => Ok(vec![one.clone()]),
            Some(Value::Array(list)) => list
                .iter()
                .map(|v| v.as_str().map(str::to_owned))
                .collect::<Option<_>>()
                .ok_or_else(|| format!("mafiahub.{field} deve ser uma lista de textos")),
            Some(_) => Err(format!("mafiahub.{field} deve ser uma lista de textos")),
        }
    };
    let mut main = strings("sharedScripts")?;
    for field in ["server", "serverScripts"] {
        main.extend(strings(field)?);
    }

    let mut warnings = Vec::new();
    let mut client = Vec::new();
    for field in ["clientScripts", "client", "files", "clientFiles"] {
        client.extend(strings(field)?);
    }
    if !client.is_empty() {
        warnings.push(format!(
            "ignorados, são do cliente: {}",
            label(&client.join(", "), 200)
        ));
    }
    let mut dependencies = Vec::new();
    for dep in block
        .get("resourceDependencies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (name, optional) = match dep {
            Value::String(name) => (name.clone(), false),
            dep => {
                let name = text_of(dep.get("name"));
                if name.is_empty() {
                    return Err("mafiahub.resourceDependencies tem um item sem \"name\"".into());
                }
                if dep.get("version").is_some() {
                    warnings.push(format!("a versão de \"{name}\" não é conferida"));
                }
                let optional = dep.get("optional").and_then(Value::as_bool);
                (name, optional.unwrap_or(false))
            }
        };
        dependencies.push(Dependency { id: name, optional });
    }
    let author = package.get("author");
    let name = text_of(package.get("displayName"));
    Ok(Manifest {
        name: if name.is_empty() {
            id.clone()
        } else {
            label(&name, 64)
        },
        version: label(&text_of(package.get("version")), 32),
        author: label(&text_of(author.and_then(|a| a.get("name")).or(author)), 64),
        description: label(&text_of(package.get("description")), 300),
        format: Format::Compat,
        main: scripts(&main)?,
        dependencies,
        permissions: BTreeSet::new(),
        config: Value::Null,
        exports: strings("exports")?,
        warnings,
        id,
    })
}

fn same_folder(folder: &str, id: &str) -> Result<(), String> {
    if folder == id {
        Ok(())
    } else {
        Err(format!("a pasta precisa se chamar \"{id}\", igual ao mod"))
    }
}

/// Texto de uma linha, para a lista do painel.
fn label(text: &str, max: usize) -> String {
    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
    clean.trim().chars().take(max).collect()
}

fn scripts(paths: &[String]) -> Result<Vec<String>, String> {
    paths
        .iter()
        .map(|path| {
            if has_extension(path, &["ts", "mts", "cts", "tsx"]) {
                return Err(format!("\"{path}\": compile o TypeScript para .js"));
            }
            let clean = normalize("", path)
                .ok_or_else(|| format!("\"{path}\" aponta para fora da pasta do mod"))?;
            if has_extension(&clean, &["js", "cjs"]) {
                Ok(clean)
            } else {
                Err(format!("\"{path}\" não é um arquivo .js"))
            }
        })
        .collect()
}

/// TOML → JSON. Datas viram texto.
fn to_json(value: toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(n) => n.into(),
        toml::Value::Float(n) => n.into(),
        toml::Value::Boolean(b) => b.into(),
        toml::Value::Datetime(d) => Value::String(d.to_string()),
        toml::Value::Array(list) => list.into_iter().map(to_json).collect(),
        toml::Value::Table(table) => table.into_iter().map(|(k, v)| (k, to_json(v))).collect(),
    }
}

/// Junta `path` à pasta `base`. `None` se sair da pasta do mod.
fn normalize(base: &str, path: &str) -> Option<String> {
    if path.starts_with(['/', '\\']) || path.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Arquivo que `require(spec)` quer dizer, chamado de dentro de `from` (vazio = raiz do mod).
pub fn resolve(files: &BTreeMap<String, String>, from: &str, spec: &str) -> Result<String, String> {
    let relative = spec.split(['/', '\\']).next();
    if !matches!(relative, Some("." | "..")) {
        return Err(format!(
            "require(\"{spec}\"): só dá para carregar arquivos do próprio mod, com caminho relativo \
             (\"./arquivo\")"
        ));
    }
    let dir = from.rsplit_once('/').map_or("", |(dir, _)| dir);
    let path =
        normalize(dir, spec).ok_or_else(|| format!("require(\"{spec}\") sai da pasta do mod"))?;
    ["", ".js", ".cjs", ".json", "/index.js"]
        .iter()
        .map(|end| format!("{path}{end}"))
        .map(|p| p.trim_start_matches('/').to_owned())
        .find(|p| files.contains_key(p))
        .ok_or_else(|| format!("require(\"{spec}\"): o arquivo não existe"))
}

/// Ordem de carga (dependências antes; empate, alfabética) e os que não podem carregar, com o
/// motivo. `unavailable` = mods que existem mas não vão rodar, e por quê.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub order: Vec<String>,
    pub blocked: BTreeMap<String, String>,
}

pub fn plan(
    mods: &BTreeMap<String, &Manifest>,
    unavailable: &BTreeMap<String, &'static str>,
) -> Plan {
    let mut plan = Plan::default();
    for id in mods.keys() {
        let _ = visit(id, mods, unavailable, &mut Vec::new(), &mut plan);
    }
    plan
}

/// Ids do ciclo encontrado, para todos os participantes receberem a mesma explicação.
type Cycle = Vec<String>;

fn visit(
    id: &str,
    mods: &BTreeMap<String, &Manifest>,
    unavailable: &BTreeMap<String, &'static str>,
    path: &mut Vec<String>,
    plan: &mut Plan,
) -> Result<(), Option<Cycle>> {
    if plan.blocked.contains_key(id) {
        return Err(None);
    }
    if plan.order.iter().any(|done| done == id) {
        return Ok(());
    }
    if let Some(start) = path.iter().position(|p| p == id) {
        let mut cycle = path[start..].to_vec();
        cycle.push(id.to_owned());
        return Err(Some(cycle));
    }
    let Some(manifest) = mods.get(id) else {
        return Err(None);
    };
    path.push(id.to_owned());
    let mut result = Ok(());
    for dep in &manifest.dependencies {
        let Err(cycle) = visit(&dep.id, mods, unavailable, path, plan) else {
            continue;
        };
        let in_cycle = cycle.as_ref().is_some_and(|c| c.iter().any(|m| m == id));
        if dep.optional && !in_cycle {
            continue;
        }
        let why = match &cycle {
            Some(c) if in_cycle => format!("dependência circular: {}", c.join(" → ")),
            _ if mods.contains_key(&dep.id) => {
                format!("depende de \"{}\", que não pode carregar", dep.id)
            }
            _ => match unavailable.get(&dep.id) {
                Some(why) => format!("depende de \"{}\", que {why}", dep.id),
                None => format!("depende de \"{}\", que não está instalado", dep.id),
            },
        };
        plan.blocked.insert(id.to_owned(), why);
        result = Err(cycle);
        break;
    }
    path.pop();
    if result.is_ok() {
        plan.order.push(id.to_owned());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const NATIVE: &str = r#"
        id = "placar"
        name = "Placar"
        version = "1.2.0"
        api = 1
        dependencies = ["base"]
        permissions = ["chat", "players.kick"]
        [config]
        limite = 3
        inicio = 2026-01-02
        casas = ["a", "b"]
    "#;

    #[test]
    fn native_manifest_is_validated() {
        let m = parse_native("placar", NATIVE).unwrap();
        assert_eq!(m.main, ["server/main.js"]);
        assert_eq!(m.dependencies[0].id, "base");
        assert_eq!(
            m.permissions,
            BTreeSet::from([Permission::Chat, Permission::PlayersKick])
        );
        assert_eq!(
            m.config,
            serde_json::json!({"limite": 3, "inicio": "2026-01-02", "casas": ["a", "b"]})
        );

        let refused = |from: &str, to: &str| {
            let text = NATIVE.replace(from, to);
            assert_ne!(text, NATIVE);
            parse_native("placar", &text).unwrap_err()
        };
        assert!(refused("\"players.kick\"", "\"disco\"").contains("permissão desconhecida"));
        assert!(refused("api = 1", "api = 2").contains("versão 2 da API"));
        assert!(refused("\"placar\"", "\"outro\"").contains("a pasta precisa se chamar \"outro\""));
        assert!(refused("\"placar\"", "\"Placar!\"").contains("inválido"));
        assert!(refused("api = 1", "api = 1\ncor = 2").contains("cor"));
        let main = |path: &str| refused("api = 1", &format!("api = 1\nmain = ['{path}']"));
        assert!(main("../fora.js").contains("fora da pasta"));
        assert!(main("C:/fora.js").contains("fora da pasta"));
        assert!(main("a.ts").contains("TypeScript"));
        assert!(main("a.txt").contains(".js"));
    }

    #[test]
    fn compat_manifest_keeps_only_the_server_side() {
        let m = parse_compat(
            "placar-lib",
            r#"{
                "name": "placar-lib", "version": "2.0.0", "author": { "name": "Luna" },
                "mafiahub": {
                    "sharedScripts": ["shared/util.js"],
                    "serverScripts": ["server/main.js"],
                    "clientScripts": ["client/main.js"],
                    "resourceDependencies": [
                        "base", { "name": "extra", "version": "^1.0.0", "optional": true }
                    ],
                    "exports": ["somar"]
                }
            }"#,
        )
        .unwrap();
        assert_eq!(m.main, ["shared/util.js", "server/main.js"]);
        assert_eq!(m.author, "Luna");
        assert!(m.permissions.is_empty(), "só o dono libera");
        assert!(!m.dependencies[0].optional && m.dependencies[1].optional);
        assert_eq!(m.exports, ["somar"]);
        assert_eq!(m.warnings.len(), 2, "{:?}", m.warnings);

        let refused = |text| parse_compat("x", text).unwrap_err();
        assert!(refused(r#"{"name": "x"}"#).contains("mafiahub"));
        assert!(refused(r#"{"name": "y", "mafiahub": {}}"#).contains("\"y\""));
        assert!(refused(r#"{"name": "x", "mafiahub": {"server": 3}}"#).contains("lista"));
        assert!(refused("{").contains("inválido"));
    }

    #[test]
    fn require_stays_inside_the_mod() {
        let files = ["server/main.js", "server/lib/index.js", "dados.json"]
            .map(|f| (f.to_owned(), String::new()))
            .into();
        let go = |from, spec| resolve(&files, from, spec);
        assert_eq!(go("", "./server/main").unwrap(), "server/main.js");
        assert_eq!(
            go("server/main.js", "./lib").unwrap(),
            "server/lib/index.js"
        );
        assert_eq!(
            go("server/lib/index.js", "../../dados").unwrap(),
            "dados.json"
        );
        assert!(
            go("server/main.js", "../../x")
                .unwrap_err()
                .contains("sai da")
        );
        assert!(
            go("server/main.js", "./nada")
                .unwrap_err()
                .contains("não existe")
        );
        for outside in ["fs", "node:fs", "/etc/passwd", "C:/x.js", ""] {
            assert!(
                go("", outside).unwrap_err().contains("relativo"),
                "{outside}"
            );
        }
    }

    fn manifest(id: &str, deps: &[&str]) -> Manifest {
        let list: Vec<_> = deps.iter().map(|d| format!("\"{d}\"")).collect();
        let text = format!(
            "id = '{id}'\nname = 'x'\nversion = '1'\napi = 1\ndependencies = [{}]",
            list.join(",")
        );
        parse_native(id, &text).unwrap()
    }

    #[test]
    fn dependencies_set_the_order_and_problems_are_explained() {
        let all = [
            manifest("a", &["z"]),
            manifest("b", &[]),
            manifest("z", &["b"]),
            manifest("c1", &["c2"]),
            manifest("c2", &["c3"]),
            manifest("c3", &["c1"]),
            manifest("d", &["c1"]),
            manifest("e", &["sumido"]),
            manifest("f", &["off"]),
        ];
        let mods = all.iter().map(|m| (m.id.clone(), m)).collect();
        let plan = plan(&mods, &BTreeMap::from([("off".into(), "está desligado")]));
        assert_eq!(plan.order, ["b", "z", "a"]);
        let why = |id: &str| plan.blocked[id].as_str();
        for id in ["c1", "c2", "c3"] {
            assert_eq!(why(id), "dependência circular: c1 → c2 → c3 → c1");
        }
        assert!(why("d").contains("\"c1\", que não pode carregar"));
        assert!(why("e").contains("não está instalado"));
        assert!(why("f").contains("está desligado"));
    }

    #[test]
    fn folders_are_scanned_and_bad_ones_listed() {
        let dir = std::env::temp_dir().join(format!("arcantia-mods-scan-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("placar/mod.toml", NATIVE);
        write("placar/server/main.js", "\u{feff}1");
        write("placar/node_modules/x/index.js", "não entra");
        write("placar/LEIA.txt", "não entra");
        write("vazio/nada.txt", "");
        write(
            "semscript/mod.toml",
            &NATIVE.replace("\"placar\"", "\"semscript\""),
        );
        let package = r#"{"name": "velho", "mafiahub": {"serverScripts": "main.js"}}"#;
        write("velho/package.json", package);
        write("velho/main.js", "");

        let found = scan(&dir, false).unwrap();
        let files = &found["placar"].as_ref().unwrap().files;
        assert_eq!(files.len(), 1);
        assert_eq!(files["server/main.js"], "1");
        let error = |id: &str| found[id].as_ref().unwrap_err().as_str();
        assert!(error("vazio").contains("falta o mod.toml"));
        assert!(error("semscript").contains("\"server/main.js\" não existe"));
        assert!(error("velho").contains("compat = true"));
        assert!(scan(&dir, true).unwrap()["velho"].is_ok());
        assert!(scan(&dir.join("sumiu"), true).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
