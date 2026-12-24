use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub price: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Order {
    pub table: u8,
    pub items: Vec<Item>,
    pub prepaid: u64,
    pub pending: Option<Receipt>,
    pub closed: bool,
}
impl Order {
    pub fn total(&self) -> u64 {
        self.items.iter().map(|i| i.price).sum()
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub kind: String,
    pub cash: u64,
    pub card: u64,
    pub credit: u64,
    pub issued: bool,
}
pub trait Profile {
    fn prepare(
        &self,
        order: &Order,
        prepay: bool,
        cash: u64,
        card: u64,
    ) -> Result<Receipt, &'static str>;
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Register {
    pub menu: Vec<Item>,
    pub orders: BTreeMap<u8, Order>,
    pub history: Vec<(Order, Receipt)>,
    pub revision: u64,
    pub shift: u64,
    pub active: bool,
    pub shift_start: usize,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Start,
    End,
    Product { name: String, price: u64 },
    Add { item: usize },
    Remove { line: usize },
    Prepare { prepay: bool, cash: u64, card: u64 },
    Issue,
    Confirm,
}
impl Register {
    pub fn execute(
        &mut self,
        profile: &dyn Profile,
        revision: u64,
        table: u8,
        command: Command,
    ) -> Result<(), &'static str> {
        use Command::*;
        if revision != self.revision {
            return Err("Данные изменились. Обновите страницу");
        }
        if !(1..=12).contains(&table) {
            return Err("Нет такого стола");
        }
        match command {
            Start if !self.active => {
                self.active = true;
                self.shift += 1;
                self.shift_start = self.history.len()
            }
            Start => return Err("Смена уже открыта"),
            _ if !self.active => return Err("Откройте смену"),
            End if self.orders.is_empty() => self.active = false,
            End => return Err("Есть открытые заказы"),
            Product { name, price } => {
                if name.trim().is_empty() || name.len() > 120 || !(1..=100_000_000).contains(&price)
                {
                    return Err("Проверьте название и цену");
                }
                self.menu.push(Item {
                    name: name.trim().into(),
                    price,
                })
            }
            Add { item } => {
                let dish = self.menu.get(item).ok_or("Нет такой позиции")?;
                let o = self.orders.entry(table).or_insert_with(|| Order {
                    table,
                    ..Default::default()
                });
                if o.pending.is_some() || o.items.len() >= 500 {
                    return Err("Добавление недоступно");
                }
                o.items.push(dish.clone())
            }
            cmd => {
                let o = self.orders.get_mut(&table).ok_or("Нет заказа")?;
                match cmd {
                    Remove { line }
                        if o.pending.is_none() && o.prepaid == 0 && line < o.items.len() =>
                    {
                        o.items.remove(line);
                        if o.items.is_empty() {
                            self.orders.remove(&table);
                        }
                    }
                    Prepare { prepay, cash, card } if o.pending.is_none() => {
                        o.pending = Some(profile.prepare(o, prepay, cash, card)?)
                    }
                    Issue => {
                        let r = o.pending.as_mut().ok_or("Нет документа")?;
                        if r.issued {
                            return Err("Уже выдан");
                        }
                        r.issued = true
                    }
                    Confirm if o.pending.as_ref().is_some_and(|r| r.issued) => {
                        let r = o.pending.take().unwrap();
                        if r.kind == "final" {
                            o.closed = true
                        } else {
                            o.prepaid += r.cash + r.card
                        }
                        self.history.push((o.clone(), r));
                        if o.closed {
                            self.orders.remove(&table);
                        }
                    }
                    _ => return Err("Операция недоступна на этом этапе"),
                }
            }
        }
        self.revision += 1;
        Ok(())
    }
}
