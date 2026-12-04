# Comprobación y publicación

## Validar antes del envío

Desde la raíz en PowerShell 7, selecciona el entorno local ya instalado. Si el checkout es nuevo, ejecuta primero `./scripts/toolchain/bootstrap.ps1`. Linux x64 requiere un compilador nativo y `unzip`.

```powershell
. ./scripts/toolchain/env.ps1
cargo fetch --locked
./scripts/ci.ps1
```

El script deja un directorio por ejecución en `.tools/ci-evidence/`. Registra la revisión, controles de Verus, compilación verificada, pruebas, diagnósticos de P10 y mutaciones. Un fallo inesperado del verificador, de las pruebas o de la clasificación de los siete mutantes falla el job. Los jobs de GitHub conservan esos registros en el artefacto `safeenroll-verification`.

La verificación local usa Windows x64. La ejecución remota de `ubuntu-24.04` pasó en el commit `d41762545c7290a619e2f802818bdaae4b436b0b`, corrida [47380985134](https://github.com/Joshep-c/SafeEnroll/actions/runs/47380985134). Ese primer ciclo detectó que el bootstrap debía tolerar y escribir el `PATH` nativo en PowerShell Linux y que el código de salida del rechazo formal esperado debía limpiarse después de validar todos los resultados. El job exitoso conservó el artefacto `safeenroll-verification`. El workflow usa `Cargo.lock`, Rust 1.100.0 y el artefacto oficial de Verus con huella SHA-256 fijada por plataforma. Las acciones externas se fijan por commit. [Upload Artifact v4.6.2](https://github.com/actions/upload-artifact/releases/tag/v4.6.2).

## Publicar cuando haya autorización

Comprueba `origin` y sustituye `OWNER/REPO` por el destino autorizado. Si `origin` todavía no existe, créalo solo cuando se haya definido ese destino. Conserva el historial remoto y revisa cualquier divergencia antes de enviar.

```powershell
git status --short --branch
git remote -v
git ls-remote --heads origin
gh auth status
git push -u origin main
gh run list -R OWNER/REPO --workflow verification.yml --branch main --limit 5
gh run watch RUN_ID -R OWNER/REPO --exit-status
gh run download RUN_ID -R OWNER/REPO -n safeenroll-verification -D .tools/ci-remote
```

Usa el ID asociado al commit recién enviado. Si el workflow está visible pero el primer envío no inició una ejecución, prueba `gh workflow run verification.yml -R OWNER/REPO --ref main` y vuelve a listar. El repositorio local conserva la evidencia de Windows mientras se valida el runner remoto.
