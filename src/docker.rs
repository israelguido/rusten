//! Seleção dos YAMLs e chamadas ao Docker.
use crate::{
    certs,
    config::{self, Project},
};
use anyhow::{Context, Result, bail};
use include_dir::{Dir, include_dir};
use std::{
    fs,
    io::IsTerminal,
    net::{SocketAddr, TcpStream},
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

pub static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates");

fn templates() -> Result<PathBuf> {
    let dir = config::home()?.join("templates");
    fs::create_dir_all(&dir)?;
    TEMPLATES.extract(&dir)?;
    Ok(dir)
}

pub fn status(cmd: &mut Command) -> Result<i32> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let st = cmd
        .status()
        .with_context(|| format!("não foi possível executar \"{name}\""))?;
    Ok(st.code().unwrap_or(1))
}

pub fn output(args: &[&str]) -> Result<String> {
    let out = Command::new("docker")
        .args(args)
        .output()
        .context("Docker não encontrado")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn assert_running() -> Result<()> {
    output(&["info", "--format", "{{.ServerVersion}}"])
        .map(|_| ())
        .context("o Docker não está respondendo; abra o Docker e tente de novo")
}

fn ensure_network() -> Result<()> {
    if output(&["network", "inspect", "rusten"]).is_err() {
        output(&["network", "create", "rusten"])?;
    }
    Ok(())
}

fn service_running(name: &str) -> bool {
    output(&["inspect", "-f", "{{.State.Running}}", name]).is_ok_and(|s| s == "true")
}

pub fn port_in_use(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Containers de outras ferramentas que ocupam as portas 53, 80 ou 443.
pub fn port_owners() -> Vec<String> {
    let mut names: Vec<String> = ["53", "80", "443"]
        .iter()
        .filter_map(|p| {
            let filter = format!("publish={p}");
            output(&["ps", "--filter", &filter, "--format", "{{.Names}}"]).ok()
        })
        .flat_map(|s| s.lines().map(String::from).collect::<Vec<_>>())
        .filter(|n| !n.starts_with("rusten-"))
        .collect();
    names.sort();
    names.dedup();
    names
}

fn assert_ports_free() -> Result<()> {
    if service_running("rusten-traefik") {
        return Ok(());
    }
    let owners = port_owners();
    if !owners.is_empty() {
        bail!(
            "as portas 53, 80 ou 443 estão em uso por: {}.\nSe for o Warden, pare com \"warden svc down\" e tente de novo.",
            owners.join(", ")
        );
    }
    for port in [80, 443] {
        if port_in_use(port) {
            bail!("a porta {port} já está em uso por outro programa");
        }
    }
    Ok(())
}

/// `up` sempre roda em segundo plano.
fn detach(args: &[String]) -> Vec<String> {
    let mut args = args.to_vec();
    if args.first().is_some_and(|a| a == "up") && !args.iter().any(|a| a == "-d" || a == "--detach")
    {
        args.insert(1, "-d".into());
    }
    args
}

pub fn svc(args: &[String]) -> Result<i32> {
    assert_running()?;
    let tpl = templates()?;
    if args.first().is_some_and(|a| a == "up") {
        assert_ports_free()?;
        ensure_network()?;
        if !certs::exists("rusten.test")? {
            certs::sign(&["rusten.test".into()])?;
        }
    }
    status(
        Command::new("docker")
            .args(["compose", "-p", "rusten", "-f"])
            .arg(tpl.join("services/services.yml"))
            .args(detach(args))
            .env("RUSTEN_HOME", config::home()?)
            .env("RUSTEN_TEMPLATES", &tpl),
    )
}

pub fn sign(domains: &[String]) -> Result<i32> {
    certs::sign(domains)?;
    if service_running("rusten-traefik") {
        output(&["restart", "rusten-traefik"])?;
    }
    Ok(0)
}

pub fn compose_files(p: &Project) -> Result<Vec<String>> {
    let mut files = vec!["base".to_string()];
    if p.has_rust() {
        files.push("rust".into());
    }
    if p.on("RUSTEN_DB") {
        match p.get("DB_DISTRIBUTION", "postgres") {
            "sqlite" => {}
            db @ ("postgres" | "mysql" | "mariadb") => {
                files.push(format!("db-{db}"));
                if p.has_rust() {
                    files.push("rust-db".into());
                }
            }
            other => {
                bail!(
                    "DB_DISTRIBUTION \"{other}\" inválido: use postgres, mysql, mariadb ou sqlite"
                )
            }
        }
    }
    for svc in ["redis", "valkey", "opensearch", "elasticsearch"] {
        if p.on(&format!("RUSTEN_{}", svc.to_uppercase())) {
            files.push(svc.into());
        }
    }
    Ok(files)
}

fn host_id(flag: &str) -> String {
    if cfg!(unix)
        && let Ok(out) = Command::new("id").arg(flag).output()
    {
        let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !id.is_empty() && id != "0" {
            return id;
        }
    }
    "1000".into()
}

fn compose(p: &Project) -> Result<Command> {
    let tpl = templates()?;
    let mut cmd = Command::new("docker");
    cmd.args(["compose", "-p", p.get("RUSTEN_ENV_NAME", "")])
        .arg("--project-directory")
        .arg(&p.root);
    for f in compose_files(p)? {
        cmd.arg("-f").arg(tpl.join(format!("compose/{f}.yml")));
    }
    let extra = p.root.join(".rusten/rusten-env.yml");
    if extra.exists() {
        cmd.arg("-f").arg(extra);
    }
    cmd.envs(&p.vars)
        .env("RUSTEN_TEMPLATES", &tpl)
        .env("RUSTEN_PROJECT_DIR", &p.root)
        .env("RUSTEN_UID", host_id("-u"))
        .env("RUSTEN_GID", host_id("-g"));
    Ok(cmd)
}

pub fn env(p: &Project, args: &[String]) -> Result<i32> {
    assert_running()?;
    let up = args.first().is_some_and(|a| a == "up");
    if up {
        ensure_network()?;
        output(&["volume", "create", "rusten-sccache"])?;
        let (db, url) = (
            p.get("DB_DISTRIBUTION", "postgres"),
            p.get("DATABASE_URL", ""),
        );
        if p.on("RUSTEN_DB") && !url.is_empty() && !config::db_url_matches(url, db) {
            eprintln!(
                "\x1b[33mAVISO\x1b[0m: a DATABASE_URL não combina com DB_DISTRIBUTION={db}. O padrão é:\n  DATABASE_URL={}",
                config::default_db_url(db)
            );
        }
        let domain = p.get("TRAEFIK_DOMAIN", "").to_string();
        if !certs::exists(&domain)? {
            sign(&[domain])?;
        }
        if !service_running("rusten-traefik") {
            eprintln!("\x1b[33mAVISO\x1b[0m: serviços globais parados; rode \"rusten svc up\"");
        }
    }
    let code = status(compose(p)?.args(detach(args)))?;
    if up && code == 0 && p.has_rust() {
        println!(
            "\nhttps://{}.{}  (a primeira compilação demora; acompanhe com \"rusten logs\")",
            p.get("TRAEFIK_SUBDOMAIN", "app"),
            p.get("TRAEFIK_DOMAIN", "")
        );
    }
    Ok(code)
}

/// Falha com uma explicação se o banco em execução não for o que está no `.env`.
pub fn assert_db(p: &Project, kind: &str) -> Result<()> {
    assert_running()?;
    let project = format!(
        "label=com.docker.compose.project={}",
        p.get("RUSTEN_ENV_NAME", "")
    );
    let image = output(&[
        "ps",
        "--filter",
        &project,
        "--filter",
        "label=com.docker.compose.service=db",
        "--format",
        "{{.Image}}",
    ])?;
    if image.is_empty() {
        bail!("o banco não está rodando; rode \"rusten env up\"");
    }
    if !image.starts_with(&format!("{kind}:")) {
        bail!(
            "o .env pede {kind}, mas o banco em execução é {image}.\nRode \"rusten env up\" para aplicar a mudança."
        );
    }
    Ok(())
}

/// Executa um comando em um serviço, com terminal só quando houver um.
pub fn exec(p: &Project, service: &str, args: &[String]) -> Result<i32> {
    assert_running()?;
    let mut cmd = compose(p)?;
    cmd.arg("exec");
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        cmd.arg("-T");
    }
    status(cmd.arg(service).args(args).stdin(Stdio::inherit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(env: &str) -> Project {
        Project {
            root: "/x".into(),
            vars: config::parse(env),
        }
    }

    #[test]
    fn selects_files_from_env() {
        let p =
            project("RUSTEN_ENV_TYPE=axum\nRUSTEN_DB=1\nDB_DISTRIBUTION=mysql\nRUSTEN_VALKEY=1");
        assert_eq!(
            compose_files(&p).unwrap(),
            ["base", "rust", "db-mysql", "rust-db", "valkey"]
        );
        let p = project("RUSTEN_ENV_TYPE=local\nRUSTEN_DB=1\nRUSTEN_REDIS=0");
        assert_eq!(compose_files(&p).unwrap(), ["base", "db-postgres"]);
        let p = project("RUSTEN_ENV_TYPE=axum\nRUSTEN_DB=1\nDB_DISTRIBUTION=sqlite");
        assert_eq!(compose_files(&p).unwrap(), ["base", "rust"]);
        assert!(compose_files(&project("RUSTEN_DB=1\nDB_DISTRIBUTION=x")).is_err());
    }

    #[test]
    fn up_is_detached() {
        let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(detach(&v("up --build")), v("up -d --build"));
        assert_eq!(detach(&v("up -d")), v("up -d"));
        assert_eq!(detach(&v("down")), v("down"));
    }
}
