"""Rebuild the historical catalog and synthetic roster for the SafeEnroll MVP."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

import pdfplumber


PERIOD = "2026-III"
SOURCE_SHA256 = "c77388227e83bbb5af979c6390541f2a8afd84870debc5d0c9b1a8dde986986c"
SOURCE_PAGES = 22
SYNTHETIC_CAPACITY = 30
ROSTER_SIZE = 1000
OBSERVED_GROUP = 281
DAYS = {
    "LUNES": 1,
    "MARTES": 2,
    "MIÉRCOLES": 3,
    "MIERCOLES": 3,
    "JUEVES": 4,
    "VIERNES": 5,
    "SÁBADO": 6,
    "SABADO": 6,
}
TIME = re.compile(r"(?:[01]\d|2[0-3]):[0-5]\d")
GROUP_LABEL = re.compile(r"(?P<workshop>.+) [A-Z]-? *\d+")


def text(cell):
    """Replace document layout whitespace between visible words with a space."""
    return " ".join((cell or "").split())


def extract_catalog(pdf_path):
    if sha256(pdf_path.read_bytes()).hexdigest() != SOURCE_SHA256:
        raise ValueError("El PDF no coincide con la huella de la fuente 2026-III.")

    groups = []
    with pdfplumber.open(pdf_path) as document:
        if len(document.pages) != SOURCE_PAGES:
            raise ValueError(f"Se esperaban {SOURCE_PAGES} páginas.")

        for page in document.pages:
            page_number = page.page_number
            tables = page.extract_tables()
            if len(tables) != 1 or any(len(row) != 6 for row in tables[0]):
                raise ValueError(f"Estructura de tabla inesperada en la página {page_number}.")

            page_intervals = Counter()
            for row in tables[0]:
                number, label, day, start, end, venue = map(text, row)
                if not any((number, label, day, start, end, venue)):
                    continue
                if page_number == 1 and not groups and not number.isdecimal():
                    continue  # Three extracted header rows before the first numbered group.

                if number:
                    if not number.isdecimal() or int(number) != len(groups) + 1:
                        raise ValueError(f"Numeración inesperada: {number!r}, página {page_number}.")
                    group_id = int(number)
                    groups.append({
                        "id": group_id,
                        "label": "",
                        "capacity": SYNTHETIC_CAPACITY,
                        "enrollment_enabled": group_id != OBSERVED_GROUP,
                        "source_page": page_number,
                        "sessions": [],
                    })

                # Rows split across pages still belong to the latest numbered group.
                group = groups[-1]
                if label:
                    if group["label"]:
                        raise ValueError(f"Etiqueta inesperada en el grupo {group['id']}: {label}")
                    group["label"] = label
                    group["label_source_page"] = page_number

                if any((day, start, end, venue)):
                    if (
                        day not in DAYS or not TIME.fullmatch(start)
                        or not TIME.fullmatch(end) or start >= end or not venue
                    ):
                        raise ValueError(f"Sesión incompleta o inválida en la página {page_number}: {row!r}")
                    group["sessions"].append({
                        "weekday": DAYS[day],
                        "day_label": day,
                        "start": start,
                        "end": end,
                        "venue": venue,
                        "source_page": page_number,
                    })
                    page_intervals[(start, end)] += 1

            # Independently account for every printed time pair, including repetitions.
            printed_intervals = Counter(re.findall(r"(\d\d:\d\d)\s+(\d\d:\d\d)", page.extract_text()))
            if page_intervals != printed_intervals:
                raise ValueError(f"Las horas de la tabla no cuadran en la página {page_number}.")

    workshop_ids = {}
    if len(groups) != 287:
        raise ValueError(f"Se esperaban 287 grupos, encontrados {len(groups)}.")
    for group in groups:
        match = GROUP_LABEL.fullmatch(group["label"])
        if not match or len(group["sessions"]) != 2:
            raise ValueError(f"El grupo {group['id']} necesita etiqueta y dos sesiones.")
        workshop = match.group("workshop")
        group["workshop_name"] = workshop
        group["workshop_id"] = workshop_ids.setdefault(workshop, group["id"])

    # Preserve the institutional source reading and exclude only this group from enrollment.
    observed = groups[OBSERVED_GROUP - 1]
    session = observed["sessions"][0]
    if observed["label"] != "VÓLEY C-2" or (session["weekday"], session["start"], session["end"]) != (1, "03:40", "04:47"):
        raise ValueError("Cambió la fila observada de Vóley C-2.")
    observed["observation"] = "Horario del lunes 03:40–04:47 pendiente de confirmación por UPACDR."

    return {
        "schema_version": 1,
        "period": PERIOD,
        "source": {
            "title": "Horarios Talleres Extracurriculares Artísticos y Deportivos de la UPACDR–UNSA",
            "file_name": "HORARIOS TALLERES EXTRACURRICULARES 2026-III env.pdf",
            "sha256": SOURCE_SHA256,
            "pages": SOURCE_PAGES,
            "document_kind": "historical",
            "announced_start": "2026-10-05",
        },
        "capacity_origin": "synthetic",
        "groups": groups,
    }


def synthetic_roster():
    return {
        "schema_version": 1,
        "period": PERIOD,
        "synthetic": True,
        "student_codes": [f"DEMO-{index:04d}" for index in range(1, ROSTER_SIZE + 1)],
    }


def save_or_check(path, data, check):
    encoded = (json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    if check:
        # Git may check out text files with CRLF on Windows.
        if path.read_text(encoding="utf-8").encode("utf-8") != encoded:
            raise ValueError(f"{path.name} no coincide con la reconstrucción.")
    else:
        path.write_bytes(encoded)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", type=Path, help="ruta al PDF original de horarios 2026-III")
    parser.add_argument("--check", action="store_true", help="compara los datos versionados sin escribir")
    options = parser.parse_args()
    output = Path(__file__).resolve().parent
    catalog = extract_catalog(options.pdf)
    roster = synthetic_roster()
    save_or_check(output / "catalogo-unsa-2026-iii.json", catalog, options.check)
    save_or_check(output / "padron-sintetico.json", roster, options.check)
    groups = catalog["groups"]
    print(
        f"{catalog['source']['pages']} páginas, {len(groups)} grupos, "
        f"{sum(len(group['sessions']) for group in groups)} sesiones, "
        f"{len({group['workshop_id'] for group in groups})} talleres, "
        f"{len(roster['student_codes'])} estudiantes ficticios."
    )


if __name__ == "__main__":
    main()
