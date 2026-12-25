//! Leitura do `.env` e localização do projeto. O arquivo é tratado como dados, nunca executado.
use anyhow::{Context, Result, bail};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

pub type Vars = BTreeMap<String, String>;

pub struct Project {
    pub root: PathBuf,
    pub vars: Vars,
}

impl Project {
    pub fn find() -> Result<Self> {
        let cwd = env::current_dir()?;
        for dir in cwd.ancestors() {
            let Ok(text) = fs::read_to_string(dir.join(".env")) else {
                continue;
            };
            let mut vars = parse(&text);
            if !vars.contains_key("RUSTEN_ENV_NAME") {
                continue;
            }
            if let Ok(local) = fs::read_to_string(dir.join(".env.local")) {
                vars.extend(parse(&local));
            }
            for key in ["RUSTEN_ENV_TYPE", "TRAEFIK_DOMAIN"] {
                if !vars.contains_key(key) {
                    bail!("{key} não está definido em {}", dir.join(".env").display());
                }
            }
            validate_name(&vars["RUSTEN_ENV_NAME"])?;
            return Ok(Self {
                root: dir.to_path_buf(),
                vars,
            });
        }
        bail!("nenhum ambiente encontrado; rode \"rusten env-init <nome> <tipo>\"")
    }

    pub fn get<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        match self.vars.get(key) {
            Some(v) if !v.is_empty() => v,
            _ => default,
        }
    }

    pub fn on(&self, key: &str) -> bool {
        self.get(key, "0") == "1"
    }

    pub fn has_rust(&self) -> bool {
        self.get("RUSTEN_ENV_TYPE", "") != "local"
    }
}

pub fn default_db_url(db: &str) -> &'static str {
    match db {
        "mysql" | "mariadb" => "mysql://app:app@db:3306/app",
        "sqlite" => "sqlite:///app/data.db?mode=rwc",
        _ => "postgres://app:app@db:5432/app",
    }
}

/// Diz se a DATABASE_URL combina com o banco escolhido. URLs de outros servidores são aceitas.
pub fn db_url_matches(url: &str, db: &str) -> bool {
    if !url.contains("@db:") && !url.contains("@db/") && !url.starts_with("sqlite:") {
        return true;
    }
    let (schemes, port): (&[&str], &str) = match db {
        "mysql" | "mariadb" => (&["mysql://", "mariadb://"], "3306"),
        "sqlite" => (&["sqlite:"], ""),
        _ => (&["postgres://", "postgresql://"], "5432"),
    };
    let url_port = url
        .split_once("@db:")
        .map(|(_, r)| r.split(['/', '?']).next().unwrap_or(""));
    schemes.iter().any(|s| url.starts_with(s)) && url_port.is_none_or(|p| p == port)
}

pub fn validate_name(name: &str) -> Result<()> {
    let valid = name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        bail!("nome inválido \"{name}\": comece com letra e use só a-z, 0-9 e hífen");
    }
    Ok(())
}

pub fn parse(text: &str) -> Vars {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            let quoted = ['"', '\'']
                .iter()
                .find_map(|q| value.strip_prefix(*q)?.split_once(*q).map(|(v, _)| v));
            let value = quoted.unwrap_or_else(|| {
                if value.starts_with('#') {
                    ""
                } else {
                    value.split(" #").next().unwrap_or("").trim_end()
                }
            });
            Some((key.trim().to_string(), value.to_string()))
        })
        .collect()
}

/// Altera (ou acrescenta) uma chave preservando o resto do arquivo.
pub fn set_var(file: &Path, key: &str, value: &str) -> Result<()> {
    let text = fs::read_to_string(file).with_context(|| file.display().to_string())?;
    let new = format!("{key}=\"{value}\"");
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| {
            if l.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
                found = true;
                new.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(new);
    }
    fs::write(file, lines.join("\n") + "\n")?;
    Ok(())
}

/// `~/.rusten`, ou `RUSTEN_HOME` se definido.
pub fn home() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("RUSTEN_HOME") {
        return Ok(dir.into());
    }
    let dir = env::home_dir().context("pasta do usuário não encontrada")?;
    Ok(dir.join(".rusten"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_env_as_data() {
        let v =
            parse("# c\nA=1\r\nB=\"x # y\"\nC=pg # nota\nD=$(rm -rf /)\nE= # vazio\nF='q'\nlixo");
        assert_eq!(v["A"], "1");
        assert_eq!(v["B"], "x # y");
        assert_eq!(v["C"], "pg");
        assert_eq!(v["D"], "$(rm -rf /)");
        assert_eq!(v["E"], "");
        assert_eq!(v["F"], "q");
        assert_eq!(v.len(), 6);
    }

    #[test]
    fn database_url_check() {
        for db in ["postgres", "mysql", "mariadb", "sqlite"] {
            assert!(db_url_matches(default_db_url(db), db), "{db}");
        }
        assert!(!db_url_matches("mariadb://app:app@db:5432/app", "mariadb"));
        assert!(!db_url_matches(default_db_url("postgres"), "mysql"));
        assert!(!db_url_matches(default_db_url("sqlite"), "postgres"));
        assert!(db_url_matches("mariadb://app:app@db/app", "mariadb"));
        assert!(db_url_matches("postgres://u:p@outro.host:6000/x", "mysql"));
    }

    #[test]
    fn names() {
        assert!(validate_name("loja-2").is_ok());
        for bad in ["", "Loja", "2loja", "-x", "a b", "a/b"] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn set_var_keeps_other_lines() {
        let f = env::temp_dir().join(format!("rusten-set-{}", std::process::id()));
        fs::write(&f, "# topo\nA=1\nB=2\n").unwrap();
        set_var(&f, "A", "x y").unwrap();
        set_var(&f, "C", "3").unwrap();
        assert_eq!(
            fs::read_to_string(&f).unwrap(),
            "# topo\nA=\"x y\"\nB=2\nC=\"3\"\n"
        );
        fs::remove_file(f).unwrap();
    }
}
