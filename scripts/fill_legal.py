#!/usr/bin/env python3
"""Сведения о владельце и подрядчиках на правовых страницах собранного сайта — из переменных окружения.

В текстах (site/content/{consent,privacy}*.md) — только места: <mark data-var="ИМЯ">[ЗАПОЛНИТЬ: …]</mark>. Приложение
подставляет значения само (crates/features/site/src/documents.rs), сайт — этот скрипт после zola build, по тем же
правилам: на английской и тайской странице сначала ИМЯ_EN / ИМЯ_TH, потом ИМЯ; нет значения — место остаётся.
Список переменных — .env.example.

Запуск: python3 scripts/fill_legal.py [site/public]. В CI переменные репозитория приходят одним JSON в LEGAL_VARS_JSON.
"""
import html
import json
import os
import re
import sys
from pathlib import Path

MARK = re.compile(r'<mark data-var="([A-Z_]+)">.*?</mark>', re.S)


def fill(text: str, lang: str, env: dict[str, str]) -> tuple[str, set[str]]:
    missing: set[str] = set()

    def value(m: re.Match) -> str:
        name = m.group(1)
        names = [name] if lang == "ru" else [f"{name}_{lang.upper()}", name]
        found = next((v for n in names if (v := env.get(n, "").strip())), None)
        if found is None:
            missing.add(name)
            return m.group(0)
        return html.escape(found)

    return MARK.sub(value, text), missing


def main() -> int:
    public = Path(sys.argv[1] if len(sys.argv) > 1 else "site/public")
    env = {**json.loads(os.environ.get("LEGAL_VARS_JSON") or "{}"), **os.environ}
    missing: set[str] = set()
    for page in ("consent", "privacy"):
        for lang, folder in (("ru", public), ("en", public / "en"), ("th", public / "th")):
            path = folder / page / "index.html"
            text, blank = fill(path.read_text(encoding="utf-8"), lang, env)
            path.write_text(text, encoding="utf-8")
            missing |= blank
    if missing:
        print("Внимание: на правовых страницах сайта не заполнено: " + ", ".join(sorted(missing)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
