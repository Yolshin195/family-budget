-- Фича: planning. Кредиты: карточка поверх обычных планов. Платежи кредита — вхождения его плана, поэтому
-- календарь, обзор и «Оплатил» работают с ними как с любыми другими; карточка хранит только то, чего у плана нет.
-- id — серия планов (fb_plans.series_id): при смене даты платежа план продолжается новым, кредит остаётся тем же.
CREATE TABLE fb_loans
(
    id         UUID PRIMARY KEY,
    project_id UUID           NOT NULL,
    loan_kind  TEXT           NOT NULL CHECK (loan_kind IN ('EQUAL', 'BY_MONTH', 'CARD', 'MORTGAGE')),
    -- Долг из выписки банка и дата, на которую он верен: вводит человек, приложение его не считает.
    debt       NUMERIC(18, 4) NULL CHECK (debt >= 0),
    debt_on    DATE           NULL,
    closed_on  DATE           NULL,
    created_at TIMESTAMPTZ    NOT NULL DEFAULT now()
);

CREATE INDEX fb_loans_project_idx ON fb_loans (project_id);

-- Своя сумма у отдельной даты плана (счёт за покупки, поправленный месяц); 0 — в этот месяц платежа нет.
CREATE TABLE fb_plan_amounts
(
    plan_id    UUID           NOT NULL REFERENCES fb_plans (id) ON DELETE CASCADE,
    plan_date  DATE           NOT NULL,
    project_id UUID           NOT NULL,
    amount     NUMERIC(18, 4) NOT NULL CHECK (amount >= 0),
    PRIMARY KEY (plan_id, plan_date)
);

CREATE INDEX fb_plan_amounts_project_idx ON fb_plan_amounts (project_id);

-- Пропущенный платёж кредита со сроком переносится в конец: куда — чтобы «Вернуть» убрало его оттуда.
ALTER TABLE fb_plan_skips ADD COLUMN moved_to DATE NULL;
