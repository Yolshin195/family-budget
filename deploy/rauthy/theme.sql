-- Страницы Rauthy (вход, регистрация, кабинет) в стиле приложения: цвета, скругление, логотип, название.
-- База rauthy, версия Rauthy — 0.38 (таблицы themes и client_logos). Применяют `make rauthy-theme` и
-- scripts/deploy-vds.sh (install, update, sign-in); после изменений Rauthy нужно перезапустить — он их кэширует.
-- Повторный запуск ничего не меняет, а настроенное вручную (Admin → Clients → Branding) не перезаписывается.
-- Печатает по строке на каждое изменение.
--
-- Цвета — из styles/app.css (canvas, line, text, accent, danger) в HSL. light и dark — структура ThemeCss в том виде,
-- в каком её пишет сам Rauthy (bincode). Поменять: задать цвета в Admin → Clients → Branding на локальном стенде и
-- взять оттуда: SELECT encode(light, 'hex'), encode(dark, 'hex') FROM themes WHERE client_id = 'rauthy';
-- Тема клиента rauthy — это и кабинет, и регистрация, и письма; claude и chatgpt — вход при подключении ассистента.
\set ON_ERROR_STOP on
BEGIN;

INSERT INTO themes (client_id, last_update, version, light, dark, border_radius)
SELECT id, extract(epoch FROM now())::bigint, 1,
       '\x21000500200018000a000a003c0009006200140006005a00f5003a003300f3004b003b0059015300290005000000000000007768697465180000000000000068736c6128766172282d2d616374696f6e29202f202e3729190000000000000068736c6128766172282d2d616363656e7429202f202e383529',
       '\x1800060053003c000500600014000e0004000c0006000f00ea0059004a00f3004b003b005f015f0047000e0000000000000068736c28766172282d2d62672929180000000000000068736c6128766172282d2d616374696f6e29202f202e3729190000000000000068736c6128766172282d2d616363656e7429202f202e383529',
       '8px'
  FROM clients
 WHERE id IN ('family-budget', 'rauthy', 'claude', 'chatgpt')
ON CONFLICT (client_id) DO NOTHING
RETURNING 'тема: ' || client_id;

-- Логотип — crates/app/static/favicon.svg. У claude и chatgpt своего нет: Rauthy берёт логотип клиента rauthy.
INSERT INTO client_logos (client_id, res, content_type, data, updated)
SELECT c.id, r.res, 'image/svg+xml', convert_to($svg$<?xml version="1.0" encoding="utf-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect fill="#4338ca" height="64" rx="14" width="64"/>
  <g fill="none" stroke="#fff" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" transform="translate(14 14) scale(1.5)">
    <path d="M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1"/>
    <path d="M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4"/>
  </g>
</svg>$svg$, 'UTF8'), (extract(epoch FROM now()) * 1000)::bigint
  FROM clients c CROSS JOIN (VALUES ('svg'), ('favicon')) AS r (res)
 WHERE c.id IN ('family-budget', 'rauthy')
   AND NOT EXISTS (SELECT FROM client_logos l WHERE l.client_id = c.id)
RETURNING 'логотип: ' || client_id || ' ' || res;

-- Заголовок страницы входа в кабинет: «Rauthy» человеку ничего не говорит.
UPDATE clients SET name = 'Семейный бюджет' WHERE id = 'rauthy' AND name = 'Rauthy'
RETURNING 'название: ' || id;

COMMIT;
