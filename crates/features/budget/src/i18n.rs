//! Строки интерфейса фичи «Бюджет».
use kernel::i18n::Tr;

pub fn dict(key: &str) -> Option<Tr> {
    Some(match key {
        "nav" => ("Обзор", "Overview", "ภาพรวม"),
        "title" => ("Обзор", "Overview", "ภาพรวม"),
        "limit" => ("Лимит", "Limit", "วงเงิน"),
        "fact" => ("Факт", "Actual", "จริง"),
        "plan" => ("План", "Planned", "ตามแผน"),
        "forecast" => ("Прогноз", "Forecast", "คาดการณ์"),
        "available" => ("Доступно", "Available", "คงเหลือใช้ได้"),
        "expenses" => ("Расходы", "Expenses", "รายจ่าย"),
        "incomes" => ("Доходы", "Income", "รายรับ"),
        "net" => ("Итог периода (прогноз)", "Period net (forecast)", "สุทธิ (คาดการณ์)"),
        "net_fact" => ("Итог периода (факт)", "Period net (actual)", "สุทธิ (จริง)"),
        "accounts" => ("Остатки на конец периода", "Balances at period end", "ยอดคงเหลือสิ้นงวด"),
        "accounts_forecast" => {
            ("Остатки на конец периода (прогноз)", "Balances at period end (forecast)", "ยอดคงเหลือสิ้นงวด (คาดการณ์)")
        }
        "mode" => ("Режим сводки", "Summary mode", "โหมดสรุป"),
        "expected" => ("Ожидается", "Expected", "คาดไว้"),
        "upcoming" => ("Ещё предстоит по планам", "Still planned", "ยังรอตามแผน"),
        "nothing_planned" => (
            "Все плановые операции периода решены",
            "All planned items of the period are settled",
            "รายการตามแผนของงวดนี้ครบแล้ว",
        ),
        "missing_rates" => (
            "Нет курса к базовой валюте — эти суммы не вошли в итоги:",
            "No rate to the base currency — these amounts are left out of the totals:",
            "ไม่มีอัตราแลกเปลี่ยนเป็นสกุลหลัก — ยอดเหล่านี้ไม่รวมในยอดรวม:",
        ),
        "no_rate" => ("нет курса", "no rate", "ไม่มีอัตรา"),
        "no_rate_hint" => (
            "Сумма в валюте без курса: не вошла в факт и итоги — добавьте курс",
            "Amount in a currency without a rate: left out of actuals and totals — add a rate",
            "ยอดในสกุลที่ไม่มีอัตราแลกเปลี่ยน ไม่รวมในยอดจริงและยอดรวม — เพิ่มอัตรา",
        ),
        "children_over" => (
            "Сумма лимитов подкатегорий больше лимита категории",
            "Subcategory limits exceed this category's limit",
            "วงเงินหมวดย่อยรวมเกินวงเงินหมวดนี้",
        ),
        "inherited" => ("ограничено лимитом родителя", "limited by parent's limit", "จำกัดโดยวงเงินหมวดหลัก"),
        "all_members" => ("Все участники", "All members", "สมาชิกทั้งหมด"),
        "base_currency" => ("Суммы в базовой валюте", "Amounts in base currency", "จำนวนเงินในสกุลหลัก"),
        "sort_hint" => (
            "Нажмите заголовок колонки, чтобы отсортировать",
            "Select a column header to sort",
            "แตะหัวคอลัมน์เพื่อเรียงลำดับ",
        ),
        "percent" => ("% лимита", "% of limit", "% ของวงเงิน"),
        "expand" => ("Развернуть всё", "Expand all", "ขยายทั้งหมด"),
        "set_limits" => ("Настроить лимиты", "Set limits", "ตั้งวงเงิน"),
        "period_nav" => ("Выбор периода", "Period navigation", "เลือกช่วงเวลา"),
        "prev" => ("Предыдущий период", "Previous period", "ช่วงก่อนหน้า"),
        "next" => ("Следующий период", "Next period", "ช่วงถัดไป"),
        "view" => ("Период", "Period", "ช่วงเวลา"),
        "collapse" => ("Свернуть", "Collapse", "ย่อ"),
        "add_here" => ("Добавить расход в категорию", "Add an expense to this category", "เพิ่มรายจ่ายในหมวดนี้"),
        "member" => ("Участник", "Member", "สมาชิก"),
        "income_total" => ("Итого", "Total", "รวม"),
        "empty_title" => ("Категорий пока нет", "No categories yet", "ยังไม่มีหมวดหมู่"),
        "empty_text" => (
            "Бюджет строится по дереву категорий. Добавьте категории и лимиты — и расходы разойдутся по веткам.",
            "The budget follows the category tree. Add categories and limits, and expenses will spread across branches.",
            "งบสร้างตามโครงสร้างหมวดหมู่ เพิ่มหมวดหมู่และวงเงินก่อน",
        ),
        "to_categories" => ("К категориям", "Go to categories", "ไปที่หมวดหมู่"),
        "fact_hint" => ("Факт — проведённые операции", "Actual — recorded transactions", "จริง — รายการที่บันทึกแล้ว"),
        "apply" => ("Показать", "Apply", "แสดง"),
        "nav_rates" => ("Курсы валют", "Exchange rates", "อัตราแลกเปลี่ยน"),
        "fx_result" => ("Курсовая разница", "Exchange result", "ผลต่างอัตราแลกเปลี่ยน"),
        "fx_hint" => (
            "Обмены валют за период по курсу справочника: «−» — потеряно на обмене. В расходы не входит.",
            "Currency exchanges in the period at reference rates: “−” means lost on exchange. Not counted as an expense.",
            "การแลกเงินในช่วงนี้ตามอัตราอ้างอิง: “−” คือขาดทุนจากการแลก ไม่นับเป็นรายจ่าย",
        ),
        // «Главное»
        "tabs" => ("Вид «Обзора»", "Overview view", "มุมมองภาพรวม"),
        "tab_main" => ("Главное", "Summary", "สรุป"),
        "tab_details" => ("Подробно", "Details", "รายละเอียด"),
        "free_until" => ("Свободно до {date}", "Left to spend until {date}", "ใช้ได้ถึง {date}"),
        "short_until" => ("Не хватает до {date}", "Short until {date}", "ขาดเงินถึง {date}"),
        "per_day_a" => ("Около", "About", "ประมาณ"),
        "per_day_b" => ("в день, дней осталось:", "a day, days left:", "ต่อวัน เหลืออีก (วัน):"),
        "short_text" => (
            "Платежей до конца месяца больше, чем денег на счетах.",
            "Payments until the end of the month exceed the money in your accounts.",
            "รายการที่ต้องจ่ายถึงสิ้นเดือนมากกว่าเงินในบัญชี",
        ),
        "minus_text" => (
            "На счетах меньше нуля. Проверьте остатки и записанные доходы.",
            "Your accounts are below zero. Check the balances and the recorded income.",
            "ยอดในบัญชีต่ำกว่าศูนย์ ตรวจสอบยอดคงเหลือและรายรับที่บันทึกไว้",
        ),
        "nothing_left" => (
            "Всё, что есть на счетах, уйдёт на платежи этого месяца.",
            "Everything in your accounts goes to this month's payments.",
            "เงินในบัญชีทั้งหมดจะใช้จ่ายตามแผนของเดือนนี้",
        ),
        "to_pay" => ("Ждут оплаты", "Waiting to be paid", "รอชำระ"),
        "free" => ("Свободно", "Left to spend", "ใช้ได้"),
        "shortage" => ("Не хватает", "Short", "ขาด"),
        "have" => ("Есть на счетах", "In accounts", "มีในบัญชี"),
        "how" => ("Как посчитано", "How it is calculated", "คำนวณอย่างไร"),
        "on_accounts" => ("На счетах сегодня", "In accounts today", "ในบัญชีวันนี้"),
        "ahead" => ("Записано будущей датой", "Recorded with a future date", "บันทึกล่วงหน้า"),
        "savings_out" => ("Накопления сюда не входят:", "Savings are not included:", "ไม่รวมเงินออม:"),
        "income_more" => ("Ещё придёт", "Still to come", "จะได้รับอีก"),
        "income_out" => ("В «Свободно» не входит.", "Not counted in “Left to spend”.", "ไม่รวมในยอดที่ใช้ได้"),
        "income_many" => (
            "поступлений: {n}, ближайшее {date}",
            "payments expected: {n}, the nearest on {date}",
            "{n} รายการ ใกล้สุด {date}",
        ),
        "income_many_late" => (
            "поступлений: {n}, первое ждали {date}",
            "payments expected: {n}, the first was due on {date}",
            "{n} รายการ รายการแรกครบกำหนด {date}",
        ),
        "income_was" => ("ждали {date}", "was expected on {date}", "คาดว่าจะได้รับ {date}"),
        "spent" => ("Потрачено за месяц", "Spent in the month", "ใช้ไปในเดือน"),
        "received" => ("Получено за месяц", "Received in the month", "ได้รับในเดือน"),
        "pace_less" => ("На {sum} меньше, чем к {date}", "{sum} less than by {date}", "น้อยกว่า ณ {date} อยู่ {sum}"),
        "pace_more" => ("На {sum} больше, чем к {date}", "{sum} more than by {date}", "มากกว่า ณ {date} อยู่ {sum}"),
        "pace_none" => (
            "Сравнение с прошлым месяцем появится позже",
            "A comparison with last month will appear later",
            "การเทียบกับเดือนก่อนจะแสดงภายหลัง",
        ),
        "past_net" => ("Осталось от доходов за месяц", "Left from the month's income", "เหลือจากรายรับของเดือน"),
        "attention" => ("Требует внимания", "Needs attention", "ต้องดูแล"),
        "overdue_since" => ("срок был {date}, {sum}", "was due on {date}, {sum}", "ครบกำหนด {date}, {sum}"),
        "income_late" => ("ожидалось {date}, {sum}", "was expected on {date}, {sum}", "คาดว่าจะได้รับ {date}, {sum}"),
        "mark" => ("Отметить", "Open", "บันทึก"),
        "look" => ("Посмотреть", "View", "ดู"),
        "limit_warn" => (
            "{percent} % лимита, осталось {sum}",
            "{percent}% of the limit, {sum} left",
            "{percent}% ของวงเงิน เหลือ {sum}",
        ),
        "limit_over" => ("лимит превышен на {sum}", "{sum} over the limit", "เกินวงเงิน {sum}"),
        "more_rows" => ("Ещё:", "More:", "อีก:"),
        "top_title" => ("Куда ушли деньги", "Where the money went", "เงินไปไหน"),
        "all_categories" => ("Все категории", "All categories", "ทุกหมวด"),
        "top_empty" => ("Трат в этом месяце пока нет.", "No expenses this month yet.", "เดือนนี้ยังไม่มีรายจ่าย"),
        "top_left" => ("Осталось {left} из {limit}", "{left} left of {limit}", "เหลือ {left} จาก {limit}"),
        "top_planned" => (", с учётом платежей", ", planned payments included", " รวมรายการตามแผนแล้ว"),
        "top_over" => {
            ("Лимит {limit} превышен на {left}", "{left} over the {limit} limit", "เกินวงเงิน {limit} อยู่ {left}")
        }
        "top_no_limit" => ("Без лимита", "No limit", "ไม่มีวงเงิน"),
        "top_rest" => ("Остальное:", "Other:", "อื่น ๆ:"),
        "next_payments" => ("Ближайшие платежи", "Upcoming payments", "รายการที่ต้องจ่ายถัดไป"),
        "calendar" => ("Календарь", "Calendar", "ปฏิทิน"),
        "no_payments" => (
            "До конца месяца платежей больше нет.",
            "No more payments until the end of the month.",
            "ไม่มีรายการที่ต้องจ่ายถึงสิ้นเดือนแล้ว",
        ),
        "no_plans" => (
            "Добавьте аренду, связь или другой регулярный платёж — и «Свободно» вычтет его заранее.",
            "Add rent, phone or another regular payment, and the app will set the money aside in advance.",
            "เพิ่มค่าเช่า ค่าโทรศัพท์ หรือรายจ่ายประจำอื่น แล้วยอดที่ใช้ได้จะหักไว้ล่วงหน้า",
        ),
        "steps_title" => (
            "Три шага — и здесь будет видно, сколько можно тратить",
            "Three steps, and you will see how much you can spend",
            "สามขั้นตอน แล้วจะเห็นว่าใช้ได้เท่าไร",
        ),
        "step_balance" => {
            ("Сколько денег сейчас на счетах", "How much money is in your accounts now", "ตอนนี้มีเงินในบัญชีเท่าไร")
        }
        "step_balance_text" => (
            "Укажите остаток — без него нельзя посчитать, сколько свободно.",
            "Enter the balance: without it the app cannot tell what is left to spend.",
            "ระบุยอดคงเหลือ หากไม่มีจะคำนวณยอดที่ใช้ได้ไม่ได้",
        ),
        "step_balance_go" => ("Указать", "Enter", "ระบุ"),
        "step_expense" => ("Запишите первую трату", "Record your first expense", "บันทึกรายจ่ายแรก"),
        "step_expense_text" => {
            ("Хватит суммы и категории.", "An amount and a category are enough.", "ใส่แค่จำนวนเงินและหมวดก็พอ")
        }
        "step_expense_go" => ("Записать", "Record", "บันทึก"),
        "step_plan" => ("Добавьте регулярный платёж", "Add a regular payment", "เพิ่มรายจ่ายประจำ"),
        "step_plan_text" => (
            "Аренда, связь или кредит: приложение вычтет его заранее.",
            "Rent, phone or a loan: the app sets it aside in advance.",
            "ค่าเช่า ค่าโทรศัพท์ หรือสินเชื่อ แอปจะหักไว้ล่วงหน้า",
        ),
        "step_plan_go" => ("Добавить", "Add", "เพิ่ม"),
        "done" => ("Готово", "Done", "เสร็จแล้ว"),
        _ => return None,
    })
}
