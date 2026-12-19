//! Initializes the managed database and identity without opening game ports.
use std::path::PathBuf;

use anyhow::{Context, ensure};
use arcantia_net::ServerIdentity;
use arcantia_server::config::DatabaseMode;
use arcantia_server::db::managed::ManagedMySql;
use arcantia_server::{DataKey, ServerConfig, Store};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .context("usage: arcantia-init-db <server.toml>")?;
    let (config, _) = ServerConfig::load_or_create(&path)?;
    ensure!(
        matches!(config.database.mode, DatabaseMode::Managed),
        "database.mode must be managed"
    );
    let _identity = ServerIdentity::load_or_generate_with(&config.tls_dir(), config.tls_signature)?;
    let _key = DataKey::load_or_create(&config.data_dir.join("keys/master.key"))?;
    let mysql = ManagedMySql::start(&config.database, &config.data_dir).await?;
    let result = async {
        let store = Store::connect_mysql(mysql.connect_options()).await?;
        let validation = if let Store::MySql(pool) = &store {
            let database: String = sqlx::query_scalar("SELECT DATABASE()")
                .fetch_one(pool)
                .await?;
            let accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
                .fetch_one(pool)
                .await?;
            let migrations: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1")
                    .fetch_one(pool)
                    .await?;
            ensure!(database == "arcantia", "unexpected database name");
            println!("Database: {database}; accounts: {accounts}; migrations: {migrations}");
            Ok(())
        } else {
            anyhow::bail!("persistent database required")
        };
        store.close().await;
        validation
    }
    .await;
    mysql.shutdown().await;
    result
}
