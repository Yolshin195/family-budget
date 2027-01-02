# Семейная бухгалтерия. `make` — собрать и запустить всё в Podman (приложение + PostgreSQL + Rauthy).
# Движок можно сменить: make ENGINE=docker

ENGINE  ?= podman
# podman-compose, если установлен, иначе встроенный `podman compose`.
COMPOSE ?= $(shell command -v $(ENGINE)-compose >/dev/null 2>&1 && echo $(ENGINE)-compose || echo $(ENGINE) compose)
APP_PORT ?= 8080
URL      := http://localhost:$(APP_PORT)
# Node для сборки CSS и статики — в контейнере, на машине ставить не нужно.
NODE     := $(ENGINE) run --rm -v "$(CURDIR)":/w -w /w docker.io/library/node:22-alpine
# Сайт (site/): генератор Zola и проверка трёх языков — тоже в контейнерах. Версия — как в .github/workflows/site.yml.
ZOLA     := $(ENGINE) run --rm -v "$(CURDIR)/site":/app -w /app ghcr.io/getzola/zola:v0.23.6
PYTHON   := $(ENGINE) run --rm -v "$(CURDIR)":/w -w /w docker.io/library/python:3.12-alpine python3
# Линтеры скриптов, workflow, Dockerfile и Python — в контейнерах. CI (ci.yml, job Lint) вызывает make lint-scripts,
# поэтому версии здесь — единственные.
SHELLCHECK := $(ENGINE) run --rm -v "$(CURDIR)":/mnt -w /mnt docker.io/koalaman/shellcheck:v0.10.0
ACTIONLINT := $(ENGINE) run --rm -v "$(CURDIR)":/repo -w /repo docker.io/rhysd/actionlint:1.7.7
HADOLINT   := $(ENGINE) run --rm -i -v "$(CURDIR)/.hadolint.yaml":/.config/hadolint.yaml:ro docker.io/hadolint/hadolint:v2.12.0
RUFF       := $(ENGINE) run --rm -v "$(CURDIR)":/io -w /io ghcr.io/astral-sh/ruff:0.16.9

.DEFAULT_GOAL := up
.PHONY: up down restart logs ps build rebuild clean db dev test lint lint-rust lint-scripts fmt css assets db-roles rauthy-secrets rauthy-theme backup restore-check audit site site-check site-serve help

up: ## Собрать образ и запустить приложение, PostgreSQL и Rauthy в фоне
	$(COMPOSE) up -d --build
	@echo ""
	@echo "Готово: $(URL)   (вход — через Rauthy: http://localhost:8443; демо — кнопка «Посмотреть демо»)"
	@echo "Первый запуск: make rauthy-secrets → OIDC_CLIENT_SECRET в .env → make restart"
	@echo "Логи: make logs   Остановить: make down"

down: ## Остановить контейнеры (данные БД сохраняются)
	$(COMPOSE) down

restart: ## Перезапустить приложение без пересборки
	$(COMPOSE) up -d app

logs: ## Логи приложения
	$(COMPOSE) logs -f app

ps: ## Состояние контейнеров
	$(COMPOSE) ps

build: ## Только собрать образ
	$(COMPOSE) build app

rebuild: ## Пересобрать образ с нуля и перезапустить
	$(COMPOSE) build --no-cache app
	$(COMPOSE) up -d

clean: ## Остановить и удалить данные БД и Rauthy (демо-данные создадутся заново)
	$(COMPOSE) down -v

db: ## Только PostgreSQL и Rauthy — для локальной разработки (make dev)
	$(COMPOSE) up -d db
	@until $(COMPOSE) exec -T db pg_isready -q -h 127.0.0.1 -U budget -d family_budget 2>/dev/null; do sleep 1; done
	@$(COMPOSE) exec -T db sh /docker-entrypoint-initdb.d/10-roles.sh
	$(COMPOSE) up -d rauthy

db-roles: ## Пользователи БД без прав суперпользователя (для базы, созданной до обновления)
	$(COMPOSE) exec -T db sh /docker-entrypoint-initdb.d/10-roles.sh

rauthy-secrets: ## Сгенерированный секрет клиента family-budget и пароли демо-пользователей Rauthy
	@$(COMPOSE) exec -T rauthy /app/rauthy bootstrap get --format env

rauthy-theme: ## Страницы Rauthy в стиле приложения: цвета, логотип, название (и перезапуск Rauthy)
	$(COMPOSE) exec -T db psql -U budget -d rauthy -qtA < deploy/rauthy/theme.sql
	$(COMPOSE) restart rauthy

dev: db ## cargo run локально против PostgreSQL и Rauthy в контейнерах
	APP_ENV=dev BIND_ADDR=127.0.0.1:$(APP_PORT) DATABASE_URL=postgres://fb_app:$${APP_DB_PASSWORD:-fb_app_dev}@localhost:5432/family_budget cargo run -p family_budget

test: ## Тесты (БД не нужна)
	cargo test --workspace

lint: lint-rust lint-scripts ## Все линтеры, как в CI

lint-rust: ## rustfmt и clippy (предупреждения — ошибки)
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings

lint-scripts: ## shellcheck, actionlint (workflow), hadolint (Dockerfile), ruff (Python) — в контейнерах
	$(SHELLCHECK) -S warning scripts/*.sh deploy/postgres/*.sh
	$(ACTIONLINT) -color
	$(HADOLINT) < Dockerfile
	$(RUFF) check --no-cache .

fmt: ## Отформатировать Rust-код (rustfmt.toml)
	cargo fmt --all

css: ## Пересобрать Tailwind CSS после правки шаблонов
	$(NODE) sh -c "npm ci --silent && npm run css"

assets: ## Пересобрать всю статику: CSS, htmx, шрифты, иконки, favicon, OG-картинку
	$(NODE) sh -c "npm ci --silent && npm run build"

site-check: ## Сайт: всё на трёх языках, ссылки и структура статей (scripts/check_site.py)
	$(PYTHON) scripts/check_site.py

site: site-check ## Сайт: проверка, ассеты (CSS, иконки, шрифты) и сборка в site/public
	$(NODE) sh -c "npm ci --silent && npm run site:assets"
	$(ZOLA) build
	$(PYTHON) scripts/fill_legal.py

site-serve: site-check ## Сайт с автообновлением: http://localhost:1111
	$(NODE) sh -c "npm ci --silent && npm run site:assets"
	$(ENGINE) run --rm -it -v "$(CURDIR)/site":/app -w /app -p 1111:1111 -p 1024:1024 ghcr.io/getzola/zola:v0.23.6 \
		serve --interface 0.0.0.0 --port 1111 --base-url localhost

backup: ## Зашифрованные резервные копии баз family_budget и rauthy (не больше трёх копий каждой)
	ENGINE=$(ENGINE) ./scripts/backup.sh

restore-check: ## Проверка восстановления последней копии во временную базу
	ENGINE=$(ENGINE) ./scripts/restore-check.sh

audit: ## Проверка зависимостей: cargo audit и cargo deny
	cargo audit
	cargo deny check

help: ## Список команд
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  make %-15s %s\n", $$1, $$2}'
