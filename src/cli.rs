use crate::{
    config::{self, Project},
    docker, init, install,
};
use anyhow::{Result, bail};
use clap::{Parser, Subcommand};

pub const TYPES: [&str; 5] = ["axum", "actix", "poem", "tokio", "local"];

#[derive(Parser)]
#[command(
    name = "rusten",
    version,
    about = "Ambientes locais de desenvolvimento Rust com Docker"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(clap::Args)]
struct Rest {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

#[derive(clap::Args)]
struct Required {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
    args: Vec<String>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Configura a máquina: CA local confiável e DNS .test
    Install,
    /// Controla os serviços globais (up, down, ps, logs...)
    Svc(Required),
    /// Cria o .env e o projeto inicial na pasta atual
    EnvInit {
        name: String,
        #[arg(default_value = "axum", value_parser = TYPES)]
        kind: String,
        #[arg(long, default_value = "postgres", value_parser = ["postgres", "mysql", "mariadb", "sqlite"])]
        db: String,
        /// Substitui um .env existente
        #[arg(long)]
        force: bool,
    },
    /// Controla o ambiente do projeto (up, stop, down, ps...)
    Env(Required),
    /// Abre um terminal no container Rust
    Shell(Rest),
    /// Mostra os logs da aplicação
    Logs(Rest),
    /// Executa o cargo no container
    Cargo(Required),
    /// Adiciona uma crate (cargo add)
    Add(Required),
    /// Executa cargo test
    Test(Rest),
    /// Executa cargo fmt
    Fmt(Rest),
    /// Executa cargo clippy
    Clippy(Rest),
    /// Libs do sistema no container
    #[command(subcommand)]
    Pkg(Pkg),
    /// Banco de dados
    #[command(subcommand)]
    Db(Db),
    /// Cliente do Redis
    Redis(Rest),
    /// Cliente do Valkey
    Valkey(Rest),
    /// Cria um certificado para o domínio e seus subdomínios
    SignCertificate {
        #[arg(required = true)]
        domains: Vec<String>,
    },
    /// Lista os ambientes ativos
    Status,
    /// Verifica Docker, portas, DNS e certificados
    Doctor,
    /// Mostra a versão
    Version,
}

#[derive(Subcommand)]
enum Pkg {
    /// Instala pacotes apt e reconstrói a imagem
    Add {
        #[arg(required = true)]
        packages: Vec<String>,
    },
}

#[derive(Subcommand)]
enum Db {
    /// Abre o cliente do banco
    Connect(Rest),
    /// Importa SQL da entrada padrão: rusten db import < dump.sql
    Import(Rest),
    /// Exporta SQL para a saída padrão: rusten db dump > dump.sql
    Dump(Rest),
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

fn cargo(sub: &[&str], rest: Vec<String>) -> Result<i32> {
    let mut args = strings(&["cargo"]);
    args.extend(strings(sub));
    args.extend(rest);
    docker::exec(&Project::find()?, "rust", &args)
}

pub fn run() -> Result<i32> {
    match Cli::parse().command {
        Cmd::Install => install::run(),
        Cmd::Svc(a) => docker::svc(&a.args),
        Cmd::EnvInit {
            name,
            kind,
            db,
            force,
        } => init::run(&name, &kind, &db, force),
        Cmd::Env(a) => docker::env(&Project::find()?, &a.args),
        Cmd::Shell(a) => {
            let args = if a.args.is_empty() {
                strings(&["bash"])
            } else {
                a.args
            };
            docker::exec(&Project::find()?, "rust", &args)
        }
        Cmd::Logs(a) => {
            let mut args = strings(&["logs"]);
            args.extend(if a.args.is_empty() {
                strings(&["-f", "--tail", "100"])
            } else {
                a.args
            });
            args.push("rust".into());
            docker::env(&Project::find()?, &args)
        }
        Cmd::Cargo(a) => cargo(&[], a.args),
        Cmd::Add(a) => cargo(&["add"], a.args),
        Cmd::Test(a) => cargo(&["test"], a.args),
        Cmd::Fmt(a) => cargo(&["fmt"], a.args),
        Cmd::Clippy(a) => cargo(&["clippy"], a.args),
        Cmd::Pkg(Pkg::Add { packages }) => pkg_add(packages),
        Cmd::Db(cmd) => db(cmd),
        Cmd::Redis(a) => client("redis", "redis-cli", a.args),
        Cmd::Valkey(a) => client("valkey", "valkey-cli", a.args),
        Cmd::SignCertificate { domains } => docker::sign(&domains),
        Cmd::Status => status(),
        Cmd::Doctor => doctor(),
        Cmd::Version => {
            println!("rusten {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
    }
}

fn client(service: &str, bin: &str, rest: Vec<String>) -> Result<i32> {
    let p = Project::find()?;
    let key = format!("RUSTEN_{}", service.to_uppercase());
    if !p.on(&key) {
        bail!("{service} está desligado; defina {key}=1 no .env e rode \"rusten env up\"");
    }
    let mut args = vec![bin.to_string()];
    args.extend(rest);
    docker::exec(&p, service, &args)
}

fn pkg_add(packages: Vec<String>) -> Result<i32> {
    for name in &packages {
        let ok = name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.:".contains(c));
        if !ok {
            bail!("nome de pacote inválido: \"{name}\"");
        }
    }
    let mut p = Project::find()?;
    if !p.has_rust() {
        bail!("ambientes do tipo \"local\" não têm container Rust");
    }
    let old = p.get("RUSTEN_APT_PACKAGES", "").to_string();
    let mut all: Vec<String> = old.split_whitespace().map(String::from).collect();
    for name in packages {
        if !all.contains(&name) {
            all.push(name);
        }
    }
    let value = all.join(" ");
    p.vars.insert("RUSTEN_APT_PACKAGES".into(), value.clone());
    // Só grava no .env depois que a imagem foi construída com sucesso.
    let code = docker::env(&p, &strings(&["build", "rust"]))?;
    if code != 0 {
        bail!("a imagem não foi construída; o .env não foi alterado");
    }
    config::set_var(&p.root.join(".env"), "RUSTEN_APT_PACKAGES", &value)?;
    docker::env(&p, &strings(&["up", "rust"]))
}

fn db(cmd: Db) -> Result<i32> {
    let p = Project::find()?;
    if !p.on("RUSTEN_DB") {
        bail!("o banco está desligado; defina RUSTEN_DB=1 no .env");
    }
    let kind = p.get("DB_DISTRIBUTION", "postgres");
    // As credenciais vêm das variáveis do próprio container.
    let my = |bin: &str| {
        format!(
            "MYSQL_PWD=\"$MYSQL_PASSWORD\" exec {bin} -u\"$MYSQL_USER\" \"$@\" \"$MYSQL_DATABASE\""
        )
    };
    let pg = |bin: &str| format!("exec {bin} -U \"$POSTGRES_USER\" -d \"$POSTGRES_DB\" \"$@\"");
    let lite = |extra: &str| format!("exec sqlite3 /app/data.db {extra} \"$@\"");
    let (script, rest) = match (cmd, kind) {
        (Db::Connect(a), "postgres") => (pg("psql"), a.args),
        (Db::Import(a), "postgres") => (pg("psql -v ON_ERROR_STOP=1 -q"), a.args),
        (Db::Dump(a), "postgres") => (pg("pg_dump"), a.args),
        (Db::Connect(a) | Db::Import(a), "mysql") => (my("mysql"), a.args),
        (Db::Dump(a), "mysql") => (my("mysqldump --no-tablespaces"), a.args),
        (Db::Connect(a) | Db::Import(a), "mariadb") => (my("mariadb"), a.args),
        (Db::Dump(a), "mariadb") => (my("mariadb-dump"), a.args),
        (Db::Connect(a), "sqlite") => (lite(""), a.args),
        (Db::Import(a), "sqlite") => (lite("-bail"), a.args),
        (Db::Dump(a), "sqlite") => (lite(".dump"), a.args),
        (_, other) => bail!("DB_DISTRIBUTION \"{other}\" inválido"),
    };
    let service = if kind == "sqlite" {
        "rust"
    } else {
        docker::assert_db(&p, kind)?;
        "db"
    };
    let mut args = strings(&["sh", "-c", &script, "sh"]);
    args.extend(rest);
    docker::exec(&p, service, &args)
}

fn status() -> Result<i32> {
    docker::assert_running()?;
    let list = docker::output(&[
        "ps",
        "--filter",
        "label=dev.rusten.name",
        "--format",
        "{{.Label \"dev.rusten.name\"}}\t{{.Label \"dev.rusten.type\"}}\t{{.Label \"dev.rusten.url\"}}\t{{.Label \"com.docker.compose.project.working_dir\"}}",
    ])?;
    if list.is_empty() {
        println!("Nenhum ambiente ativo.");
    }
    for line in list.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if let [name, kind, url, dir] = f[..] {
            println!("{name} ({kind})\n  {url}\n  {dir}");
        }
    }
    Ok(0)
}

fn doctor() -> Result<i32> {
    let mut failed = false;
    let mut check = |ok: bool, name: &str, hint: &str| {
        failed |= !ok;
        if ok {
            println!("\x1b[32mOK\x1b[0m    {name}");
        } else {
            println!("\x1b[31mFALHA\x1b[0m {name}: {hint}");
        }
    };
    println!("rusten {}", env!("CARGO_PKG_VERSION"));
    let running = docker::assert_running().is_ok();
    check(running, "Docker", "abra o Docker");
    check(
        docker::output(&["compose", "version"]).is_ok(),
        "Docker Compose",
        "instale o plugin compose v2",
    );
    let owners = docker::port_owners();
    check(
        owners.is_empty(),
        "Portas 53, 80 e 443",
        &format!("em uso por {}", owners.join(", ")),
    );
    check(
        docker::port_in_use(443) && owners.is_empty(),
        "Serviços globais",
        "rode \"rusten svc up\"",
    );
    check(
        install::ca_trusted()?,
        "CA local confiável",
        "rode \"rusten install\"",
    );
    let dns = std::net::ToSocketAddrs::to_socket_addrs("doctor.rusten.test:443")
        .is_ok_and(|mut a| a.any(|x| x.ip().is_loopback()));
    check(
        dns,
        "DNS .test",
        "rode \"rusten install\" e \"rusten svc up\"",
    );
    Ok(failed.into())
}
