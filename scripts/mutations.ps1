#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. (Join-Path $PSScriptRoot 'toolchain/env.ps1')

$domain = 'crates/domain/src/lib.rs'
$studentsFirst = @'
    if !known_student(catalog.students.as_slice(), request.student.as_slice()) {
        return Outcome::UnknownStudent;
    }
    if !bytes_eq(catalog.period.as_slice(), request.period.as_slice()) {
        return Outcome::UnknownPeriod;
    }
'@ -replace "`r`n", "`n"
$periodFirst = @'
    if !bytes_eq(catalog.period.as_slice(), request.period.as_slice()) {
        return Outcome::UnknownPeriod;
    }
    if !known_student(catalog.students.as_slice(), request.student.as_slice()) {
        return Outcome::UnknownStudent;
    }
'@ -replace "`r`n", "`n"
$cases = @(
    ,@('sobrecupo', 'count_occupied(entries, request.group) >= group.capacity as usize', 'count_occupied(entries, request.group) > group.capacity as usize')
    ,@('rechazar-validas', 'Outcome::Confirmed { group: request.group, workshop_id: group.workshop_id }', 'Outcome::Full')
    ,@('duplicidad', 'if already_enrolled(entries, request, group.workshop_id) {', 'if already_enrolled(entries, request, group.workshop_id) && false {')
    ,@('cruce', 'if schedule_conflicts(catalog, entries, request, group) {', 'if schedule_conflicts(catalog, entries, request, group) && false {')
    ,@('precedencia', $studentsFirst, $periodFirst)
    ,@('rechazo-modifica', 'let outcome = evaluate(catalog, state.records.as_slice(), &request);', 'let outcome = evaluate(catalog, state.records.as_slice(), &request); if !(matches!(outcome, Outcome::Confirmed { .. })) { state.records.clear(); }')
    ,@('idempotencia', 'return if record.request.group == request.group {', 'return if record.request.group != request.group {')
)

$scratch = Join-Path $safeEnrollTools "mutations/$([Guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $scratch -Force
foreach ($entry in @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'crates', 'src', 'data', 'web')) {
    Copy-Item -LiteralPath (Join-Path $safeEnrollRoot $entry) -Destination $scratch -Recurse
}

Push-Location -LiteralPath $scratch
try {
    $original = (Get-Content -LiteralPath $domain -Raw) -replace "`r`n", "`n"
    & verus --crate-type lib $domain 2>&1 |
        Set-Content -LiteralPath 'original.log' -Encoding utf8
    if ($LASTEXITCODE -ne 0) { throw "La verificación de referencia falló. Consulta $scratch/original.log." }
    foreach ($case in $cases) {
        $name, $before, $after = $case
        if ([regex]::Matches($original, [regex]::Escape($before)).Count -ne 1) {
            [pscustomobject]@{ mutacion = $name; resultado = 'inválido'; detalle = 'El anclaje no es único' }
            continue
        }
        Set-Content -LiteralPath $domain -Value ($original.Replace($before, $after)) -Encoding utf8NoBOM -NoNewline
        & cargo check -p safeenroll-domain --locked --offline 2>&1 |
            Set-Content -LiteralPath "$name.compile.log" -Encoding utf8
        if ($LASTEXITCODE -ne 0) {
            $classification = 'inválido'
            $detail = "$name.compile.log"
        } else {
            $output = & verus --crate-type lib $domain 2>&1 | Out-String
            $exit = $LASTEXITCODE
            Set-Content -LiteralPath "$name.verify.log" -Value $output -Encoding utf8
            $detail = "$name.verify.log"
            if ($exit -eq 0) { $classification = 'superviviente' }
            elseif ($output -match 'verification results::\s+\d+ verified, [1-9]\d* errors') { $classification = 'detectado' }
            else { $classification = 'inválido' }
        }
        [pscustomobject]@{ mutacion = $name; resultado = $classification; detalle = Join-Path $scratch $detail }
    }
} finally {
    Pop-Location
}
