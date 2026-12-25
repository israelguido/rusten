# Instalador do Rusten para Windows (PowerShell).
#   irm https://raw.githubusercontent.com/israelguido/rusten/main/install.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $repo = 'https://github.com/israelguido/rusten/releases'
    $url = if ($env:RUSTEN_VERSION) { "$repo/download/$env:RUSTEN_VERSION" } else { "$repo/latest/download" }
    if ($env:RUSTEN_BASE_URL) { $url = $env:RUSTEN_BASE_URL }
    $dir = if ($env:RUSTEN_INSTALL_DIR) { $env:RUSTEN_INSTALL_DIR } else { "$env:LOCALAPPDATA\Rusten\bin" }
    $file = 'rusten-x86_64-pc-windows-msvc.zip'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        Write-Host "Baixando $file..."
        Invoke-WebRequest "$url/$file" -OutFile "$tmp\$file" -UseBasicParsing
        Invoke-WebRequest "$url/$file.sha256" -OutFile "$tmp\sum" -UseBasicParsing
        $expected = ((Get-Content "$tmp\sum" -Raw).Trim() -split '\s+')[0]
        if ((Get-FileHash "$tmp\$file" -Algorithm SHA256).Hash -ne $expected) {
            throw 'checksum não confere; nada foi instalado'
        }
        Expand-Archive "$tmp\$file" $tmp
        New-Item -ItemType Directory -Force $dir | Out-Null
        Copy-Item "$tmp\rusten.exe" "$dir\rusten.exe" -Force
    } finally {
        Remove-Item $tmp -Recurse -Force
    }
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $dir) {
        [Environment]::SetEnvironmentVariable('Path', "$dir;$path", 'User')
    }
    $env:Path = "$dir;$env:Path"
    Write-Host "Instalado em ${dir}: $(& "$dir\rusten.exe" version)"
    Write-Host "Agora, em um terminal de administrador: rusten install; depois: rusten svc up"
}
