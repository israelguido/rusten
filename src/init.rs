//! `env-init`: cria o `.env` e o projeto inicial.
use crate::{config, docker::TEMPLATES};
use anyhow::{Context, Result, bail};
use std::{env, fs, path::Path};

pub fn run(name: &str, kind: &str, db: &str, force: bool) -> Result<i32> {
    config::validate_name(name)?;
    let root = env::current_dir()?;
    create(&root, name, kind, db, force)?;
    println!("Ambiente \"{name}\" ({kind}) criado. Agora rode: rusten env up");
    Ok(0)
}

fn create(root: &Path, name: &str, kind: &str, db: &str, force: bool) -> Result<()> {
    let env_file = root.join(".env");
    if env_file.exists() && !force {
        bail!("já existe um .env aqui; use --force para substituí-lo");
    }
    let url = config::default_db_url(db);
    fs::write(
        &env_file,
        format!(
            "RUSTEN_ENV_NAME={name}
RUSTEN_ENV_TYPE={kind}
TRAEFIK_DOMAIN={name}.test
TRAEFIK_SUBDOMAIN=app

RUST_VERSION=1.97
RUSTEN_APP_PORT=8000
RUSTEN_APT_PACKAGES=

# Serviços: 1 liga, 0 desliga
RUSTEN_DB=1
RUSTEN_REDIS=1
RUSTEN_VALKEY=0
RUSTEN_OPENSEARCH=0
RUSTEN_ELASTICSEARCH=0

# postgres, mysql, mariadb ou sqlite. Ao trocar, ajuste também a DATABASE_URL
# e rode: rusten env up
DB_DISTRIBUTION={db}

DATABASE_URL={url}
REDIS_URL=redis://redis:6379
SMTP_HOST=mailpit
SMTP_PORT=1025
"
        ),
    )?;
    if kind == "local" || root.join("Cargo.toml").exists() {
        return Ok(());
    }
    let read = |file: &str| {
        TEMPLATES
            .get_file(format!("projects/{kind}/{file}"))
            .and_then(|f| f.contents_utf8())
            .with_context(|| format!("template {kind}/{file} não encontrado"))
    };
    fs::write(
        root.join("Cargo.toml"),
        read("Cargo.toml.tpl")?.replace("{{name}}", name),
    )?;
    fs::create_dir_all(root.join("src"))?;
    for (path, text) in [
        ("src/main.rs", read("main.rs")?),
        (".gitignore", "/target\n.env.local\n*.db\n"),
    ] {
        if !root.join(path).exists() {
            fs::write(root.join(path), text)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_every_type_and_never_overwrites() {
        let base = env::temp_dir().join(format!("rusten-init-{}", std::process::id()));
        for kind in crate::cli::TYPES {
            let dir = base.join(kind);
            fs::create_dir_all(&dir).unwrap();
            create(&dir, "loja", kind, "postgres", false).unwrap();
            assert_eq!(dir.join("src/main.rs").exists(), kind != "local");
            assert!(create(&dir, "outra", kind, "postgres", false).is_err());
            let text = fs::read_to_string(dir.join(".env")).unwrap();
            assert_eq!(config::parse(&text)["RUSTEN_ENV_NAME"], "loja");
        }
        fs::remove_dir_all(base).unwrap();
    }
}
