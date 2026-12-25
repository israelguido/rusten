//! CA local e certificados dos domínios `.test`.
use crate::config;
use anyhow::{Context, Result, bail};
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use std::{fs, path::Path, path::PathBuf};
use time::{Duration, OffsetDateTime};

pub fn ca_path() -> Result<PathBuf> {
    Ok(config::home()?.join("ssl/ca.pem"))
}

fn write_key(path: &Path, pem: &str) -> Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    std::io::Write::write_all(&mut opts.open(path)?, pem.as_bytes())?;
    Ok(())
}

fn params(names: Vec<String>, cn: &str, days: i64) -> Result<CertificateParams> {
    let mut p = CertificateParams::new(names)?;
    p.distinguished_name
        .push(DnType::OrganizationName, "Rusten");
    p.distinguished_name.push(DnType::CommonName, cn);
    p.not_before = OffsetDateTime::now_utc() - Duration::days(1);
    p.not_after = OffsetDateTime::now_utc() + Duration::days(days);
    Ok(p)
}

pub fn ensure_ca() -> Result<()> {
    let cert = ca_path()?;
    let key_path = cert.with_file_name("ca.key");
    if cert.exists() && key_path.exists() {
        return Ok(());
    }
    fs::create_dir_all(config::home()?.join("ssl/certs"))?;
    let mut p = params(vec![], "Rusten Local CA", 3650)?;
    p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let key = KeyPair::generate()?;
    write_key(&key_path, &key.serialize_pem())?;
    fs::write(&cert, p.self_signed(&key)?.pem())?;
    println!("CA local criada em {}", cert.display());
    Ok(())
}

pub fn exists(domain: &str) -> Result<bool> {
    Ok(config::home()?
        .join(format!("ssl/certs/{domain}.pem"))
        .exists())
}

/// Assina um certificado para cada domínio e seus subdomínios.
pub fn sign(domains: &[String]) -> Result<()> {
    for d in domains {
        let ok = !d.starts_with('.')
            && d.contains('.')
            && d.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
        if !ok {
            bail!("domínio inválido: \"{d}\"");
        }
    }
    let first = domains.first().context("informe um domínio")?;
    ensure_ca()?;
    let ca = ca_path()?;
    let ca_key = KeyPair::from_pem(&fs::read_to_string(ca.with_file_name("ca.key"))?)?;
    let issuer = Issuer::from_ca_cert_pem(&fs::read_to_string(&ca)?, ca_key)?;

    let names = domains
        .iter()
        .flat_map(|d| [d.clone(), format!("*.{d}")])
        .collect();
    let mut p = params(names, first, 800)?;
    p.use_authority_key_identifier_extension = true;
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let key = KeyPair::generate()?;
    let dir = config::home()?.join("ssl/certs");
    write_key(&dir.join(format!("{first}.key")), &key.serialize_pem())?;
    fs::write(
        dir.join(format!("{first}.pem")),
        p.signed_by(&key, &issuer)?.pem(),
    )?;
    write_traefik_config()?;
    println!("Certificado criado para {first} e *.{first}");
    Ok(())
}

fn write_traefik_config() -> Result<()> {
    let home = config::home()?;
    let mut yml = String::from("tls:\n  certificates:\n");
    for entry in fs::read_dir(home.join("ssl/certs"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(d) = name.strip_suffix(".pem") {
            yml += &format!("    - certFile: /certs/{d}.pem\n      keyFile: /certs/{d}.key\n");
        }
    }
    fs::create_dir_all(home.join("traefik"))?;
    fs::write(home.join("traefik/dynamic.yml"), yml)?;
    Ok(())
}
