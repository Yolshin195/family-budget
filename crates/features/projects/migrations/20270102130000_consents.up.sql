-- Фича: projects. Согласие на обработку персональных данных (152-ФЗ, ст. 9): кто, когда и с какой версией текста
-- согласился. Строка на каждую версию; сам текст — site/content/consent*.md (версия — extra.version, история — в git).
CREATE TABLE fb_consents
(
    user_id  UUID        NOT NULL REFERENCES fb_users (id) ON DELETE CASCADE,
    version  TEXT        NOT NULL,
    -- На каком языке человек видел текст.
    lang     TEXT        NOT NULL CHECK (lang IN ('RU', 'EN', 'TH')),
    given_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (user_id, version)
);
