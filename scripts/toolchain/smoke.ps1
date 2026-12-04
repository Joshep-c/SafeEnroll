#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
if (-not $safeEnrollVerusPath) { throw 'Ejecuta primero scripts/toolchain/bootstrap.ps1.' }
$verus = $safeEnrollVerusPath.FullName
$examples = Join-Path $safeEnrollRoot 'verification/toolchain'

& $verus (Join-Path $examples 'positive.rs')
if ($LASTEXITCODE -ne 0) { throw 'Verus rechazó el control positivo.' }

$PSNativeCommandUseErrorActionPreference = $false
$negativeText = (& $verus (Join-Path $examples 'negative.rs') 2>&1 | Out-String)
$negativeExit = $LASTEXITCODE
Write-Host $negativeText
if ($negativeExit -eq 0 -or $negativeText -notmatch 'assertion failed' -or
    $negativeText -notmatch 'negative\.rs:5') {
    throw 'El control negativo debe fallar en su aserción deliberada.'
}
