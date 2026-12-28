-- Фича: planning. «Для кого» у плана — код из справочника людей, как у позиций операции; NULL — «Для всех»
-- (так остаются все прежние планы). Удаление — в корзину: строка остаётся с отметкой, когда и кто удалил, а её
-- пропуски — на месте. Колонки необязательные: прежняя версия приложения работает и с ними, но планы из корзины
-- снова покажет в списке.
ALTER TABLE fb_plans ADD COLUMN for_person_code TEXT NULL;
ALTER TABLE fb_plans ADD COLUMN deleted_at TIMESTAMPTZ NULL;
ALTER TABLE fb_plans ADD COLUMN deleted_by UUID NULL;
