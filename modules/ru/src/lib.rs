use piffo_pos::{Order, Profile, Receipt};
pub struct Demo;
impl Profile for Demo {
    fn prepare(
        &self,
        o: &Order,
        prepay: bool,
        cash: u64,
        card: u64,
    ) -> Result<Receipt, &'static str> {
        let due = o.total() - o.prepaid;
        let amount = cash.checked_add(card).ok_or("Слишком большая сумма")?;
        if amount > due || (prepay && amount == 0) || (!prepay && amount != due) {
            return Err("Проверьте сумму оплаты");
        }
        let kind = if !prepay {
            "final"
        } else if amount == o.total() {
            "full_prepayment"
        } else {
            "prepayment"
        };
        Ok(Receipt {
            kind: kind.into(),
            cash,
            card,
            credit: if prepay { 0 } else { o.prepaid },
            issued: false,
        })
    }
}
