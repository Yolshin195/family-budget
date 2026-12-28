//! Строки интерфейса фичи «Планирование».
use kernel::i18n::Tr;

pub fn dict(key: &str) -> Option<Tr> {
    Some(match key {
        "nav" => ("Календарь", "Calendar", "ปฏิทิน"),
        "title" => ("Календарь платежей", "Payment calendar", "ปฏิทินการชำระ"),
        "plans" => ("Плановые операции", "Planned items", "รายการตามแผน"),
        "new" => ("Новая плановая операция", "New planned item", "รายการตามแผนใหม่"),
        "edit_title" => ("Плановая операция", "Planned item", "รายการตามแผน"),
        "recurrence" => ("Повторение", "Repeats", "การทำซ้ำ"),
        "ONCE" => ("Однократно", "Once", "ครั้งเดียว"),
        "DAILY" => ("Каждый день", "Daily", "ทุกวัน"),
        "WEEKLY" => ("Каждую неделю", "Weekly", "ทุกสัปดาห์"),
        "MONTHLY" => ("Каждый месяц", "Monthly", "ทุกเดือน"),
        "YEARLY" => ("Каждый год", "Yearly", "ทุกปี"),
        "interval" => ("Каждые N", "Every N", "ทุก N"),
        "start_on" => ("Начало", "Starts", "เริ่ม"),
        "end_on" => ("Окончание", "Ends", "สิ้นสุด"),
        "active" => ("Активен", "Active", "ใช้งาน"),
        "stopped" => ("остановлен", "stopped", "หยุดแล้ว"),
        "expected_amount" => ("Ожидаемая сумма", "Expected amount", "จำนวนที่คาด"),
        "EXPECTED" => ("Ожидается", "Expected", "รอชำระ"),
        "OVERDUE" => ("Просрочено", "Overdue", "เลยกำหนด"),
        "PAID" => ("Оплачено", "Paid", "ชำระแล้ว"),
        "SKIPPED" => ("Пропущено", "Skipped", "ข้าม"),
        "pay" => ("Оплатил", "Mark as paid", "ชำระแล้ว"),
        "skip" => ("Пропустить", "Skip", "ข้าม"),
        "unskip" => ("Вернуть в ожидание", "Restore", "คืนสถานะ"),
        "open_tx" => ("Открыть операцию", "Open transaction", "เปิดรายการ"),
        "paid_on" => ("Оплачено", "Paid on", "ชำระเมื่อ"),
        "due" => ("Дата по плану", "Due date", "วันครบกำหนด"),
        "planned_exp" => ("Ещё к оплате", "Still to pay", "ยังต้องจ่าย"),
        "paid_exp" => ("Оплачено по планам", "Paid from plans", "จ่ายตามแผนแล้ว"),
        "planned_inc" => ("Ожидаемые доходы", "Expected income", "รายรับที่คาด"),
        "pay_hint" => (
            "«Оплатил» откроет форму операции, заполненную из плана, — сумму и счёт можно поправить.",
            "“Mark as paid” opens a transaction form prefilled from the plan — adjust amount and account if needed.",
            "“ชำระแล้ว” จะเปิดแบบฟอร์มที่กรอกจากแผนไว้แล้ว — แก้ไขจำนวนเงินและบัญชีได้",
        ),
        "manage" => ("Плановые операции", "Planned items", "รายการตามแผน"),
        "skipped_toast" => ("Вхождение пропущено", "Occurrence skipped", "ข้ามรายการแล้ว"),
        "series_toast" => (
            "Новое правило действует с {date}, прошлые платежи остались в истории плана",
            "The new rule applies from {date}; past payments stay in the plan's history",
            "กฎใหม่มีผลตั้งแต่ {date} การชำระที่ผ่านมายังอยู่ในประวัติของแผน",
        ),
        "unskipped_toast" => {
            ("Пропуск снят — снова ожидается", "Skip removed — expected again", "ยกเลิกการข้าม — รอชำระอีกครั้ง")
        }
        "legend" => ("Обозначения", "Legend", "คำอธิบาย"),
        "nothing_month" => {
            ("В этом месяце плановых операций нет", "No planned items this month", "เดือนนี้ไม่มีรายการตามแผน")
        }
        "empty_title" => ("Плановых операций пока нет", "No planned items yet", "ยังไม่มีรายการตามแผน"),
        "empty_text" => (
            "Заведите аренду, коммуналку и зарплату один раз — месяц будет виден целиком ещё до первой оплаты.",
            "Add rent, utilities and salary once — the whole month becomes visible before the first payment.",
            "เพิ่มค่าเช่า ค่าน้ำไฟ และเงินเดือนครั้งเดียว จะเห็นทั้งเดือนล่วงหน้า",
        ),
        "every" => ("каждые", "every", "ทุก"),
        "interval_hint" => ("Например, 2 — каждую вторую неделю.", "E.g. 2 — every other week.", "เช่น 2 — ทุกสองสัปดาห์"),
        "month_nav" => ("Выбор месяца", "Month navigation", "เลือกเดือน"),
        "prev_month" => ("Предыдущий месяц", "Previous month", "เดือนก่อน"),
        "next_month" => ("Следующий месяц", "Next month", "เดือนถัดไป"),
        "to_account" => ("Счёт зачисления", "To account", "บัญชีปลายทาง"),
        "transfer_plan_hint" => (
            "Например, в копилку каждый месяц. Перевод не меняет доходы и расходы бюджета.",
            "E.g. to savings every month. A transfer doesn't change the budget's income or expenses.",
            "เช่น โอนเข้าบัญชีออมทุกเดือน การโอนไม่เปลี่ยนรายรับรายจ่ายของงบประมาณ",
        ),
        "missing_rates" => (
            "Нет курса к базовой валюте — эти суммы не вошли в итоги месяца:",
            "No rate to the base currency — these amounts are left out of the month's totals:",
            "ไม่มีอัตราแลกเปลี่ยนเป็นสกุลหลัก — ยอดเหล่านี้ไม่รวมในยอดรวมของเดือน:",
        ),
        "for_whom" => ("Для кого", "For whom", "สำหรับใคร"),
        "for_all" => ("Для всех", "For everyone", "สำหรับทุกคน"),
        "for_me" => ("Для себя", "For myself", "สำหรับตัวเอง"),
        "for_hint" => (
            "«Для всех» — общий платёж семьи. Имя — платёж одного человека.",
            "“For everyone” is a shared family payment. A name means one person's payment.",
            "“สำหรับทุกคน” คือการชำระร่วมของครอบครัว ชื่อคือการชำระของคนเดียว",
        ),
        "shared" => ("Общий", "Shared", "ส่วนรวม"),
        "filter_all" => ("Все", "All", "ทั้งหมด"),
        "filter_mine" => ("Мои", "Mine", "ของฉัน"),
        "filter_empty" => ("По этому фильтру пусто", "Nothing under this filter", "ไม่มีรายการตามตัวกรองนี้"),
        "filter_empty_text" => (
            "Выберите «Все», чтобы увидеть остальные плановые операции.",
            "Choose “All” to see the other planned items.",
            "เลือก “ทั้งหมด” เพื่อดูรายการตามแผนอื่น",
        ),
        "group_expense" => ("Расходы", "Expenses", "รายจ่าย"),
        "group_income" => ("Доходы", "Income", "รายรับ"),
        "group_transfer" => ("Переводы", "Transfers", "การโอน"),
        "count" => ("Всего", "Total", "รวม"),
        "overdue_on" => ("просрочен {date}", "overdue {date}", "เลยกำหนด {date}"),
        "finished" => ("завершён", "finished", "สิ้นสุดแล้ว"),
        "mark" => ("Отметить", "Mark", "ทำเครื่องหมาย"),
        "mark_start" => ("Отметить, для кого", "Mark who it's for", "ระบุว่าสำหรับใคร"),
        "mark_hint" => {
            ("Выберите строки и для кого они:", "Select rows and who they are for:", "เลือกรายการและระบุว่าสำหรับใคร:")
        }
        "mark_none" => ("Сначала выберите строки", "Select rows first", "เลือกรายการก่อน"),
        "marked_toast" => ("Отмечено: {n}", "Marked: {n}", "ทำเครื่องหมายแล้ว: {n}"),
        "active_hint" => (
            "снимите отметку, чтобы поставить план на паузу",
            "untick to pause the plan",
            "ยกเลิกเครื่องหมายเพื่อหยุดแผนชั่วคราว",
        ),
        "trash" => ("Корзина", "Trash", "ถังขยะ"),
        "trash_text" => (
            "Удалённые планы. Вернуть можно в любой момент, прошлые оплаты никуда не пропадают.",
            "Deleted plans. You can restore them at any time; past payments are never lost.",
            "แผนที่ลบแล้ว กู้คืนได้ทุกเมื่อ การชำระที่ผ่านมาไม่หายไป",
        ),
        "trash_empty" => ("Корзина пуста", "Trash is empty", "ถังขยะว่างเปล่า"),
        "trash_empty_text" => (
            "Удалённые планы появятся здесь, и их можно будет вернуть.",
            "Deleted plans will appear here, and you can restore them.",
            "แผนที่ลบจะแสดงที่นี่ และกู้คืนได้",
        ),
        "trashed_toast" => ("План в корзине", "Plan moved to trash", "ย้ายแผนไปถังขยะแล้ว"),
        "deleted_on" => ("удалён {date}", "deleted {date}", "ลบเมื่อ {date}"),
        "restore" => ("Вернуть", "Restore", "กู้คืน"),
        "not_in_trash" => {
            ("Этого плана уже нет в корзине", "This plan is no longer in the trash", "แผนนี้ไม่อยู่ในถังขยะแล้ว")
        }
        "nav_rates" => ("Курсы валют", "Exchange rates", "อัตราแลกเปลี่ยน"),
        _ => return None,
    })
}
