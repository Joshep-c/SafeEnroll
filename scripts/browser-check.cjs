const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs/promises');
const { spawn } = require('node:child_process');
const { createHash } = require('node:crypto');
const { setTimeout: delay } = require('node:timers/promises');
const { chromium } = require(process.env.SAFEENROLL_PLAYWRIGHT || 'playwright');

const origin = process.env.SAFEENROLL_URL || 'http://127.0.0.1:3000';
const output = path.resolve(__dirname, '../verification/results/browser');
const checks = [];
const consoleErrors = [];
function observe(page) {
  page.on('pageerror', error => consoleErrors.push(error.message));
  page.on('console', message => {
    if (message.type() === 'error') consoleErrors.push(`${message.location().url} ${message.text()}`);
  });
}
async function contains(page, selector, value) {
  await page.locator(selector).filter({hasText: value}).first().waitFor();
}
async function enter(page, student) {
  await page.goto(origin);
  await contains(page, '#catalog-count', '287 grupos');
  await page.locator('#student:not(:disabled)').fill(student);
}
function card(page, title) {
  return page.locator('article.group').filter({has: page.getByRole('heading', {name: title, exact: true})});
}
async function run(binaryHash) {
  await fs.mkdir(output, {recursive: true});
  const browser = await chromium.launch(process.env.SAFEENROLL_BROWSER
    ? {executablePath: process.env.SAFEENROLL_BROWSER} : {});
  try {
    const desktop = await browser.newContext({viewport: {width: 1440, height: 1000}});
    const first = await desktop.newPage();
    const second = await desktop.newPage();
    observe(first);
    observe(second);
    await enter(first, 'DEMO-0001');
    await enter(second, 'DEMO-0002');
    const a1 = 'ACONDICIONAMIENTO FÍSICO A-1';
    await card(first, a1).getByText('08:00–09:07', {exact: true}).first().waitFor();
    await card(first, a1).locator('.venue').first().waitFor();
    assert.match(await card(first, a1).locator('.availability').textContent(), /1 de 1/);
    await first.locator('#workshop-search').fill('Voley C-2');
    await contains(first, '#group-list', 'Matrícula deshabilitada');
    await first.locator('#day-filter').selectOption('1');
    await contains(first, '#catalog-count', '1 grupo');
    await first.locator('#day-filter').selectOption('6');
    await contains(first, '#catalog-count', '0 grupos');
    await first.locator('#day-filter').selectOption('');
    await first.locator('#workshop-search').fill('');
    await first.screenshot({path: path.join(output, '01-catalogo.png')});
    checks.push('Catálogo, padrón, horarios, ambientes, filtros y grupo observado');

    await card(first, a1).getByRole('button').click();
    await contains(first, '#enrollment-status', 'Matrícula confirmada');
    await contains(first, '#enrollment-list', a1);
    await first.screenshot({path: path.join(output, '02-matricula.png')});
    await card(second, a1).getByRole('button').click();
    await contains(second, '#enrollment-status', 'no tiene cupos disponibles');
    await second.screenshot({path: path.join(output, '03-sin-cupo.png')});
    await card(first, 'ACONDICIONAMIENTO FÍSICO A-2').getByRole('button').click();
    await contains(first, '#enrollment-status', 'Ya tienes una matrícula');
    await first.locator('#workshop-search').fill('Caricatura A-7');
    await card(first, 'CARICATURA A-7').getByRole('button').click();
    await contains(first, '#enrollment-status', 'se superpone');
    assert.equal(await first.locator('#enrollment-list li').count(), 1);
    checks.push('Alta, consulta, última plaza desde dos pestañas, duplicidad y cruce');

    await first.getByRole('link', {name: 'Laboratorio'}).click();
    assert.equal(new URL(first.url()).hash, '#laboratorio');
    await first.locator('#scenario').selectOption('over-demand');
    await first.locator('#request-count').selectOption('100');
    const responsePromise = first.waitForResponse(response =>
      response.url().endsWith('/api/lab/run') && response.request().method() === 'POST');
    await first.locator('#run-lab').click();
    const report = await (await responsePromise).json();
    assert.equal(report.protected.requests, 100);
    assert.equal(report.protected.accepted, 30);
    assert.equal(report.protected.rejected, 70);
    assert.equal(report.protected.violations.length, 0);
    assert.equal(report.reference.final_occupied, 100);
    await contains(first, '#lab-status', 'Ejecución terminada');
    assert.deepEqual(await first.locator('#lab-results meter').evaluateAll(meters =>
      meters.map(meter => [meter.value, meter.max])), [[30, 100], [100, 100]]);
    await first.locator('#laboratorio').screenshot({path: path.join(output, '04-laboratorio.png')});
    assert.equal(await first.locator('#enrollment-list li').count(), 1);
    checks.push('Navegación y laboratorio aislado con resultados de 100 solicitudes');

    const mobile = await browser.newPage({viewport: {width: 390, height: 844}, isMobile: true, deviceScaleFactor: 1, hasTouch: true});
    observe(mobile);
    await enter(mobile, 'DEMO-0001');
    assert.ok(await mobile.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'desborde horizontal');
    await mobile.getByRole('link', {name: 'Matrículas'}).click();
    await contains(mobile, '#enrollment-list', a1);
    await contains(mobile, '#enrollment-status', 'Matrículas de DEMO-0001');
    await mobile.screenshot({path: path.join(output, '05-movil.png')});
    checks.push('Vista a 390 px, sin desborde, con navegación y matrícula');
    assert.deepEqual(consoleErrors, []);
    await fs.writeFile(path.join(output, 'ejecucion.json'), JSON.stringify({
      browser: browser.version(), binary_sha256: binaryHash, checks,
      console_errors: consoleErrors, laboratory: report,
    }, null, 2) + '\n');
    console.log(checks.join('\n'));
  } finally {
    await browser.close();
  }
}
async function main() {
  const exe = path.resolve(__dirname, '../target/debug/safeenroll' +
    (process.platform === 'win32' ? '.exe' : ''));
  const binaryHash = process.env.SAFEENROLL_URL ? null :
    createHash('sha256').update(await fs.readFile(exe)).digest('hex');
  const owned = process.env.SAFEENROLL_URL ? null : spawn(exe, [], {
    env: {...process.env, SAFEENROLL_CAPACITIES: '{"1":1}'},
    windowsHide: true,
  });
  let startupError;
  owned?.on('error', error => { startupError = error; });
  try {
    if (owned) {
      let ready = false;
      for (let i = 0; i < 30 && !ready; i++) {
        if (startupError) throw startupError;
        if (owned.exitCode !== null) throw new Error(`SafeEnroll terminó con ${owned.exitCode}`);
        ready = await fetch(`${origin}/healthz`).then(response => response.ok, () => false);
        if (!ready) await delay(200);
      }
      assert.ok(ready, 'El servidor no respondió');
    }
    await run(binaryHash);
  } finally {
    owned?.kill();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
