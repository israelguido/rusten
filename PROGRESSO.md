# Progresso do Rusten

Um item só é marcado depois de testado.

## MVP
- [x] Repositório no GitHub
- [x] CLI, leitura do `.env`, `env-init`, `version`, `doctor`
- [x] Certificados: CA local e `sign-certificate`
- [x] Serviços globais: Traefik, DNS, Mailpit, Portainer (`svc`)
- [x] Ambiente Rust com recarga automática (`env`, `shell`, `cargo`, `logs`, `status`)
- [x] Compilação mais rápida: cache entre projetos e reinício em até 1s
- [x] Tipos `axum`, `actix`, `poem`, `tokio` e `local`
- [x] Bancos: PostgreSQL, MySQL, MariaDB, SQLite (`db`)
- [x] Redis e Valkey
- [x] OpenSearch e Elasticsearch
- [x] Libs do sistema (`pkg add`)
- [x] `install` testado no macOS: certificado aceito pelo sistema e DNS `.test` funcionando

## Em andamento
- [x] Primeiro projeto real (Axum): HTTPS, Redis, e-mail, testes e clippy
- [x] Avisos quando o banco do `.env` não combina com o que está rodando
- [ ] Cadeado conferido no navegador
- [ ] Primeiro projeto rodando com MariaDB

## Depois do MVP
- [ ] Tipos `mcp` (rmcp) e `poem-mcp`, comando `mcp`
- [ ] `--openapi` com utoipa
- [ ] `debug`
- [x] Instalador por `curl` criado e testado localmente (macOS Intel, Ubuntu e Alpine)
- [x] Licença MIT
- [x] `v0.1.0` publicada no repositório privado; instalador testado em Linux, macOS (Intel e Apple Silicon) e Windows
- [ ] Liberar o `curl` para outras pessoas (exige um repositório público)
- [ ] Uso completo testado em Linux (prioridade)
- [ ] Uso completo testado em Windows
