#!/bin/sh
# Instalador do Rusten para macOS e Linux.
#   curl -fsSL https://raw.githubusercontent.com/israelguido/rusten/main/install.sh | sh
# Opções: RUSTEN_VERSION=v0.1.0  RUSTEN_INSTALL_DIR=/outra/pasta
set -eu

fail() { echo "ERRO: $*" >&2; exit 1; }

main() {
  repo="https://github.com/israelguido/rusten/releases"
  version="${RUSTEN_VERSION:-latest}"
  dir="${RUSTEN_INSTALL_DIR:-$HOME/.local/bin}"
  if [ "$version" = latest ]; then url="$repo/latest/download"; else url="$repo/download/$version"; fi
  url="${RUSTEN_BASE_URL:-$url}"

  case "$(uname -s)" in
    Darwin) os=apple-darwin ;;
    Linux) os=unknown-linux-musl ;;
    *) fail "sistema não suportado: $(uname -s). No Windows, use o install.ps1" ;;
  esac
  case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "processador não suportado: $(uname -m)" ;;
  esac
  file="rusten-$arch-$os.tar.gz"

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  echo "Baixando $file ($version)..."
  curl -fsSL "$url/$file" -o "$tmp/$file" || fail "não foi possível baixar $url/$file"
  curl -fsSL "$url/$file.sha256" -o "$tmp/sum" || fail "não foi possível baixar o checksum"

  expected=$(cut -d' ' -f1 < "$tmp/sum")
  if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp/$file" | cut -d' ' -f1)
  else
    actual=$(shasum -a 256 "$tmp/$file" | cut -d' ' -f1)
  fi
  [ -n "$expected" ] && [ "$expected" = "$actual" ] || fail "checksum não confere; nada foi instalado"

  tar -xzf "$tmp/$file" -C "$tmp"
  mkdir -p "$dir"
  # Copia e renomeia, para não corromper um rusten que esteja em execução
  cp "$tmp/rusten" "$dir/.rusten.new"
  chmod 755 "$dir/.rusten.new"
  mv -f "$dir/.rusten.new" "$dir/rusten"
  echo "Instalado em $dir/rusten: $("$dir/rusten" version)"

  case ":$PATH:" in
    *":$dir:"*) ;;
    *)
      echo
      echo "Adicione ao arquivo do seu shell (~/.zshrc ou ~/.bashrc) e abra outro terminal:"
      echo "  export PATH=\"$dir:\$PATH\""
      ;;
  esac
  command -v docker >/dev/null 2>&1 || printf '\nAVISO: o Docker não foi encontrado; instale-o antes de continuar.\n'
  printf '\nPróximos passos:\n  rusten install\n  rusten svc up\n'
}

main
