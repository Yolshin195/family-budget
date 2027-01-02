-- Фича: projects. Выход одним нажатием: ID-токен, с которым открыта сессия, — подсказка (`id_token_hint`) для
-- завершения сессии Rauthy. Войти по нему нельзя; при завершении сессии приложения он стирается.
ALTER TABLE fb_sessions ADD COLUMN id_token TEXT NULL;
