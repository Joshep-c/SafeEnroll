#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')

function Get-VerifiedDownload([string] $Url, [string] $Destination, [string] $Hash) {
    if ($Hash -notmatch '^[a-fA-F0-9]{64}$') { throw "SHA-256 inválido para $Url" }
    if (-not (Test-Path -LiteralPath $Destination -PathType Leaf) -or
        (Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ine $Hash) {
        $partial = "$Destination.download"
        Invoke-WebRequest -Uri $Url -OutFile $partial
        if ((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash -ine $Hash) {
            throw "La descarga no coincide con el SHA-256 publicado para $Url"
        }
        Move-Item -LiteralPath $partial -Destination $Destination -Force
    }
}

$null = New-Item -ItemType Directory -Path $safeEnrollTools -Force
# Always address the local rustup proxy, even on hosts with a global toolchain.
$rustup = Join-Path $env:CARGO_HOME "bin/rustup$safeEnrollExe"
if (-not (Test-Path -LiteralPath $rustup -PathType Leaf)) {
    $setup = "rustup-init$safeEnrollExe"
    $setupUrl = "https://static.rust-lang.org/rustup/dist/$safeEnrollRustHost/$setup"
    $hashPath = Join-Path $safeEnrollTools "$setup.sha256"
    Invoke-WebRequest -Uri "$setupUrl.sha256" -OutFile $hashPath
    $publishedHash = ((Get-Content -LiteralPath $hashPath -Raw).Trim() -split '\s+')[0]
    $setupPath = Join-Path $safeEnrollTools $setup
    Get-VerifiedDownload $setupUrl $setupPath $publishedHash
    if ($IsLinux) {
        & chmod u+x $setupPath
        if ($LASTEXITCODE -ne 0) { throw 'No se pudo habilitar rustup-init.' }
    }
    & $setupPath -y --no-modify-path --default-host $safeEnrollRustHost --default-toolchain none --profile minimal
    if ($LASTEXITCODE -ne 0) { throw 'Falló rustup-init.' }
}

$toolchainFile = Get-Content -LiteralPath (Join-Path $safeEnrollRoot 'rust-toolchain.toml') -Raw
$rustVersion = [regex]::Match($toolchainFile, '(?m)^channel\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $rustVersion) { throw 'Falta la versión fijada de Rust.' }
& $rustup toolchain install $rustVersion --profile minimal --component rustfmt --component clippy --component rustc-dev --component llvm-tools
if ($LASTEXITCODE -ne 0) { throw "No se pudo instalar Rust $rustVersion." }

$asset = "verus-$safeEnrollVerusVersion-$safeEnrollPlatform.zip"
$assetUrl = "https://github.com/verus-lang/verus/releases/download/release%2F$safeEnrollVerusVersion/$asset"
$assetHash = if ($IsWindows) {
    '40e564b0cb5d2407185a1f0a8c5598734ca2c13878284b53b055fe9cc13002e4'
} else {
    '1cb9ec46bb68674a46697f1abb50b2471eda7bd91604cc5fca616821678acb16'
}
$archive = Join-Path $safeEnrollTools $asset
Get-VerifiedDownload $assetUrl $archive $assetHash
if (-not $safeEnrollVerusPath) {
    if ($IsWindows) {
        Expand-Archive -LiteralPath $archive -DestinationPath $safeEnrollVerusRoot -Force
    } else {
        & unzip -oq $archive -d $safeEnrollVerusRoot
        if ($LASTEXITCODE -ne 0) { throw 'Falló la extracción de Verus.' }
    }
}
. (Join-Path $PSScriptRoot 'env.ps1')
if (-not $safeEnrollVerusPath) { throw 'No se encontró el ejecutable Verus en el artefacto extraído.' }
& $safeEnrollVerusPath.FullName --version
if ($LASTEXITCODE -ne 0) { throw 'Falló la comprobación de la versión de Verus.' }
