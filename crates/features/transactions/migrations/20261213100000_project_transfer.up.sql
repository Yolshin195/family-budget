-- Фича: transactions. Перевод между проектами (тип PROJECT_TRANSFER): в каждом проекте — своя операция, проекты
-- независимы. Стороны связаны только общим transfer_id, без внешних ключей: удаление одной стороны или всего
-- проекта другую не меняет. Сумма и валюта другой стороны хранятся в шапке — из них курс перевода; таблица
-- курсов (fb_rates) не меняется. Вторая сторона проводок — системный счёт INTERPROJECT.
ALTER TABLE fb_transactions DROP CONSTRAINT fb_transactions_tx_kind_check;
ALTER TABLE fb_transactions
    ADD CONSTRAINT fb_transactions_tx_kind_check
        CHECK (tx_kind IN ('EXPENSE', 'INCOME', 'TRANSFER', 'OPENING', 'PROJECT_TRANSFER'));

ALTER TABLE fb_transactions
    ADD COLUMN transfer_id     UUID           NULL,
    ADD COLUMN peer_project_id UUID           NULL,
    ADD COLUMN peer_amount     NUMERIC(18, 4) NULL CHECK (peer_amount > 0),
    ADD COLUMN peer_currency   TEXT           NULL;

ALTER TABLE fb_transactions
    ADD CONSTRAINT fb_transactions_project_link CHECK (
        (tx_kind = 'PROJECT_TRANSFER') = (transfer_id IS NOT NULL)
        AND (transfer_id IS NULL) = (peer_project_id IS NULL)
        AND (transfer_id IS NULL) = (peer_amount IS NULL)
        AND (transfer_id IS NULL) = (peer_currency IS NULL)
        AND (peer_project_id IS NULL OR peer_project_id <> project_id)
    );

-- В проекте одна сторона перевода: повтор той же записи не создаёт вторую.
CREATE UNIQUE INDEX fb_transactions_transfer_uniq ON fb_transactions (project_id, transfer_id) WHERE transfer_id IS NOT NULL;
