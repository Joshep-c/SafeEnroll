const byId = (id) => document.getElementById(id);
const controls = {
  student: byId("student"),
  students: byId("student-list"),
  search: byId("workshop-search"),
  day: byId("day-filter"),
  groups: byId("group-list"),
  count: byId("catalog-count"),
  more: byId("show-more"),
  enrollmentStatus: byId("enrollment-status"),
  enrollments: byId("enrollment-list"),
  scenario: byId("scenario"),
  requestCount: byId("request-count"),
  labButton: byId("run-lab"),
  labStatus: byId("lab-status"),
  labResults: byId("lab-results"),
};

const days = ["", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
const number = new Intl.NumberFormat("es-PE");
const time = new Intl.NumberFormat("es-PE", { maximumFractionDigits: 2 });
const studentCodes = new Set();
const retries = new Map();
let period = "";
let groups = [];
let availability = {};
let selected = "";
let shown = 12;
let pending = false;
let reading = 0;

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function status(node, text, error = false) {
  node.textContent = text;
  node.classList.toggle("error", error);
}

async function json(path, options) {
  const response = await fetch(path, options);
  if (!response.ok) throw new Error("El servidor no pudo completar la solicitud.");
  return response.json();
}

const post = (payload) => ({
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify(payload),
});

const searchText = (text) => text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

async function refreshCatalog() {
  const catalog = await json("/api/catalog");
  ({ period, groups, availability } = catalog);
  renderGroups();
}

function renderGroup(group) {
  const article = element("article", undefined, "group");
  const summary = element("div");
  summary.append(element("h3", group.label));
  const times = element("ul", undefined, "session-list");
  for (const session of group.sessions) {
    const row = element("li", undefined, "session");
    const weekday = element("abbr", days[session.weekday], "weekday");
    weekday.title = session.day_label;
    row.append(weekday, element("span", `${session.start}–${session.end}`, "time"),
      element("span", session.venue, "venue"));
    times.append(row);
  }
  summary.append(times);
  if (group.observation) summary.append(element("p", group.observation, "observation"));

  const actions = element("div", undefined, "group-actions");
  const available = availability[group.id];
  const label = !group.enrollment_enabled ? "Matrícula deshabilitada" :
    available === 0 ? "Sin cupo" : `${available} de ${group.capacity} disponibles`;
  actions.append(element("p", label, "availability"));
  const button = element("button", "Matricular");
  button.type = "button";
  button.disabled = !selected || pending || !group.enrollment_enabled || available === 0;
  button.setAttribute("aria-label", `Matricular en ${group.label}`);
  button.addEventListener("click", () => enroll(group));
  actions.append(button);
  article.append(summary, actions);
  return article;
}

function renderGroups() {
  if (!period) return;
  const term = searchText(controls.search.value.trim());
  const day = Number(controls.day.value);
  const matching = groups.filter((group) => searchText(group.label).includes(term) &&
    (!day || group.sessions.some((session) => session.weekday === day)));
  controls.count.textContent = matching.length === 1 ? "1 grupo" : `${number.format(matching.length)} grupos`;
  controls.groups.replaceChildren(...matching.slice(0, shown).map(renderGroup));
  if (matching.length === 0) {
    controls.groups.append(element("p", "Prueba otro nombre o día.", "group"));
  }
  controls.more.hidden = shown >= matching.length;
}

async function refreshEnrollments() {
  const version = ++reading;
  if (!selected) {
    controls.enrollments.replaceChildren();
    status(controls.enrollmentStatus, "Selecciona un código válido del padrón.");
    return;
  }
  const records = await json(`/api/students/${encodeURIComponent(selected)}/enrollments`);
  if (version !== reading) return;
  const labels = new Map(groups.map((group) => [group.id, group.label]));
  controls.enrollments.replaceChildren(...records.map((record) =>
    element("li", labels.get(record.group) ?? `Grupo ${record.group}`)));
  status(controls.enrollmentStatus, records.length === 0
    ? "Este estudiante aún no tiene matrículas."
    : `Matrículas de ${selected}`);
}

async function enroll(group) {
  if (!selected || pending) return;
  const student = selected;
  const retry = `${student}/${period}/${group.id}`;
  const key = retries.get(retry) ?? crypto.randomUUID();
  retries.set(retry, key);
  pending = true;
  renderGroups();
  status(controls.enrollmentStatus, "Registrando matrícula…");
  let outcome;
  try {
    outcome = await json("/api/enrollments", post({ student, period, key, group: group.id }));
    retries.delete(retry);
  } catch {
    status(controls.enrollmentStatus, "No se recibió el resultado. Puedes volver a pulsar Matricular para consultarlo con la misma clave.", true);
  } finally {
    pending = false;
    renderGroups();
  }
  if (!outcome) return;
  try {
    await Promise.all([refreshCatalog(), refreshEnrollments()]);
  } catch {
    status(controls.enrollmentStatus, `${outcome.message} No se pudo actualizar la vista.`, true);
    return;
  }
  if (selected === student) status(controls.enrollmentStatus, outcome.message, !outcome.confirmed);
}

function renderLabArm(title, metrics, maximum) {
  const article = element("article", undefined, "lab-result");
  article.append(element("h3", title));
  const meter = element("meter");
  meter.max = maximum;
  meter.value = metrics.final_occupied;
  meter.high = metrics.capacity;
  meter.optimum = 0;
  meter.setAttribute("aria-label", `Ocupación final ${metrics.final_occupied} frente a ${metrics.capacity} cupos`);
  article.append(meter);
  const summary = element("dl");
  for (const [label, value] of [
    ["Solicitudes", metrics.requests], ["Aceptadas", metrics.accepted],
    ["Rechazadas", metrics.rejected], ["Capacidad", metrics.capacity],
    ["Ocupadas, inicial a final", `${metrics.initial_occupied} → ${metrics.final_occupied}`],
    ["Disponibles, inicial a final", `${metrics.initial_available} → ${metrics.final_available}`],
    ["Tiempo", `${time.format(metrics.elapsed_ms)} ms`],
  ]) {
    const row = element("div");
    row.append(element("dt", label), element("dd", typeof value === "number" ? number.format(value) : value));
    summary.append(row);
  }
  article.append(summary);
  if (metrics.violations.length) {
    const list = element("ul", undefined, "error");
    for (const violation of metrics.violations) list.append(element("li", violation));
    article.append(list);
  } else article.append(element("p", "Sin violaciones observadas."));
  return article;
}

byId("catalog-filter").addEventListener("submit", (event) => event.preventDefault());
for (const input of [controls.search, controls.day]) {
  input.addEventListener("input", () => { shown = 12; renderGroups(); });
}
controls.more.addEventListener("click", () => { shown += 12; renderGroups(); });
controls.student.addEventListener("input", () => {
  const value = controls.student.value.trim();
  selected = studentCodes.has(value) ? value : "";
  renderGroups();
  refreshEnrollments().catch(() => status(controls.enrollmentStatus, "No se pudieron consultar las matrículas.", true));
});
controls.scenario.addEventListener("change", () => {
  controls.requestCount.disabled = controls.scenario.value !== "over-demand";
});

byId("lab-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (controls.labButton.disabled) return;
  controls.labButton.disabled = true;
  controls.labResults.replaceChildren();
  status(controls.labStatus, "Ejecutando ambos escenarios…");
  try {
    const payload = { scenario: controls.scenario.value };
    if (payload.scenario === "over-demand") payload.requests = Number(controls.requestCount.value);
    const result = await json("/api/lab/run", post(payload));
    const maximum = Math.max(1, result.protected.capacity, result.reference.capacity,
      result.protected.final_occupied, result.reference.final_occupied);
    controls.labResults.replaceChildren(renderLabArm("SafeEnroll", result.protected, maximum),
      renderLabArm("Referencia", result.reference, maximum));
    status(controls.labStatus, `Ejecución terminada. Grupos evaluados ${result.group_ids.join(", ")}.`);
  } catch {
    status(controls.labStatus, "No se pudo ejecutar el experimento. Vuelve a intentarlo.", true);
  } finally {
    controls.labButton.disabled = false;
  }
});

Promise.all([refreshCatalog(), json("/api/students")]).then(([, students]) => {
  for (const student of students) {
    studentCodes.add(student);
    controls.students.append(element("option", student));
  }
  controls.student.disabled = false;
}).catch(() => status(controls.count, "No se pudo cargar el catálogo o el padrón. Recarga la página.", true));
