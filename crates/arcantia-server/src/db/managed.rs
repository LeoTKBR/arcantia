//! MySQL **gerenciado**: o servidor inicia, configura e encerra o próprio MySQL.
//!
//! Na primeira execução:
//! 1. gera senhas aleatórias e grava `data/mysql/credentials.toml`;
//! 2. inicializa o diretório de dados (`mysqld --initialize-insecure --init-file=...`), e o
//!    script cria o banco `arcantia`, o usuário `arcantia` e troca a senha do `root`;
//! 3. apaga o script (ele continha as senhas).
//!
//! Em toda execução: escolhe uma porta livre a partir de `database.port`, sobe o `mysqld` só
//! em `127.0.0.1` (nunca exposto na rede) e espera aceitar conexões. No Windows o processo
//! fica num *Job Object* com "matar ao fechar": se o servidor cair, o MySQL cai junto.
//! No desligamento normal usamos `SHUTDOWN` (InnoDB fecha limpo).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use sqlx::ConnectOptions;
use sqlx::mysql::{MySqlConnectOptions, MySqlSslMode};
use tokio::process::{Child, Command};
use tracing::{info, warn};

use crate::config::DatabaseConfig;

const DATABASE: &str = "arcantia";
const USER: &str = "arcantia";
/// Quantas portas tentar a partir de `database.port`.
const PORT_ATTEMPTS: u16 = 20;
const READY_TIMEOUT: Duration = Duration::from_secs(90);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(30);

#[cfg(windows)]
const MYSQLD: &str = "mysqld.exe";
#[cfg(not(windows))]
const MYSQLD: &str = "mysqld";

/// MySQL de desenvolvimento preparado pelo `build.bat` (Windows) ou `build.sh` (Linux).
#[cfg(windows)]
const DEV_RUNTIME: [&str; 4] = ["builds", "cache", "mysql", "runtime"];
#[cfg(not(windows))]
const DEV_RUNTIME: [&str; 4] = ["builds", "cache", "mysql-linux", "runtime"];

#[cfg(windows)]
const PACKAGE_HINT: &str = "Use o pacote gerado pelo build.bat (pasta server\\mysql)";
#[cfg(not(windows))]
const PACKAGE_HINT: &str = "Use o pacote gerado pelo build.sh (pasta mysql/)";

#[cfg(windows)]
const INIT_HINT: &str = "Se aparecer erro de DLL, instale o \"Microsoft Visual C++ Redistributable \
                         2015-2022 (x64)\".";
#[cfg(not(windows))]
const INIT_HINT: &str = "Confira se libaio e libnuma estão instaladas (veja o LEIA-ME.txt) e se o \
                         servidor não está rodando como root (o mysqld se recusa).";

/// `<base>/builds/cache/mysql[-linux]/runtime`.
fn dev_runtime(base: &Path) -> PathBuf {
    DEV_RUNTIME
        .iter()
        .fold(base.to_path_buf(), |p, c| p.join(c))
}

/// Senhas do MySQL gerenciado (`data/mysql/credentials.toml`).
#[derive(Clone, Serialize, Deserialize)]
struct Credentials {
    user: String,
    password: String,
    root_password: String,
    database: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("user", &self.user)
            .field("database", &self.database)
            .finish_non_exhaustive()
    }
}

/// Processo do MySQL em execução.
#[derive(Debug)]
pub struct ManagedMySql {
    child: Child,
    pub port: u16,
    pub base_dir: PathBuf,
    options: MySqlConnectOptions,
    #[cfg(windows)]
    _job: Option<job::KillOnCloseJob>,
}

impl ManagedMySql {
    /// Localiza, inicializa (se preciso) e inicia o MySQL. Retorna também as opções de conexão
    /// do usuário da aplicação.
    pub async fn start(config: &DatabaseConfig, data_dir: &Path) -> anyhow::Result<Self> {
        // O mysqld resolve caminhos relativos a partir do próprio basedir: tudo absoluto.
        let base_dir = std::path::absolute(locate_base_dir(config.mysql_dir.as_deref())?)?;
        let mysqld = base_dir.join("bin").join(MYSQLD);
        let root = std::path::absolute(data_dir)?.join("mysql");
        let datadir = root.join("data");
        let logs = root.join("logs");
        std::fs::create_dir_all(&logs)?;
        let credentials_path = root.join("credentials.toml");

        let credentials = if is_initialized(&datadir) {
            read_credentials(&credentials_path)?
        } else {
            initialize(&mysqld, &base_dir, &datadir, &logs, &credentials_path).await?
        };

        let port = free_port(config.port)?;
        if port != config.port {
            warn!(
                configurada = config.port,
                usada = port,
                "porta do MySQL ocupada; usando a próxima livre"
            );
        }
        let error_log = logs.join("mysql.err");
        let mut cmd = Command::new(&mysqld);
        cmd.arg("--no-defaults")
            .arg(format!("--basedir={}", base_dir.display()))
            .arg(format!("--datadir={}", datadir.display()))
            .arg(format!("--port={port}"))
            .arg("--bind-address=127.0.0.1")
            .arg("--mysqlx=OFF")
            .arg("--character-set-server=utf8mb4")
            .arg("--max-connections=200")
            .arg(format!("--log-error={}", error_log.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let child = cmd
            .spawn()
            .with_context(|| format!("não foi possível iniciar {}", mysqld.display()))?;

        #[cfg(windows)]
        let job = match job::KillOnCloseJob::assign(&child) {
            Ok(j) => Some(j),
            Err(e) => {
                warn!(
                    "Job Object indisponível ({e:#}); se o servidor travar, encerre o mysqld manualmente"
                );
                None
            }
        };

        let options = MySqlConnectOptions::new()
            .host("127.0.0.1")
            .port(port)
            .username(&credentials.user)
            .password(&credentials.password)
            .database(&credentials.database)
            // TLS até no localhost: o caching_sha2_password exige canal seguro (ou RSA).
            .ssl_mode(MySqlSslMode::Required)
            .disable_statement_logging();

        let mut mysql = Self {
            child,
            port,
            base_dir,
            options,
            #[cfg(windows)]
            _job: job,
        };
        mysql.wait_ready(&error_log).await?;
        info!(port, "MySQL gerenciado pronto (somente 127.0.0.1)");
        Ok(mysql)
    }

    /// Opções de conexão do usuário da aplicação.
    pub fn connect_options(&self) -> MySqlConnectOptions {
        self.options.clone()
    }

    async fn wait_ready(&mut self, error_log: &Path) -> anyhow::Result<()> {
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                bail!(
                    "o MySQL encerrou ao iniciar ({status}). Últimas linhas de {}:\n{}",
                    error_log.display(),
                    log_tail(error_log, 15)
                );
            }
            match self.options.connect().await {
                Ok(conn) => {
                    let _ = sqlx::Connection::close(conn).await;
                    return Ok(());
                }
                Err(e) if started.elapsed() > READY_TIMEOUT => {
                    bail!(
                        "o MySQL não aceitou conexões em {}s: {e}\n{}",
                        READY_TIMEOUT.as_secs(),
                        log_tail(error_log, 15)
                    );
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(300)).await,
            }
        }
    }

    /// Encerra o MySQL de forma limpa (`SHUTDOWN`), ou à força se não responder.
    pub async fn shutdown(mut self) {
        // `SHUTDOWN` não pode ir como comando preparado (o MySQL recusa com o erro 1295): por
        // isso `raw_sql`, que usa o protocolo de texto.
        let graceful = async {
            let mut conn = self.options.connect().await?;
            sqlx::raw_sql("SHUTDOWN").execute(&mut conn).await?;
            Ok::<_, sqlx::Error>(())
        };
        let wait = match graceful.await {
            Ok(()) => SHUTDOWN_TIMEOUT,
            Err(e) => {
                // A conexão pode cair no meio da resposta justamente porque o servidor está
                // encerrando: espera um pouco antes de matar.
                warn!("SHUTDOWN do MySQL respondeu com erro ({e}); aguardando o processo");
                Duration::from_secs(5)
            }
        };
        match tokio::time::timeout(wait, self.child.wait()).await {
            Ok(_) => info!("MySQL encerrado"),
            Err(_) => {
                warn!(
                    "MySQL não encerrou em {}s; forçando",
                    SHUTDOWN_TIMEOUT.as_secs()
                );
                let _ = self.child.kill().await;
            }
        }
    }
}

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Pastas onde procurar o MySQL, em ordem.
pub fn candidate_dirs(configured: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = configured {
        out.push(dir.to_path_buf());
        return out;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        out.push(exe_dir.join("mysql"));
        // Desenvolvimento: builds/target/<perfil>/arcantia-server(.exe) → <repo>/builds/cache/mysql*/runtime
        for ancestor in exe_dir.ancestors().skip(1).take(4) {
            out.push(dev_runtime(ancestor));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        out.push(cwd.join("mysql"));
        out.push(dev_runtime(&cwd));
    }
    out
}

fn locate_base_dir(configured: Option<&Path>) -> anyhow::Result<PathBuf> {
    let candidates = candidate_dirs(configured);
    candidates
        .iter()
        .find(|d| d.join("bin").join(MYSQLD).is_file())
        .cloned()
        .with_context(|| {
            let list: Vec<String> = candidates.iter().map(|p| format!("  {}", p.display())).collect();
            format!(
                "MySQL não encontrado. Procurado em:\n{}\n{PACKAGE_HINT}, defina database.mysql_dir \
                 ou use database.mode = \"external\".",
                list.join("\n")
            )
        })
}

fn is_initialized(datadir: &Path) -> bool {
    datadir.join("mysql.ibd").is_file()
}

fn read_credentials(path: &Path) -> anyhow::Result<Credentials> {
    let text = std::fs::read_to_string(path).with_context(|| {
        format!(
            "{} não encontrado, mas o banco já existe. Restaure o arquivo do backup ou apague a \
             pasta data/mysql para recriar o banco (APAGA TODAS AS CONTAS).",
            path.display()
        )
    })?;
    toml::from_str(&text).with_context(|| format!("{} inválido", path.display()))
}

async fn initialize(
    mysqld: &Path,
    base_dir: &Path,
    datadir: &Path,
    logs: &Path,
    credentials_path: &Path,
) -> anyhow::Result<Credentials> {
    info!("primeira execução: criando o banco de dados MySQL (leva alguns segundos)...");
    if datadir.exists() {
        // Inicialização anterior interrompida: o mysqld exige diretório vazio.
        std::fs::remove_dir_all(datadir)
            .with_context(|| format!("não foi possível limpar {}", datadir.display()))?;
    }
    let credentials = Credentials {
        user: USER.into(),
        password: crate::security::auth::random_password(32)?,
        root_password: crate::security::auth::random_password(32)?,
        database: DATABASE.into(),
    };
    std::fs::write(credentials_path, toml::to_string_pretty(&credentials)?)
        .with_context(|| format!("não foi possível gravar {}", credentials_path.display()))?;

    let init_sql = logs.with_file_name("init.sql");
    std::fs::write(&init_sql, init_script(&credentials))?;
    let init_log = logs.join("init.err");
    let mut cmd = Command::new(mysqld);
    cmd.arg("--no-defaults")
        .arg(format!("--basedir={}", base_dir.display()))
        .arg(format!("--datadir={}", datadir.display()))
        .arg("--initialize-insecure")
        .arg(format!("--init-file={}", init_sql.display()))
        .arg(format!("--log-error={}", init_log.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let status = cmd.status().await;
    // O script contém senhas: apague sempre, deu certo ou não.
    let _ = std::fs::remove_file(&init_sql);
    let status =
        status.with_context(|| format!("não foi possível executar {}", mysqld.display()))?;
    if !status.success() || !is_initialized(datadir) {
        let _ = std::fs::remove_dir_all(datadir);
        bail!(
            "a inicialização do MySQL falhou ({status}). {INIT_HINT} Log:\n{}",
            log_tail(&init_log, 15)
        );
    }
    info!("banco de dados criado");
    Ok(credentials)
}

/// SQL executado uma única vez na inicialização do diretório de dados.
fn init_script(c: &Credentials) -> String {
    // As senhas são alfanuméricas (auth::random_password): não precisam de escape.
    format!(
        "CREATE DATABASE IF NOT EXISTS `{db}` CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_ai_ci;\n\
         CREATE USER '{user}'@'127.0.0.1' IDENTIFIED BY '{pw}';\n\
         CREATE USER '{user}'@'localhost' IDENTIFIED BY '{pw}';\n\
         GRANT ALL PRIVILEGES ON `{db}`.* TO '{user}'@'127.0.0.1';\n\
         GRANT ALL PRIVILEGES ON `{db}`.* TO '{user}'@'localhost';\n\
         GRANT SHUTDOWN ON *.* TO '{user}'@'127.0.0.1';\n\
         GRANT SHUTDOWN ON *.* TO '{user}'@'localhost';\n\
         ALTER USER 'root'@'localhost' IDENTIFIED BY '{root}';\n",
        db = c.database,
        user = c.user,
        pw = c.password,
        root = c.root_password,
    )
}

/// Primeira porta livre em 127.0.0.1 a partir de `start`.
fn free_port(start: u16) -> anyhow::Result<u16> {
    (start..start.saturating_add(PORT_ATTEMPTS))
        .find(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .with_context(|| {
            format!(
                "nenhuma porta livre entre {start} e {}",
                start.saturating_add(PORT_ATTEMPTS - 1)
            )
        })
}

/// Últimas `n` linhas de um log (para mensagens de erro).
fn log_tail(path: &Path, n: usize) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let lines: Vec<&str> = text.lines().collect();
            lines[lines.len().saturating_sub(n)..].join("\n")
        }
        Err(_) => format!("(sem log em {})", path.display()),
    }
}

#[cfg(windows)]
mod job {
    //! Job Object com `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: quando o handle fecha (inclusive
    //! se o arcantia-server for morto), o Windows encerra todos os processos do job.

    use anyhow::{Result, bail};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    #[derive(Debug)]
    pub struct KillOnCloseJob(HANDLE);

    // SAFETY: um HANDLE de Job Object pode ser usado/fechado de qualquer thread.
    unsafe impl Send for KillOnCloseJob {}
    // SAFETY: nenhuma operação concorrente além de fechar no Drop.
    unsafe impl Sync for KillOnCloseJob {}

    impl KillOnCloseJob {
        pub fn assign(child: &tokio::process::Child) -> Result<Self> {
            let Some(process) = child.raw_handle() else {
                bail!("processo já encerrado");
            };
            // SAFETY: chamadas Win32 com ponteiros para estruturas locais inicializadas;
            // o handle do job é fechado no Drop (ou aqui, em caso de erro).
            unsafe {
                let job = CreateJobObjectW(core::ptr::null(), core::ptr::null());
                if job.is_null() {
                    bail!("CreateJobObjectW falhou");
                }
                let guard = Self(job);
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = core::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    core::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                ) == 0
                {
                    bail!("SetInformationJobObject falhou");
                }
                if AssignProcessToJobObject(job, process as HANDLE) == 0 {
                    bail!("AssignProcessToJobObject falhou");
                }
                Ok(guard)
            }
        }
    }

    impl Drop for KillOnCloseJob {
        fn drop(&mut self) {
            // SAFETY: handle válido criado em `assign`, fechado uma única vez.
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_script_creates_user_and_db() {
        let c = Credentials {
            user: "arcantia".into(),
            password: "abc123".into(),
            root_password: "root456".into(),
            database: "arcantia".into(),
        };
        let sql = init_script(&c);
        assert!(sql.contains("CREATE DATABASE IF NOT EXISTS `arcantia`"));
        assert!(sql.contains("'arcantia'@'127.0.0.1' IDENTIFIED BY 'abc123'"));
        assert!(sql.contains("GRANT SHUTDOWN"));
        assert!(sql.contains("'root'@'localhost' IDENTIFIED BY 'root456'"));
        assert!(
            !format!("{c:?}").contains("abc123"),
            "Debug não mostra senha"
        );
    }

    #[test]
    fn configured_dir_is_exclusive() {
        let dirs = candidate_dirs(Some(Path::new("X:/mysql")));
        assert_eq!(dirs, vec![PathBuf::from("X:/mysql")]);
        assert!(candidate_dirs(None).len() > 1);
    }

    #[test]
    fn finds_free_port() {
        let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = busy.local_addr().unwrap().port();
        let free = free_port(port).unwrap();
        assert_ne!(free, port);
    }

    /// Sobe o MySQL de verdade se o runtime estiver em `builds/cache/mysql/runtime` (gerado pelo
    /// build.bat). Ignorado silenciosamente caso contrário. Demora ~15 s na primeira vez.
    #[tokio::test]
    async fn managed_mysql_end_to_end_when_available() {
        if std::env::var("ARCANTIA_TEST_MANAGED_MYSQL").is_err() {
            eprintln!(
                "ARCANTIA_TEST_MANAGED_MYSQL não definido; teste do MySQL gerenciado ignorado"
            );
            return;
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let base = dev_runtime(&repo);
        if !base.join("bin").join(MYSQLD).is_file() {
            eprintln!("MySQL não encontrado em {}; ignorado", base.display());
            return;
        }
        let data = std::env::temp_dir().join(format!("arcantia-mysql-test-{}", std::process::id()));
        let config = DatabaseConfig {
            mysql_dir: Some(base),
            port: 3390,
            ..Default::default()
        };
        let mysql = ManagedMySql::start(&config, &data).await.unwrap();
        let store = crate::db::Store::connect_mysql(mysql.connect_options())
            .await
            .unwrap();
        let id = store
            .create_account("Gerenciado", "gerenciado", "h", 1)
            .await
            .unwrap();
        assert!(id > 0);
        store.close().await;
        let error_log = std::path::absolute(&data)
            .unwrap()
            .join("mysql")
            .join("logs")
            .join("mysql.err");
        mysql.shutdown().await;
        // Desligamento limpo (`SHUTDOWN` aceito), não o processo morto à força.
        let log = std::fs::read_to_string(&error_log).unwrap();
        assert!(
            log.contains("Shutdown complete"),
            "MySQL não encerrou de forma limpa:\n{}",
            log_tail(&error_log, 15)
        );

        // Segunda execução: reaproveita o banco e as credenciais.
        let mysql = ManagedMySql::start(&config, &data).await.unwrap();
        let store = crate::db::Store::connect_mysql(mysql.connect_options())
            .await
            .unwrap();
        assert!(store.find_account("gerenciado").await.unwrap().is_some());
        store.close().await;
        mysql.shutdown().await;
        let _ = std::fs::remove_dir_all(&data);
    }
}
