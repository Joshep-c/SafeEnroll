# Datos del MVP

## Catálogo histórico de la UNSA

`catalogo-unsa-2026-iii.json` transcribe el horario de talleres extracurriculares artísticos y deportivos de UPACDR–UNSA para el período 2026-III. Contiene **41 talleres, 287 grupos y 574 sesiones** obtenidos de las 22 páginas del PDF. El valor de 30 cupos por grupo es sintético y editable en el catálogo que se cargue para una ejecución. El PDF únicamente proporciona los datos históricos del horario.

- `id` corresponde al número publicado del grupo. `workshop_id` identifica al taller por el número de su primer grupo en el documento. Ambos identificadores se interpretan dentro del período.
- `label`, `day_label` y `venue` preservan el texto visible del PDF, incluidos tildes, grafías y abreviaturas. Solo se normalizan espacios y saltos de línea de maquetación. `workshop_name` conserva el nombre del taller sin el código de grupo.
- `weekday` usa ISO 8601 (lunes = 1). `start` y `end` conservan las horas publicadas en formato `HH:MM` y se interpretan como hora local de Lima. Las sesiones conservan su propio ambiente y su propia página de origen.
- `source_page` en un grupo registra la página del número. `label_source_page` registra dónde aparece su etiqueta. Por ejemplo, Ajedrez A-4 tiene su número en la página 1 y su etiqueta en la página 2.
- El grupo **281 (Vóley C-2)** conserva el lunes 03:40–04:47 y el martes 15:37–16:44 de la página 22. Está observado y tiene `enrollment_enabled: false` hasta que UPACDR confirme el horario.

El inicio anunciado en el documento, 5 de octubre de 2026, se registra en `source.announced_start`. La huella SHA-256 del archivo original se registra en `source.sha256`. El PDF se conserva fuera del repositorio.

## Padrón sintético

`padron-sintetico.json` contiene 1 000 códigos ficticios estables y únicos, desde `DEMO-0001` hasta `DEMO-1000`. La cantidad permite pruebas con 1 000 identidades distintas. El archivo solo contiene códigos del prototipo.

## Reproducir la extracción

El extractor requiere Python 3 y `pdfplumber 0.11.9`, la versión utilizada para preparar estos datos. Desde la raíz del repositorio, reemplaza la ruta del ejemplo por la del PDF.

```powershell
python data/prepare_catalog.py "C:/ruta/HORARIOS TALLERES EXTRACURRICULARES 2026-III env.pdf" --check
```

`--check` reconstruye el catálogo y el padrón en memoria y los compara con los JSON versionados. Si se ejecuta sin esa opción, los genera de nuevo a partir de la fuente con la capacidad sintética predeterminada. El extractor valida la huella, las columnas, la secuencia de grupos y las dos sesiones por grupo. También contrasta por página el conjunto de horas, con sus repeticiones, extraído de la tabla con una lectura de texto independiente del trazado de las celdas.
