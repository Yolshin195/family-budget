// Скриншоты «Обзора» для лендинга на трёх языках: headless Chromium открывает демо гостя и снимает 1280×800.
// Приложение с демо-данными запущено локально (`make dev`), браузер — CHROMIUM, адрес — APP_URL:
//   npm run screenshot   → web/brand/overview.<ru|en|th>.png → `npm run assets` → crates/app/static/overview.<язык>.webp
// Один язык: SHOT_LANG=en npm run screenshot.
import puppeteer from 'puppeteer-core';

const base = process.env.APP_URL || 'http://localhost:8080';
const langs = process.env.SHOT_LANG ? [process.env.SHOT_LANG] : ['ru', 'en', 'th'];
for (const lang of langs) {
  // Новый браузер на каждый язык: гость входит заново, cookie прошлого языка не мешают.
  const browser = await puppeteer.launch({
    executablePath: process.env.CHROMIUM || '/usr/bin/chromium-browser',
    args: ['--no-sandbox', '--disable-dev-shm-usage', ...(process.env.HOST_RULES ? [`--host-resolver-rules=${process.env.HOST_RULES}`] : [])],
  });
  const page = await browser.newPage();
  await page.setViewport({ width: 1280, height: 800, deviceScaleFactor: 2 });
  await page.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'light' }]);
  await page.goto(`${base}/?lang=${lang}`, { waitUntil: 'networkidle0' });
  await Promise.all([page.waitForNavigation({ waitUntil: 'networkidle0' }), page.click('form[action="/demo"] button')]);
  // Убрать баннер «только просмотр».
  await page.evaluate(() => document.querySelector('.readonly-banner')?.remove());
  const path = `web/brand/overview.${lang}.png`;
  await page.screenshot({ path, clip: { x: 0, y: 0, width: 1280, height: 800 } });
  await browser.close();
  console.log(`${path} готов:`, page.url());
}
