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
            "Удалённые планы и кредиты. Вернуть можно в любой момент, прошлые оплаты никуда не пропадают.",
            "Deleted plans and loans. You can restore them at any time; past payments are never lost.",
            "แผนและสินเชื่อที่ลบแล้ว กู้คืนได้ทุกเมื่อ การชำระที่ผ่านมาไม่หายไป",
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
        "moved_toast" => (
            "Платёж пропущен и перенесён в конец срока: {date}",
            "Payment skipped and moved to the end of the term: {date}",
            "ข้ามการชำระและย้ายไปท้ายกำหนด: {date}",
        ),
        "EQUAL" => ("Равные платежи", "Equal payments", "ผ่อนเท่ากันทุกเดือน"),
        "BY_MONTH" => ("Суммы по месяцам", "Amounts by month", "ยอดแต่ละเดือน"),
        "CARD" => ("Кредитная карта", "Credit card", "บัตรเครดิต"),
        "MORTGAGE" => ("Ипотека", "Mortgage", "สินเชื่อบ้าน"),
        "loan.title" => ("Кредиты", "Loans", "สินเชื่อ"),
        "loan.badge" => ("кредит", "loan", "สินเชื่อ"),
        "loan.more" => ("Подробнее", "Details", "รายละเอียด"),
        "loan.no_end" => ("без срока", "no end date", "ไม่มีกำหนดสิ้นสุด"),
        "loan.left_n" => ("осталось платежей: {n}", "payments left: {n}", "เหลือ {n} งวด"),
        "loan.left_until" => {
            ("осталось платежей: {n}, до {date}", "payments left: {n}, until {date}", "เหลือ {n} งวด ถึง {date}")
        }
        "loan.all_paid_short" => ("всё выплачено", "all paid", "ชำระครบแล้ว"),
        "loan.monthly" => ("каждый месяц, срок не указан", "every month, term not set", "ทุกเดือน ยังไม่ระบุกำหนด"),
        "loan.debt_on" => ("долг банку на {date}", "owed to the bank on {date}", "ยอดหนี้ธนาคาร ณ {date}"),
        "loan.closed_on" => ("закрыт {date}", "closed {date}", "ปิดเมื่อ {date}"),
        "loan.closed_word" => ("закрыт", "closed", "ปิดเมื่อ"),
        "loan.paid_word" => ("выплачено", "paid", "ชำระแล้ว"),
        "loan.count_n" => ("платежей: {n}", "payments: {n}", "{n} งวด"),
        "loan.count" => ("платежей", "payments", "จำนวนงวด"),
        "loan.unknown" => ("не указан", "not set", "ยังไม่ระบุ"),
        "loan.debt" => ("Долг банку", "Owed to the bank", "ยอดหนี้ธนาคาร"),
        "loan.statement_on" => ("по выписке на {date}", "per statement of {date}", "ตามใบแจ้งยอด ณ {date}"),
        "loan.from_statement" => ("впишите из выписки", "enter it from the statement", "กรอกจากใบแจ้งยอด"),
        "loan.left" => ("Осталось платежей на сумму", "Payments left, total", "ยอดที่เหลือต้องชำระ"),
        "loan.left_note" => {
            ("без кредитов, у которых нет срока", "excluding loans with no end date", "ไม่รวมสินเชื่อที่ไม่มีกำหนด")
        }
        "loan.term" => ("Срок", "Term", "กำหนดเวลา"),
        "loan.set_term" => ("Вписать срок", "Set the term", "ระบุกำหนด"),
        "loan.paid" => ("Уже внесено", "Paid so far", "ชำระไปแล้ว"),
        "loan.last" => ("Последний платёж", "Last payment", "งวดสุดท้าย"),
        "loan.until" => ("до {date}", "by {date}", "ภายใน {date}"),
        "loan.minimum" => ("Минимальный платёж", "Minimum payment", "ยอดชำระขั้นต่ำ"),
        "loan.payment" => ("Платёж", "Payment", "ยอดผ่อนต่อเดือน"),
        "loan.pay_until" => ("Платить до", "Pay by", "ชำระภายใน"),
        "loan.next" => ("Ближайший платёж", "Next payment", "งวดถัดไป"),
        "loan.next_short" => ("платёж", "due", "ครบกำหนด"),
        "loan.was_due" => ("просрочен, срок был", "overdue, was due", "เลยกำหนด ครบกำหนดเมื่อ"),
        "loan.late_due" => ("срок был", "was due", "ครบกำหนดเมื่อ"),
        "loan.still_to_pay" => ("ещё к оплате", "still to pay", "ยังต้องจ่าย"),
        "loan.empty" => ("Кредитов пока нет", "No loans yet", "ยังไม่มีสินเชื่อ"),
        "loan.empty_text" => (
            "Добавьте рассрочку, карту или ипотеку: платежи сами встанут в календарь, а здесь будет видно, сколько осталось.",
            "Add an instalment plan, a card or a mortgage: payments go into the calendar by themselves, and you'll see here how much is left.",
            "เพิ่มการผ่อนชำระ บัตร หรือสินเชื่อบ้าน งวดชำระจะเข้าปฏิทินเอง และเห็นยอดที่เหลือได้ที่นี่",
        ),
        "loan.add" => ("Добавить кредит", "Add a loan", "เพิ่มสินเชื่อ"),
        "loan.filter_empty" => ("Здесь кредитов нет", "No loans here", "ไม่มีสินเชื่อที่นี่"),
        "loan.filter_empty_text" => (
            "По этому фильтру ничего не нашлось. Выберите «Все», чтобы увидеть остальные.",
            "Nothing matches this filter. Choose “All” to see the others.",
            "ไม่พบรายการตามตัวกรองนี้ เลือก “ทั้งหมด” เพื่อดูรายการอื่น",
        ),
        "loan.closed" => ("Закрытые", "Closed", "ปิดแล้ว"),
        "loan.bar_paid" => ("Оплачено", "Paid", "ชำระแล้ว"),
        "loan.bar_of" => ("из", "of", "จาก"),
        "loan.new" => ("Новый кредит", "New loan", "สินเชื่อใหม่"),
        "loan.edit_title" => ("Изменить кредит", "Edit loan", "แก้ไขสินเชื่อ"),
        "loan.which" => ("Какой кредит", "What kind of loan", "ประเภทสินเชื่อ"),
        "loan.hint_equal" => (
            "Машина, телефон, техника: каждый месяц одна и та же сумма.",
            "A car, a phone, appliances: the same amount every month.",
            "รถ โทรศัพท์ เครื่องใช้ไฟฟ้า: ยอดเท่ากันทุกเดือน",
        ),
        "loan.hint_by_month" => (
            "Покупки, которые магазин собирает в один счёт: каждый месяц сумма своя.",
            "Purchases a store collects into one bill: a different amount each month.",
            "การซื้อที่ร้านรวมเป็นบิลเดียว: ยอดต่างกันในแต่ละเดือน",
        ),
        "loan.hint_card" => (
            "Срока нет: есть минимальный платёж и долг из выписки.",
            "No end date: there is a minimum payment and the balance from the statement.",
            "ไม่มีกำหนดสิ้นสุด: มียอดชำระขั้นต่ำและยอดหนี้จากใบแจ้งยอด",
        ),
        "loan.hint_mortgage" => (
            "Платёж, срок и отдельно долг банку: он уменьшается медленнее, чем сумма платежей.",
            "A payment, a term and, separately, the debt to the bank: it shrinks more slowly than the sum of payments.",
            "ยอดผ่อน กำหนดเวลา และยอดหนี้ธนาคารแยกต่างหาก ซึ่งลดช้ากว่ายอดที่ชำระ",
        ),
        "loan.left_count" => ("Осталось платежей", "Payments left", "จำนวนงวดที่เหลือ"),
        "loan.count_hint" => (
            "Не знаете? Оставьте пустым, впишете позже.",
            "Don't know? Leave it empty and fill it in later.",
            "ไม่ทราบ? เว้นว่างไว้แล้วค่อยกรอกภายหลัง",
        ),
        "loan.finished_hint" => (
            "Все платежи внесены. Впишите, сколько ещё осталось, если срок продлили.",
            "All payments are made. Enter how many are left if the term was extended.",
            "ชำระครบแล้ว หากขยายเวลาให้กรอกจำนวนงวดที่เหลือ",
        ),
        "loan.debt_field" => ("Долг из выписки", "Balance from the statement", "ยอดหนี้จากใบแจ้งยอด"),
        "loan.debt_hint" => ("Можно вписать позже.", "You can enter it later.", "กรอกภายหลังได้"),
        "loan.row_add" => ("Добавить месяц", "Add a month", "เพิ่มเดือน"),
        "loan.row_del" => ("Убрать месяц", "Remove month", "ลบเดือน"),
        "loan.rows_hint" => (
            "Число месяца у всех платежей одно. Месяц без платежа просто уберите.",
            "All payments fall on the same day of the month. If a month has no payment, just remove it.",
            "ทุกงวดตรงกับวันที่เดียวกันของเดือน เดือนที่ไม่มีการชำระให้ลบออก",
        ),
        "loan.js_full" => (
            "{n} × {a} = {sum}, последний платёж {date}",
            "{n} × {a} = {sum}, last payment {date}",
            "{n} × {a} = {sum} งวดสุดท้าย {date}",
        ),
        "loan.js_monthly" => (
            "Каждый месяц {a}. Остаток появится, когда впишете число платежей.",
            "Every month {a}. The remaining sum appears once you enter the number of payments.",
            "ทุกเดือน {a} ยอดคงเหลือจะแสดงเมื่อกรอกจำนวนงวด",
        ),
        "loan.js_rows" => (
            "Всего {sum}, платежей: {n}, последний {date}",
            "Total {sum}, payments: {n}, last on {date}",
            "รวม {sum} จำนวน {n} งวด งวดสุดท้าย {date}",
        ),
        "loan.js_empty" => (
            "Впишите сумму, итог посчитается сам.",
            "Enter the amount and the total is calculated for you.",
            "กรอกจำนวนเงินแล้วระบบจะคำนวณยอดรวมให้",
        ),
        "loan.added" => (
            "Кредит добавлен, платежи уже в календаре",
            "Loan added, payments are in the calendar",
            "เพิ่มสินเชื่อแล้ว งวดชำระอยู่ในปฏิทิน",
        ),
        "loan.added_no_term" => (
            "Кредит добавлен. Срок можно вписать позже",
            "Loan added. You can set the term later",
            "เพิ่มสินเชื่อแล้ว ระบุกำหนดภายหลังได้",
        ),
        "loan.trashed" => ("Кредит в корзине", "Loan moved to trash", "ย้ายสินเชื่อไปถังขยะแล้ว"),
        "loan.payments" => ("Платежи", "Payments", "งวดชำระ"),
        "loan.no_payments" => ("Платежей пока нет.", "No payments yet.", "ยังไม่มีงวดชำระ"),
        "loan.status" => ("Статус", "Status", "สถานะ"),
        "loan.show_all" => ("Показать все", "Show all", "แสดงทั้งหมด"),
        "loan.show_less" => ("Свернуть", "Show less", "ย่อ"),
        "loan.skip_hint" => (
            "Пропущенный платёж перенесётся в конец срока.",
            "A skipped payment moves to the end of the term.",
            "งวดที่ข้ามจะย้ายไปท้ายกำหนด",
        ),
        "loan.all_paid" => (
            "Все платежи внесены. Если срок продлили, нажмите «Изменить».",
            "All payments are made. If the term was extended, press “Edit”.",
            "ชำระครบทุกงวดแล้ว หากขยายเวลาให้กด “แก้ไข”",
        ),
        "loan.debt_update" => {
            ("Обновить долг из выписки", "Update the balance from the statement", "อัปเดตยอดหนี้จากใบแจ้งยอด")
        }
        "loan.debt_set" => ("Вписать долг из выписки", "Enter the balance from the statement", "กรอกยอดหนี้จากใบแจ้งยอด"),
        "loan.interest_hint" => (
            "Сумма платежей больше долга: в неё входят проценты.",
            "The sum of payments is larger than the debt: it includes interest.",
            "ยอดผ่อนรวมมากกว่ายอดหนี้เพราะรวมดอกเบี้ย",
        ),
        "loan.debt_text" => (
            "Сумма, которую банк показывает сегодня. На платежи она не влияет.",
            "The amount the bank shows today. It does not affect the payments.",
            "ยอดที่ธนาคารแสดงวันนี้ ไม่มีผลต่องวดชำระ",
        ),
        "loan.debt_amount" => ("Сумма из выписки", "Amount from the statement", "ยอดจากใบแจ้งยอด"),
        "loan.debt_date" => ("На дату", "As of", "ณ วันที่"),
        "loan.debt_saved" => ("Долг обновлён", "Balance updated", "อัปเดตยอดหนี้แล้ว"),
        "loan.amount_title" => ("Платёж за {date}", "Payment for {date}", "งวดวันที่ {date}"),
        "loan.amount_text" => ("Изменится только этот месяц.", "Only this month will change.", "เปลี่ยนเฉพาะเดือนนี้"),
        "loan.amount_change" => ("Изменить сумму за", "Change the amount for", "แก้ไขยอดของ"),
        "loan.amount_hint" => (
            "Нажмите на сумму, чтобы поправить один месяц. Остальные не изменятся.",
            "Click an amount to correct one month. The others stay the same.",
            "กดที่จำนวนเงินเพื่อแก้ไขเดือนเดียว เดือนอื่นไม่เปลี่ยน",
        ),
        "loan.amount_saved" => ("Сумма изменена", "Amount changed", "แก้ไขยอดแล้ว"),
        "loan.close" => ("Закрыть кредит", "Close the loan", "ปิดสินเชื่อ"),
        "loan.close_title" => ("Закрыть кредит?", "Close the loan?", "ปิดสินเชื่อหรือไม่"),
        "loan.close_text_left" => (
            "Останется платежей: {n} на {sum}. Они уйдут из календаря, а история оплат сохранится.",
            "Payments left: {n}, {sum}. They will leave the calendar; the payment history stays.",
            "งวดที่เหลือ {n} งวด รวม {sum} จะออกจากปฏิทิน ประวัติการชำระยังอยู่",
        ),
        "loan.close_text_endless" => (
            "Будущие платежи уйдут из календаря, а история оплат сохранится.",
            "Future payments will leave the calendar; the payment history stays.",
            "งวดในอนาคตจะออกจากปฏิทิน ประวัติการชำระยังอยู่",
        ),
        "loan.close_text_done" => (
            "Кредит уйдёт в «Закрытые», история оплат сохранится.",
            "The loan moves to “Closed”; the payment history stays.",
            "สินเชื่อจะย้ายไป “ปิดแล้ว” ประวัติการชำระยังอยู่",
        ),
        "loan.close_date" => ("Дата закрытия", "Closing date", "วันที่ปิด"),
        "loan.close_amount" => ("Сколько внесли при закрытии", "Paid at closing", "ยอดที่ชำระเมื่อปิด"),
        "loan.close_amount_hint" => {
            ("Запишем как обычную оплату.", "It is recorded as an ordinary payment.", "จะบันทึกเป็นการชำระปกติ")
        }
        "loan.closed_toast" => ("Кредит закрыт", "Loan closed", "ปิดสินเชื่อแล้ว"),
        "loan.reopen" => ("Открыть снова", "Reopen", "เปิดอีกครั้ง"),
        "loan.reopened" => ("Кредит снова открыт", "Loan reopened", "เปิดสินเชื่ออีกครั้งแล้ว"),
        "err.loan_plan" => (
            "Это платёж кредита: дату, срок и повторение меняют в разделе «Кредиты»",
            "This is a loan payment: change its date, term and repetition in “Loans”",
            "นี่คืองวดสินเชื่อ: แก้ไขวันที่ กำหนด และการทำซ้ำในหน้า “สินเชื่อ”",
        ),
        "err.loan_date" => ("Впишите дату", "Enter a valid date", "กรอกวันที่ให้ถูกต้อง"),
        "err.loan_amount" => {
            ("Сумма должна быть больше нуля", "The amount must be greater than zero", "จำนวนเงินต้องมากกว่าศูนย์")
        }
        "err.loan_debt" => ("Долг не может быть меньше нуля", "The balance cannot be negative", "ยอดหนี้ต้องไม่ติดลบ"),
        "err.loan_no_debt" => (
            "У этого кредита долг из выписки не ведётся",
            "This loan has no statement balance",
            "สินเชื่อนี้ไม่มียอดหนี้จากใบแจ้งยอด",
        ),
        "err.loan_days" => (
            "Все платежи должны быть одного числа месяца, по одному в месяц",
            "All payments must fall on the same day, one per month",
            "ทุกงวดต้องเป็นวันที่เดียวกันของเดือน เดือนละหนึ่งงวด",
        ),
        "err.loan_before" => (
            "Платёж {date} уже оплачен или пропущен: впишите дату позже",
            "The payment of {date} is already paid or skipped: enter a later date",
            "งวด {date} ชำระหรือข้ามแล้ว: กรอกวันที่หลังจากนั้น",
        ),
        "err.loan_rows" => ("Впишите хотя бы одну сумму", "Enter at least one amount", "กรอกอย่างน้อยหนึ่งยอด"),
        "err.loan_count" => {
            ("Число платежей: от 1 до {max}", "Number of payments: from 1 to {max}", "จำนวนงวด: 1 ถึง {max}")
        }
        "err.loan_not_open" => (
            "Платёж {date} уже оплачен, пропущен или его нет",
            "The payment of {date} is already paid, skipped or does not exist",
            "งวด {date} ชำระแล้ว ข้ามแล้ว หรือไม่มีอยู่",
        ),
        "err.loan_future" => {
            ("Дата закрытия не может быть в будущем", "The closing date cannot be in the future", "วันที่ปิดต้องไม่เป็นอนาคต")
        }
        "err.loan_all_paid" => (
            "Все платежи уже внесены: запишите эту сумму обычным расходом",
            "All payments are already made: record this amount as an ordinary expense",
            "ชำระครบทุกงวดแล้ว: บันทึกยอดนี้เป็นรายจ่ายปกติ",
        ),
        "err.loan_closed" => (
            "Кредит закрыт. Сначала нажмите «Открыть снова»",
            "The loan is closed. Press “Reopen” first",
            "สินเชื่อปิดแล้ว กด “เปิดอีกครั้ง” ก่อน",
        ),
        "err.loan_moved" => (
            "Перенесённый платёж {date} или следующий за ним уже оплачен или пропущен: сначала верните его",
            "The moved payment of {date} or a later one is already paid or skipped: restore that one first",
            "งวดที่ย้ายไป {date} หรือหลังจากนั้นชำระหรือข้ามแล้ว: กู้คืนงวดนั้นก่อน",
        ),
        "nav_rates" => ("Курсы валют", "Exchange rates", "อัตราแลกเปลี่ยน"),
        _ => return None,
    })
}
