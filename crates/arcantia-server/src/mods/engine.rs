//! Um mod em execução: runtime do QuickJS isolado, com limite de tempo, memória e pilha.
//!
//! O script só enxerga o que `js/api.js` expõe, e tudo sai por [`HostFn`]. Não há disco, rede nem
//! processos. Vive na thread dos mods (nada aqui é `Send`).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::context::EvalOptions;
use rquickjs::{CaughtError, Context, Ctx, Exception, Function, Object, Persistent, Runtime};
use serde_json::json;

use super::manifest::{Format, Source};

const API_JS: &str = include_str!("js/api.js");
const COMPAT_JS: &str = include_str!("js/compat.js");
/// Pilha de um script. Uma chamada entre mods usa a de cada um, na mesma thread: ver
/// [`THREAD_STACK`] e [`MAX_NESTED_CALLS`].
const JS_STACK: usize = 512 * 1024;
/// Chamadas de um mod para outro, uma dentro da outra.
pub const MAX_NESTED_CALLS: usize = 8;
/// Pilha da thread dos mods: com folga para [`MAX_NESTED_CALLS`] runtimes.
pub const THREAD_STACK: usize = 16 * 1024 * 1024;

/// Sem memória nem para criar o erro, o QuickJS lança `null`. `js/api.js` usa o mesmo texto.
const OUT_OF_MEMORY: &str =
    "memória esgotada: limite em memory_mb, na seção [mods] (ou o script fez \"throw null\")";

/// Pedido do script: operação e argumentos em JSON; devolve JSON (ou vazio) ou o erro a lançar.
pub type HostFn = Box<dyn Fn(&str, &str) -> Result<String, String>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Interrompido por passar do limite de tempo.
    Timeout,
    Error(String),
}

/// Prazo do evento em andamento, comum a todos os mods que participam dele.
#[derive(Debug, Clone)]
pub struct Deadline(Rc<Cell<Instant>>);

impl Deadline {
    pub fn new() -> Self {
        Self(Rc::new(Cell::new(Instant::now())))
    }

    pub fn start(&self, limit: Duration) {
        self.0.set(Instant::now() + limit);
    }

    /// Desconta uma espera que não é culpa do script.
    pub fn extend(&self, by: Duration) {
        self.0.set(self.0.get() + by);
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.0.get()
    }
}

pub struct Script {
    // A ordem importa: o QuickJS exige que os valores guardados morram antes do runtime.
    dispatch: Persistent<Function<'static>>,
    context: Context,
    _runtime: Runtime,
    /// O último evento foi interrompido.
    interrupted: Rc<Cell<bool>>,
}

impl std::fmt::Debug for Script {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Script").finish_non_exhaustive()
    }
}

impl Script {
    /// Prepara o runtime e a API. Não executa o mod ainda: isso é `call("run", ...)`.
    pub fn new(
        source: &Source,
        memory_bytes: usize,
        deadline: &Deadline,
        host: HostFn,
    ) -> Result<Self, String> {
        let engine = |e: rquickjs::Error| format!("motor de scripts: {e}");
        let runtime = Runtime::new().map_err(engine)?;
        runtime.set_memory_limit(memory_bytes);
        runtime.set_max_stack_size(JS_STACK);
        let interrupted = Rc::new(Cell::new(false));
        runtime.set_interrupt_handler(Some(Box::new({
            let (deadline, interrupted) = (deadline.clone(), interrupted.clone());
            move || {
                let stop = deadline.expired();
                if stop {
                    interrupted.set(true);
                }
                stop
            }
        })));
        let context = Context::full(&runtime).map_err(engine)?;
        let files: BTreeMap<_, _> = source
            .files
            .iter()
            .filter(|(path, _)| !path.ends_with(".json"))
            .map(|(path, text)| (path.clone(), text.clone()))
            .collect();
        let m = &source.manifest;
        let boot = json!({
            "id": m.id,
            "version": m.version,
            "config": m.config,
            "native": m.format == Format::Native,
        });
        let dispatch = context.with(|ctx| {
            install(&ctx, host, files, &boot.to_string(), m.format).map_err(|e| describe(&ctx, e))
        })?;
        Ok(Self {
            dispatch,
            context,
            _runtime: runtime,
            interrupted,
        })
    }

    /// Entrega um evento ao script e esvazia a fila de promessas. O prazo já está correndo
    /// ([`Deadline::start`]). Nunca entra em pânico.
    pub fn call(&self, kind: &str, payload: &str) -> Result<String, Failure> {
        self.interrupted.set(false);
        let run = || {
            self.context.with(|ctx| {
                let out = self
                    .dispatch
                    .clone()
                    .restore(&ctx)
                    .and_then(|f| f.call::<_, String>((kind, payload)))
                    .map_err(|e| describe(&ctx, e));
                let mut jobs = Ok(());
                // Cada erro interrompe a fila uma vez; os demais trabalhos continuam.
                while let Err(e) = ctx.drain_jobs() {
                    let why = e.into_value(&ctx).map(|v| format!("{v:?}"));
                    jobs = Err(why.unwrap_or_else(|e| e.to_string()));
                    if self.interrupted.get() {
                        break;
                    }
                }
                jobs.and(out)
            })
        };
        let out = catch_unwind(AssertUnwindSafe(run))
            .unwrap_or_else(|_| Err("falha interna do motor de scripts".into()));
        if self.interrupted.get() {
            return Err(Failure::Timeout);
        }
        match out {
            Ok(text) => match text.strip_prefix('!') {
                Some(error) => Err(Failure::Error(error.to_owned())),
                None => Ok(text.strip_prefix('=').unwrap_or_default().to_owned()),
            },
            Err(error) => Err(Failure::Error(error)),
        }
    }
}

fn describe<'js>(ctx: &Ctx<'js>, error: rquickjs::Error) -> String {
    match CaughtError::from_error(ctx, error) {
        CaughtError::Exception(e) => e.message().unwrap_or_else(|| "erro sem mensagem".into()),
        CaughtError::Value(v) if v.is_null() => OUT_OF_MEMORY.into(),
        CaughtError::Value(v) => format!("{v:?}"),
        CaughtError::Error(e) => e.to_string(),
    }
}

fn eval<'js>(ctx: &Ctx<'js>, name: &str, source: &str) -> rquickjs::Result<Function<'js>> {
    let mut options = EvalOptions::default();
    options.strict = false;
    options.filename = Some(name.to_owned());
    ctx.eval_with_options(source, options)
}

fn install<'js>(
    ctx: &Ctx<'js>,
    host: HostFn,
    files: BTreeMap<String, String>,
    boot: &str,
    format: Format,
) -> rquickjs::Result<Persistent<Function<'static>>> {
    let raw_host = Function::new(ctx.clone(), move |op: String, args: String| {
        match host(&op, &args) {
            Ok(out) => format!("={out}"),
            Err(why) => format!("!{why}"),
        }
    })?;
    let compile = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, path: String| -> rquickjs::Result<Function<'js>> {
            let Some(text) = files.get(&path) else {
                return Err(Exception::throw_message(&ctx, "o arquivo não existe"));
            };
            let text = if text.starts_with("#!") {
                format!("//{text}")
            } else {
                text.clone()
            };
            // Tudo na primeira linha, para os números de linha dos erros baterem com o arquivo.
            let wrapped = format!(
                "(function (exports, require, module, __filename, __dirname) {{{text}\n}})"
            );
            eval(&ctx, &path, &wrapped)
        },
    )?;
    let api = eval(ctx, "arcantia:api", API_JS)?;
    let parts: Object<'js> = api.call((raw_host, compile, ctx.json_parse(boot)?))?;
    if format == Format::Compat {
        let layer = eval(ctx, "arcantia:compat", COMPAT_JS)?;
        let _: () = layer.call((parts.get::<_, Object<'js>>("kit")?,))?;
    }
    let dispatch: Function<'js> = parts.get("dispatch")?;
    Ok(Persistent::save(ctx, dispatch))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::mods::manifest::Manifest;

    type Calls = Rc<RefCell<Vec<(String, String)>>>;

    /// Mod de um arquivo só, com `arcantia.x` respondendo vazio e anotando os pedidos.
    fn script(code: &str) -> (Script, Deadline, Calls) {
        let source = Source {
            manifest: Manifest {
                id: "teste".into(),
                name: String::new(),
                version: String::new(),
                author: String::new(),
                description: String::new(),
                format: Format::Native,
                main: vec!["main.js".into()],
                dependencies: Vec::new(),
                permissions: Default::default(),
                config: serde_json::Value::Null,
                exports: Vec::new(),
                warnings: Vec::new(),
            },
            files: BTreeMap::from([("main.js".into(), code.into())]),
        };
        let calls = Calls::default();
        let deadline = Deadline::new();
        let log = calls.clone();
        let host: HostFn = Box::new(move |op, args| {
            log.borrow_mut().push((op.into(), args.into()));
            match op {
                "resolve" => Ok("\"main.js\"".into()),
                _ => Ok(String::new()),
            }
        });
        deadline.start(Duration::from_secs(5));
        let s = Script::new(&source, 8 << 20, &deadline, host).unwrap();
        (s, deadline, calls)
    }

    fn run(code: &str) -> (Result<String, Failure>, Calls) {
        let (s, _, calls) = script(code);
        (s.call("run", r#"{"main":["main.js"]}"#), calls)
    }

    fn error(result: Result<String, Failure>) -> String {
        match result {
            Err(Failure::Error(e)) => e,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn endless_loops_are_cut_even_inside_catch_and_promises() {
        for code in [
            "while (true) {}",
            "while (true) { try { while (true) {} } catch {} }",
            // Do not retain an unresolved promise chain: this tests time, not memory exhaustion.
            "const f = () => { Promise.resolve().then(f, f); }; f();",
            "(async () => { while (true) await 0; })();",
            "/(a+)+$/.test('a'.repeat(60) + 'b')",
        ] {
            let (s, deadline, _) = script(code);
            deadline.start(Duration::from_millis(50));
            let start = Instant::now();
            let out = s.call("run", r#"{"main":["main.js"]}"#);
            assert_eq!(out, Err(Failure::Timeout), "{code}");
            assert!(start.elapsed() < Duration::from_secs(2), "{code}");
        }
    }

    #[test]
    fn memory_and_stack_are_limited() {
        let (out, _) = run("const l = []; while (true) l.push(new Array(1000).fill(1));");
        let e = error(out);
        assert!(e == OUT_OF_MEMORY || e.contains("out of memory"), "{e}");
        let (out, _) = run("const f = () => f() + 1; f();");
        let e = error(out);
        assert!(e.contains("stack"), "{e}");
        let (out, _) = run("'x'.repeat(1 << 29)");
        assert!(out.is_err());
    }

    #[test]
    fn there_is_nothing_besides_the_api() {
        let names = "['process','Buffer','fetch','std','os','Deno','WebSocket','XMLHttpRequest']";
        let (out, calls) = run(&format!(
            "arcantia.log({names}.filter((n) => n in globalThis).length, typeof arcantia.players.get)"
        ));
        assert_eq!(out, Ok(String::new()));
        let calls = calls.borrow();
        assert_eq!(
            calls.last().unwrap().1,
            r#"{"level":"info","text":"0 function"}"#
        );
    }

    #[test]
    fn errors_name_the_file_and_line() {
        let (out, _) = run("\nfunction quebra() {\n  nada.x;\n}\nquebra();");
        let e = error(out);
        assert!(e.starts_with("ReferenceError: nada is not defined"), "{e}");
        assert!(e.contains("quebra (main.js:3:"), "{e}");
        assert!(!e.contains("arcantia:"), "{e}");
        assert!(error(run("const = 1;").0).contains("SyntaxError"));
        let promised = run("arcantia.on('modStop', async () => { throw new Error('tarde'); })");
        assert_eq!(promised.0, Ok(String::new()));
    }

    #[test]
    fn a_failing_handler_does_not_stop_the_others() {
        let (s, _, calls) = script(
            "arcantia.on('levelUp', () => { throw new Error('um'); });
             arcantia.once('levelUp', async () => { throw new Error('dois'); });
             arcantia.on('levelUp', (n) => arcantia.log('ouvi', n));",
        );
        s.call("run", r#"{"main":["main.js"]}"#).unwrap();
        calls.borrow_mut().clear();
        for _ in 0..2 {
            s.call("event", r#"{"name":"levelUp","args":[7]}"#).unwrap();
        }
        let calls = calls.borrow();
        let count = |text: &str| calls.iter().filter(|(_, a)| a.contains(text)).count();
        assert_eq!((count("um"), count("dois"), count("ouvi 7")), (2, 1, 2));
    }
}
