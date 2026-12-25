mod certs;
mod cli;
mod config;
mod docker;
mod init;
mod install;

fn main() {
    match cli::run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("\x1b[31mERRO\x1b[0m: {e:#}");
            std::process::exit(1);
        }
    }
}
