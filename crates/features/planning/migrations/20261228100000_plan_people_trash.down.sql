-- План из корзины без отметки об удалении вернулся бы в календарь — удаляем его, как удаляли раньше.
DELETE FROM fb_plans WHERE deleted_at IS NOT NULL;
ALTER TABLE fb_plans DROP COLUMN IF EXISTS deleted_by;
ALTER TABLE fb_plans DROP COLUMN IF EXISTS deleted_at;
ALTER TABLE fb_plans DROP COLUMN IF EXISTS for_person_code;
