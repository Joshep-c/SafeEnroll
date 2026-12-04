# Dot-source from PowerShell 7 to select this checkout's toolchain.
$safeEnrollRoot = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$safeEnrollTools = Join-Path $safeEnrollRoot '.tools'
$safeEnrollVerusVersion = '0.2026.11.29.f823b28'
if ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64' -or -not ($IsWindows -or $IsLinux)) {
    throw 'El bootstrap de SafeEnroll requiere Windows x64 o Linux x64.'
}

$safeEnrollPlatform = if ($IsWindows) { 'x86-win' } else { 'x86-linux' }
$safeEnrollRustHost = if ($IsWindows) { 'x86_64-pc-windows-msvc' } else { 'x86_64-unknown-linux-gnu' }
$safeEnrollExe = if ($IsWindows) { '.exe' } else { '' }
$safeEnrollVerusRoot = Join-Path $safeEnrollTools "verus-$safeEnrollVerusVersion-$safeEnrollPlatform"
$env:CARGO_HOME = Join-Path $safeEnrollTools 'cargo'
$env:RUSTUP_HOME = Join-Path $safeEnrollTools 'rustup'
$safeEnrollVerusPath = Get-ChildItem -LiteralPath $safeEnrollVerusRoot -Filter "verus$safeEnrollExe" -File -Recurse -ErrorAction SilentlyContinue |
    Select-Object -First 1
$safeEnrollPathEntries = @((Join-Path $env:CARGO_HOME 'bin'))
if ($safeEnrollVerusPath) { $safeEnrollPathEntries += $safeEnrollVerusPath.DirectoryName }
$safeEnrollExistingPathEntries = @()
if (-not [string]::IsNullOrWhiteSpace($env:PATH)) {
    $safeEnrollExistingPathEntries = @($env:PATH.Split([IO.Path]::PathSeparator) | Where-Object { $_ })
}
$safeEnrollCombinedPathEntries = @($safeEnrollPathEntries) + @($safeEnrollExistingPathEntries)
$env:PATH = ($safeEnrollCombinedPathEntries | Select-Object -Unique) -join [IO.Path]::PathSeparator
