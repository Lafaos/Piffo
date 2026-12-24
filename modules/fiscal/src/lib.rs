mod com;
use Value::*;
use piffo_pos::{Order, Receipt};
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Int(i32),
    Money(u64),
    Text(String),
}
trait Driver {
    fn flag(&self, key: &str) -> Result<bool, String>;
    fn get(&self, key: &str) -> Result<i32, String>;
    fn put(&self, key: &str, v: Value) -> Result<(), String>;
    fn call(&self, key: &str, args: &[Value]) -> Result<(), String>;
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Device {
    Demo,
    Atol,
    Shtrih,
}
impl Device {
    pub fn configured() -> Result<Self, String> {
        match std::env::var("PIFFO_KKT").as_deref() {
            Ok("atol-test") => Ok(Self::Atol),
            Ok("shtrih-test") => Ok(Self::Shtrih),
            Err(std::env::VarError::NotPresent) | Ok("demo") => Ok(Self::Demo),
            _ => Err("Неизвестный PIFFO_KKT".into()),
        }
    }
    pub fn print(self, o: &Order) -> Result<(), String> {
        let r = o.pending.as_ref().ok_or("Нет документа")?;
        if r.issued {
            return Err("Чек уже выдан".into());
        }
        if self == Self::Demo {
            return Ok(());
        }
        validate(o, r)?;
        let (id, disconnect) = match self {
            Self::Atol => ("AddIn.Fptr10", "close"),
            Self::Shtrih => ("AddIn.DrvFR", "Disconnect"),
            _ => unreachable!(),
        };
        let d = com::Com::new(id)?;
        let res = match self {
            Self::Atol => atol(
                &d,
                o,
                r,
                &std::env::var("PIFFO_CASHIER").map_err(|_| "Укажите PIFFO_CASHIER")?,
            ),
            _ => shtrih(
                &d,
                o,
                r,
                std::env::var("PIFFO_PASSWORD")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .ok_or("Укажите пароль кассира PIFFO_PASSWORD")?,
            ),
        };
        let _ = d.call(disconnect, &[]);
        res
    }
}

fn validate(o: &Order, r: &Receipt) -> Result<(), String> {
    if r.kind != "final" || o.prepaid != 0 || r.credit != 0 {
        return Err("На стенде доступен только полный расчёт без аванса".into());
    }
    if o.items.is_empty()
        || o.items.iter().any(|i| {
            i.name.is_empty()
                || i.name.chars().any(char::is_control)
                || i.price == 0
                || i.price > 100_000_000
        })
        || r.cash.checked_add(r.card) != Some(o.total())
    {
        return Err("Проверьте позиции и сумму".into());
    }
    Ok(())
}
fn atol(d: &dyn Driver, o: &Order, r: &Receipt, cashier: &str) -> Result<(), String> {
    if cashier.trim().is_empty() {
        return Err("Не задан кассир".into());
    }
    let param = |id, v| d.call("setParam", &[Int(id), v]);
    let set = |name, v| param(d.get(name)?, v);
    d.call("open", &[])?;
    param(1021, Text(cashier.into()))?;
    d.call("operatorLogin", &[])?;
    set("LIBFPTR_PARAM_RECEIPT_TYPE", Int(d.get("LIBFPTR_RT_SELL")?))?;
    d.call("openReceipt", &[])?;
    for i in &o.items {
        set("LIBFPTR_PARAM_COMMODITY_NAME", Text(i.name.clone()))?;
        set("LIBFPTR_PARAM_PRICE", Money(i.price))?;
        set("LIBFPTR_PARAM_QUANTITY", Int(1))?;
        set("LIBFPTR_PARAM_TAX_TYPE", Int(d.get("LIBFPTR_TAX_NO")?))?;
        param(1214, Int(4))?;
        param(1212, Int(1))?;
        d.call("registration", &[])?;
    }
    for (kind, sum) in [
        ("LIBFPTR_PT_CASH", r.cash),
        ("LIBFPTR_PT_ELECTRONICALLY", r.card),
    ] {
        if sum > 0 {
            set("LIBFPTR_PARAM_PAYMENT_TYPE", Int(d.get(kind)?))?;
            set("LIBFPTR_PARAM_PAYMENT_SUM", Money(sum))?;
            d.call("payment", &[])?;
        }
    }
    d.call("closeReceipt", &[])?;
    d.call("checkDocumentClosed", &[])?;
    if !d.flag("LIBFPTR_PARAM_DOCUMENT_CLOSED")? || !d.flag("LIBFPTR_PARAM_DOCUMENT_PRINTED")? {
        return Err("ККТ не подтвердила закрытие и печать".into());
    }
    Ok(())
}
fn shtrih(d: &dyn Driver, o: &Order, r: &Receipt, password: i32) -> Result<(), String> {
    d.put("Password", Int(password))?;
    d.call("Connect", &[])?;
    d.put("CheckType", Int(1))?;
    d.call("OpenCheck", &[])?;
    for i in &o.items {
        d.put("OperationType", Int(1))?;
        d.put("StringForPrinting", Text(i.name.clone()))?;
        d.put("Quantity", Int(1))?;
        d.put("Price", Money(i.price))?;
        d.put("Tax1", Int(4))?;
        d.put("PaymentTypeSign", Int(4))?;
        d.put("PaymentItemSign", Int(1))?;
        d.call("FNOperation", &[])?;
    }
    for n in 1..=16 {
        d.put(
            &format!("Summ{n}"),
            Money(match n {
                1 => r.cash,
                2 => r.card,
                _ => 0,
            }),
        )?;
    }
    d.put("StringForPrinting", Text(String::new()))?;
    d.call("FNCloseCheckEx", &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Fake {
        events: RefCell<Vec<(String, Vec<Value>)>>,
        fail: &'static str,
    }
    impl Driver for Fake {
        fn flag(&self, key: &str) -> Result<bool, String> {
            Ok(key != self.fail)
        }
        fn get(&self, _: &str) -> Result<i32, String> {
            Ok(7)
        }
        fn put(&self, k: &str, v: Value) -> Result<(), String> {
            self.call(k, &[v])
        }
        fn call(&self, k: &str, args: &[Value]) -> Result<(), String> {
            self.events.borrow_mut().push((k.to_owned(), args.to_vec()));
            if self.fail == k {
                return Err(k.into());
            }
            Ok(())
        }
    }
    fn sample() -> (Order, Receipt) {
        (
            Order {
                items: vec![piffo_pos::Item {
                    name: "Чай".into(),
                    price: 10525,
                }],
                ..Default::default()
            },
            Receipt {
                cash: 5025,
                card: 5500,
                credit: 0,
                kind: "final".into(),
                issued: false,
            },
        )
    }
    #[test]
    fn shtrih_split() {
        let (o, r) = sample();
        let d = Fake::default();
        shtrih(&d, &o, &r, 1).unwrap();
        let v = d.events.borrow();
        assert!(v.contains(&("Summ1".into(), vec![Money(5025)])));
        assert!(v.contains(&("Summ2".into(), vec![Money(5500)])));
        assert_eq!(v.last().unwrap().0, "FNCloseCheckEx");
    }
    #[test]
    fn atol_two_payments() {
        let (o, r) = sample();
        let d = Fake::default();
        atol(&d, &o, &r, "Петров").unwrap();
        let v = d.events.borrow();
        assert_eq!(v.iter().filter(|(k, _)| k == "payment").count(), 2);
        assert_eq!(v.last().unwrap().0, "checkDocumentClosed");
    }
    #[test]
    fn no_paper_after_close() {
        let (o, r) = sample();
        let d = Fake {
            fail: "LIBFPTR_PARAM_DOCUMENT_PRINTED",
            ..Default::default()
        };
        assert!(atol(&d, &o, &r, "Кассир").is_err());
        assert_eq!(
            d.events
                .borrow()
                .iter()
                .filter(|(k, _)| k == "closeReceipt")
                .count(),
            1
        );
    }
    #[test]
    fn stop_on_error() {
        let (o, r) = sample();
        for failure in ["registration", "FNOperation"] {
            let d = Fake {
                fail: failure,
                ..Default::default()
            };
            let result = if failure == "registration" {
                atol(&d, &o, &r, "Кассир")
            } else {
                shtrih(&d, &o, &r, 1)
            };
            assert!(result.is_err());
            assert_eq!(d.events.borrow().last().unwrap().0, failure);
        }
    }
    #[test]
    fn reject_unsupported() {
        let (o, mut r) = sample();
        assert!(validate(&o, &r).is_ok());
        r.cash += 1;
        assert!(validate(&o, &r).is_err());
        r.cash -= 1;
        r.kind = "prepayment".into();
        assert!(validate(&o, &r).is_err());
    }
}
