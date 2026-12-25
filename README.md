# Rusten

CLI para criar ambientes locais de desenvolvimento Rust com Docker, inspirado no
[Warden](https://warden.dev). Cada projeto é configurado pelo seu `.env` e abre em
`https://app.<nome>.test`.

> MVP testado no macOS. Linux e Windows ainda não foram testados.

## Instalar

Requer Docker com Compose v2. Não é preciso ter Rust na máquina.

**macOS e Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/israelguido/rusten/main/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/israelguido/rusten/main/install.ps1 | iex
```

Depois, em um terminal novo (no Windows, como administrador):

```bash
rusten install      # CA local e DNS .test; pede a senha de administrador
rusten svc up       # Traefik, DNS, Mailpit e Portainer
```

Para atualizar, rode o instalador de novo. Para compilar do código-fonte:
`cargo install --path . --locked`.

O Rusten usa as mesmas portas do Warden (53, 80 e 443). Pare um antes de usar o
outro: `warden svc down`.

## Criar um projeto

```bash
mkdir loja && cd loja
rusten env-init loja axum       # axum, actix, poem, tokio ou local
rusten env up
rusten logs                     # acompanha a compilação
```

Salvar um arquivo recompila e reinicia a aplicação. O banco padrão é PostgreSQL;
para outro, use `--db mysql`, `mariadb` ou `sqlite`.

As dependências já compiladas ficam em um cache compartilhado, então os próximos
projetos com as mesmas crates sobem mais rápido. Para inspecionar variáveis em um
depurador, ponha `CARGO_PROFILE_DEV_DEBUG=full` no `.env`.

## Comandos

| Comando | Função |
|---|---|
| `rusten svc up\|down\|ps` | Serviços globais |
| `rusten env up\|stop\|down\|ps` | Ambiente do projeto |
| `rusten shell`, `rusten logs` | Terminal e logs |
| `rusten cargo\|test\|fmt\|clippy` | Cargo no container |
| `rusten add <crate>` | Adiciona uma crate |
| `rusten pkg add <pacote>` | Instala uma lib do sistema, ex.: `libpq-dev` |
| `rusten db connect\|import\|dump` | Banco de dados |
| `rusten redis`, `rusten valkey` | Cliente do cache |
| `rusten sign-certificate <domínio>` | Certificado para outro domínio |
| `rusten status`, `rusten doctor` | Ambientes ativos e diagnóstico |

`rusten env down -v` apaga também os dados do banco.

## Configurar

No `.env`, `1` liga e `0` desliga `RUSTEN_DB`, `RUSTEN_REDIS`, `RUSTEN_VALKEY`,
`RUSTEN_OPENSEARCH` e `RUSTEN_ELASTICSEARCH`. Rode `rusten env up` para aplicar.
`.env.local` sobrescreve o `.env`, e `.rusten/rusten-env.yml` acrescenta serviços
próprios no formato do Docker Compose.

| Painel | Endereço |
|---|---|
| E-mails (Mailpit) | https://webmail.rusten.test |
| Portainer | https://portainer.rusten.test |
| Traefik | https://traefik.rusten.test |

Progresso: [PROGRESSO.md](PROGRESSO.md)

## Licença

[MIT](LICENSE)
