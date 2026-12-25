//! `install`: confiança na CA e DNS `.test`. Mostra cada comando antes de executá-lo.
use crate::{certs, docker};
use anyhow::{Result, bail};
use std::{fs, path::Path, process::Command};

fn step(title: &str, program: &str, args: &[&str]) -> Result<()> {
    println!("\n==> {title}\n    {program} {}", args.join(" "));
    if docker::status(Command::new(program).args(args))? != 0 {
        bail!("falhou: {title}");
    }
    Ok(())
}

pub fn run() -> Result<i32> {
    certs::ensure_ca()?;
    let ca = certs::ca_path()?;
    let ca = ca.to_string_lossy();
    println!("O sistema pode pedir sua senha de administrador.");
    match std::env::consts::OS {
        "macos" => macos(&ca)?,
        "linux" => linux(&ca)?,
        "windows" => windows(&ca)?,
        os => bail!("sistema não suportado: {os}"),
    }
    println!("\nPronto. Agora rode: rusten svc up");
    Ok(0)
}

/// Diz se o sistema já confia na CA local.
pub fn ca_trusted() -> Result<bool> {
    let ca = certs::ca_path()?;
    if !ca.exists() {
        return Ok(false);
    }
    Ok(match std::env::consts::OS {
        "macos" => Command::new("security")
            .args(["verify-cert", "-c"])
            .arg(&ca)
            .output()?
            .status
            .success(),
        "linux" => [
            "/etc/pki/ca-trust/source/anchors/rusten-ca.crt",
            "/usr/local/share/ca-certificates/rusten-ca.crt",
        ]
        .iter()
        .any(|f| fs::read(f).ok() == fs::read(&ca).ok()),
        _ => Command::new("certutil")
            .args(["-user", "-verifystore", "Root", "Rusten Local CA"])
            .output()?
            .status
            .success(),
    })
}

fn macos(ca: &str) -> Result<()> {
    step(
        "Confiar na CA local",
        "sudo",
        &[
            "security",
            "add-trusted-cert",
            "-d",
            "-r",
            "trustRoot",
            "-k",
            "/Library/Keychains/System.keychain",
            ca,
        ],
    )?;
    match fs::read_to_string("/etc/resolver/test") {
        Ok(t) if t.contains("127.0.0.1") => println!("\n==> DNS .test já configurado"),
        Ok(_) => bail!("/etc/resolver/test aponta para outro servidor; ajuste para 127.0.0.1"),
        Err(_) => step(
            "Configurar DNS .test",
            "sudo",
            &[
                "sh",
                "-c",
                "mkdir -p /etc/resolver && echo 'nameserver 127.0.0.1' > /etc/resolver/test",
            ],
        )?,
    }
    Ok(())
}

fn linux(ca: &str) -> Result<()> {
    let (dir, update) = if Path::new("/etc/pki/ca-trust/source/anchors").exists() {
        ("/etc/pki/ca-trust/source/anchors", "update-ca-trust")
    } else {
        ("/usr/local/share/ca-certificates", "update-ca-certificates")
    };
    step(
        "Copiar a CA local",
        "sudo",
        &["cp", ca, &format!("{dir}/rusten-ca.crt")],
    )?;
    step("Confiar na CA local", "sudo", &[update])?;
    if Path::new("/run/systemd/resolve").exists() {
        step(
            "Configurar DNS .test",
            "sudo",
            &[
                "sh",
                "-c",
                "mkdir -p /etc/systemd/resolved.conf.d && printf '[Resolve]\\nDNS=127.0.0.1\\nDomains=~test\\n' > /etc/systemd/resolved.conf.d/rusten.conf && systemctl restart systemd-resolved",
            ],
        )?;
    } else {
        println!("\nConfigure manualmente o DNS para resolver *.test em 127.0.0.1.");
    }
    Ok(())
}

fn windows(ca: &str) -> Result<()> {
    step(
        "Confiar na CA local",
        "certutil",
        &["-user", "-addstore", "Root", ca],
    )?;
    step(
        "Configurar DNS .test (exige terminal de administrador)",
        "powershell",
        &[
            "-NoProfile",
            "-Command",
            "$ErrorActionPreference='Stop'; if (-not (Get-DnsClientNrptRule | Where-Object Namespace -eq '.test')) { Add-DnsClientNrptRule -Namespace '.test' -NameServers '127.0.0.1' }",
        ],
    )
}
