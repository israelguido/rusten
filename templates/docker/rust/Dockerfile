ARG RUST_VERSION=1.97
FROM rust:${RUST_VERSION}-bookworm

ARG APT_PACKAGES=""
RUN apt-get update \
 && apt-get install -y --no-install-recommends sqlite3 xz-utils ${APT_PACKAGES} \
 && rm -rf /var/lib/apt/lists/* \
 && rustup component add rustfmt clippy

ARG WATCHEXEC=2.9.1
RUN curl -fsSL "https://github.com/watchexec/watchexec/releases/download/v${WATCHEXEC}/watchexec-${WATCHEXEC}-$(uname -m)-unknown-linux-musl.tar.xz" \
  | tar -xJ --strip-components=1 -C /usr/local/bin --wildcards '*/watchexec'

# Cache de compilação das dependências, compartilhado entre os projetos
ARG SCCACHE=0.23.0
RUN curl -fsSL "https://github.com/mozilla/sccache/releases/download/v${SCCACHE}/sccache-v${SCCACHE}-$(uname -m)-unknown-linux-musl.tar.gz" \
  | tar -xz --strip-components=1 -C /usr/local/bin --wildcards '*/sccache'

# Mesmo usuário do host, para os arquivos criados no projeto não ficarem do root
ARG RUSTEN_UID=1000
ARG RUSTEN_GID=1000
RUN groupadd -o -g ${RUSTEN_GID} dev \
 && useradd -o -m -u ${RUSTEN_UID} -g ${RUSTEN_GID} -s /bin/bash dev \
 && mkdir -p /target /sccache /usr/local/cargo/registry \
 && chown -R dev:dev /target /sccache /usr/local/cargo

USER dev
ENV CARGO_TARGET_DIR=/target
WORKDIR /app
