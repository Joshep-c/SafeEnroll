# Validación del toolchain

Windows x64, 4 de diciembre de 2026. Se reutilizó la instalación local en `.tools/`.

| Comprobación | Resultado observado |
| --- | --- |
| `rustup --version` | 1.29.3 |
| `rustc -Vv` | 1.100.0, host `x86_64-pc-windows-msvc`, LLVM 23.1.5 |
| `cargo -V` | 1.100.0 |
| `cargo fmt --version`, `cargo clippy --version` | Rustfmt 1.11.0, Clippy 0.1.100 |
| Verus y Z3 | Verus 0.2026.11.29.f823b28, Z3 4.16.0 x64 de la misma distribución. Incluye `cargo-verus.exe`, `libvstd.rlib` y `vstd.vir`. |
| Compilación nativa | `vswhere` detectó Visual Studio 2022 Community con las herramientas VC++ x86/x64. |

`pwsh -NoProfile -File scripts/toolchain/smoke.ps1` terminó con código 0. El control positivo produjo `1 verified, 0 errors`. El negativo produjo `0 verified, 1 errors` en la aserción deliberada de `negative.rs:5`. El control se ejecutó fuera del sandbox porque la ejecución dentro de él quedó sin respuesta. Estas pruebas verifican el funcionamiento del entorno.

Los contratos aprobados corresponden al commit `936755aef55b4be089c565b4fd649eabe0346fe0` y al objeto Git `d796eb84e58c9f98f55048cdeaab52d8af1112cd` de `docs/contratos-verus.md`.
