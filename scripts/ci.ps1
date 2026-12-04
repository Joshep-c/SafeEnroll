#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. (Join-Path $PSScriptRoot 'toolchain/env.ps1')

$evidence = Join-Path $safeEnrollTools "ci-evidence/$([Guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $evidence -Force
Write-Host "Evidencia en $evidence"

function Invoke-Checked([string]$Name, [string]$Command, [string[]]$Arguments) {
    & $Command @Arguments 2>&1 | Tee-Object -FilePath (Join-Path $evidence "$Name.log") | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "$Name terminó con código $LASTEXITCODE." }
}

Push-Location -LiteralPath $safeEnrollRoot
try {
    $revision = git rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo registrar la revisión de origen.' }
    $revision | Set-Content -LiteralPath (Join-Path $evidence 'revision.txt') -Encoding utf8NoBOM
    Invoke-Checked 'toolchain' 'pwsh' @('-NoProfile', '-File', './scripts/toolchain/smoke.ps1')
    Invoke-Checked 'verus-build' 'cargo' @('verus', 'build', '--locked', '--offline')
    Invoke-Checked 'precedence' 'verus' @('verification/concurrency/precedence.rs')
    Invoke-Checked 'publication-hook' 'verus' @('verification/concurrency/publication_hook.rs')

    $negative = & verus --cfg rwlock_negative verification/concurrency/publication_hook.rs 2>&1 | Out-String
    $negativeExit = $LASTEXITCODE
    $negative | Set-Content -LiteralPath (Join-Path $evidence 'rwlock-negative.log') -Encoding utf8NoBOM
    if ($negativeExit -ne 1 -or
        $negative -notmatch 'open_atomic_invariant cannot contain non-atomic operations' -or
        $negative -notmatch 'handle\.release_write\(value\)') {
        throw 'La comprobación negativa del RwLock no produjo el rechazo de atomicidad esperado.'
    }

    Invoke-Checked 'tests' 'cargo' @('test', '--workspace', '--locked', '--offline')
    Invoke-Checked 'web-syntax' 'node' @('--check', 'web/app.js')

    $mutants = @(./scripts/mutations.ps1)
    $mutants | Format-Table -AutoSize | Out-Host
    $report = foreach ($mutant in $mutants) {
        $detail = $mutant.detalle
        if (Test-Path -LiteralPath $detail -PathType Leaf) {
            $name = Split-Path -Leaf $detail
            Copy-Item -LiteralPath $detail -Destination (Join-Path $evidence $name)
            $detail = $name
        }
        [pscustomobject]@{ mutacion = $mutant.mutacion; resultado = $mutant.resultado; detalle = $detail }
    }
    ConvertTo-Json -InputObject @($report) -Depth 4 |
        Set-Content -LiteralPath (Join-Path $evidence 'mutations.json') -Encoding utf8NoBOM
    if ($mutants.Count -ne 7 -or @($mutants | Where-Object resultado -ne 'detectado').Count) {
        throw 'La evaluación debe detectar formalmente los siete mutantes.'
    }
} finally {
    Pop-Location
}

# The mutation suite ends with an expected Verus rejection; do not leak its native exit code.
exit 0
