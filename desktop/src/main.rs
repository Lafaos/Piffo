#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use piffo_fiscal::Device;
use piffo_pos::{Command, Command::*, Item, Register};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};
#[cfg(not(feature = "ru-demo"))]
struct Disabled;
#[cfg(not(feature = "ru-demo"))]
impl piffo_pos::Profile for Disabled {
    fn prepare(
        &self,
        _: &piffo_pos::Order,
        _: bool,
        _: u64,
        _: u64,
    ) -> Result<piffo_pos::Receipt, &'static str> {
        Err("Модуль расчётов отключён")
    }
}

fn save(state: &Register) -> std::io::Result<()> {
    let mut f = File::create("data/temp.json")?;
    f.write_all(&serde_json::to_vec(state)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename("data/temp.json", "data/register.json")
}

fn load() -> std::io::Result<Register> {
    fs::create_dir_all("data")?;
    let path = Path::new("data/register.json");
    let state: Register = if path.try_exists()? {
        serde_json::from_reader(File::open(path)?)?
    } else {
        Register {
            menu: [
                ("Брускетта", 390),
                ("Цезарь", 580),
                ("Том ям", 690),
                ("Ризотто", 740),
                ("Чизкейк", 420),
                ("Лимонад", 280),
                ("Эспрессо", 160),
                ("Капучино", 240),
            ]
            .into_iter()
            .map(|(n, p)| Item {
                name: n.into(),
                price: p * 100,
            })
            .collect(),
            ..Default::default()
        }
    };

    Ok(state)
}

struct App {
    state: Register,
    device: Device,
    table: u8,
    name: String,
    price: String,
    cash: String,
    card: String,
    msg: String,
    _lock: File,
}
fn rub(n: u64) -> String {
    format!("{}.{:02}", n / 100, n % 100)
}
fn amount(s: &str) -> Option<u64> {
    let s = s.trim().replace(',', ".");
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    if frac.len() > 2 || !frac.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    whole
        .parse::<u64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(format!("{frac:0<2}").parse().ok()?)
}
impl App {
    fn reset(&mut self) {
        self.cash = "0".into();
        self.card = self
            .state
            .orders
            .get(&self.table)
            .map(|o| rub(o.total() - o.prepaid))
            .unwrap_or_default();
    }
    fn execute(&mut self, c: Command) -> Result<(), String> {
        #[cfg(feature = "ru-demo")]
        let profile = piffo_ru::Demo;
        #[cfg(not(feature = "ru-demo"))]
        let profile = Disabled;
        #[cfg(not(feature = "ru-demo"))]
        if matches!(c, Issue | Confirm) {
            return Err("Расчёты отключены".into());
        }
        let print = matches!(c, Issue) && self.device != Device::Demo;
        let mut next = self.state.clone();
        next.execute(&profile, self.state.revision, self.table, c)?;
        if print {
            let order = &self.state.orders[&self.table];
            let mut journal = File::create_new("data/inflight.json")
                .map_err(|_| "Проверьте журнал и ФН перед повтором")?;
            journal
                .write_all(&serde_json::to_vec(order).unwrap())
                .and_then(|_| journal.sync_all())
                .map_err(|e| e.to_string())?;
            self.device
                .print(order)
                .map_err(|e| format!("{e}. Печать заблокирована до сверки с ФН"))?;
        }
        save(&next).map_err(|e| e.to_string())?;
        self.state = next;
        self.reset();
        if print {
            fs::remove_file("data/inflight.json").map_err(|e| e.to_string())?
        }
        Ok(())
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut cmd = None;
        let s = &self.state;
        let green = Color32::from_rgb(15, 102, 81);
        egui::TopBottomPanel::top("head")
            .frame(egui::Frame::new().fill(green).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Piffo")
                            .strong()
                            .size(27.)
                            .color(Color32::WHITE),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(match self.device {
                            Device::Demo => "Учебная касса  /  без ККТ",
                            Device::Atol => "СТЕНД  /  АТОЛ  •  команда на ККТ",
                            Device::Shtrih => "СТЕНД  /  ШТРИХ-М  •  команда на ККТ",
                        })
                        .color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if s.active {
                                "Закрыть смену"
                            } else {
                                "Открыть смену"
                            })
                            .clicked()
                        {
                            cmd = Some(if s.active { End } else { Start })
                        }
                        ui.label(
                            RichText::new(format!("Смена № {}", s.shift)).color(Color32::WHITE),
                        );
                    });
                });
            });
        egui::TopBottomPanel::bottom("report").show(ctx, |ui| {
            ui.colored_label(Color32::DARK_RED, &self.msg);
            let rows = &s.history[s.shift_start..];
            let cash: u64 = rows.iter().map(|(_, r)| r.cash).sum();
            let card: u64 = rows.iter().map(|(_, r)| r.card).sum();
            ui.collapsing(
                format!(
                    "Операции смены  ·  {}      Наличные {} ₽      Карта {} ₽",
                    rows.len(),
                    rub(cash),
                    rub(card)
                ),
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(120.)
                        .show(ui, |ui| {
                            for (o, r) in rows.iter().rev() {
                                ui.label(format!(
                                    "Стол {}   {}   {} ₽   Зачёт {} ₽",
                                    o.table,
                                    if o.closed {
                                        "Расчёт"
                                    } else {
                                        "Предоплата"
                                    },
                                    rub(r.cash + r.card),
                                    rub(r.credit)
                                ));
                            }
                        });
                },
            );
        });
        egui::SidePanel::right("order")
            .exact_width(360.)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(12.);
                ui.heading(format!("Стол {}   /   Заказ", self.table));
                let Some(o) = s.orders.get(&self.table) else {
                    ui.label(if s.active {
                        "Выберите блюдо в меню"
                    } else {
                        "Откройте смену"
                    });
                    return;
                };
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 290.).max(80.))
                    .show(ui, |ui| {
                        for (line, i) in o.items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if o.pending.is_none() && o.prepaid == 0 && ui.button("−").clicked()
                                {
                                    cmd = Some(Remove { line })
                                }
                                ui.label(format!("{} ₽    {}", rub(i.price), i.name));
                            });
                        }
                    });
                ui.separator();
                ui.label(format!(
                    "Сумма {} ₽    Внесено {} ₽",
                    rub(o.total()),
                    rub(o.prepaid)
                ));
                ui.heading(format!("К оплате {} ₽", rub(o.total() - o.prepaid)));
                if let Some(r) = &o.pending {
                    ui.label(if r.kind == "final" {
                        "Полный расчёт"
                    } else {
                        "Предоплата"
                    });
                    ui.label(format!(
                        "Наличные {} ₽   Карта {} ₽",
                        rub(r.cash),
                        rub(r.card)
                    ));
                    if !r.issued {
                        if ui
                            .button(if self.device == Device::Demo {
                                "Имитировать выдачу"
                            } else {
                                "Отправить чек на стендовую ККТ"
                            })
                            .clicked()
                        {
                            cmd = Some(Issue)
                        }
                    } else if ui.button("Чек выдан, расчёт подтверждён").clicked()
                    {
                        cmd = Some(Confirm)
                    }
                } else {
                    ui.label("Наличные, ₽");
                    ui.text_edit_singleline(&mut self.cash);
                    ui.label("Карта, ₽");
                    ui.text_edit_singleline(&mut self.card);
                    ui.horizontal(|ui| {
                        for (prepay, label) in [(true, "Предоплата"), (false, "Итоговый чек")]
                        {
                            if ui
                                .add_enabled(
                                    !prepay || self.device == Device::Demo,
                                    egui::Button::new(label),
                                )
                                .clicked()
                            {
                                if let (Some(cash), Some(card)) =
                                    (amount(&self.cash), amount(&self.card))
                                {
                                    cmd = Some(Prepare { prepay, cash, card })
                                } else {
                                    self.msg = "Проверьте суммы".into()
                                }
                            }
                        }
                    });
                }
            });

        let mut table = self.table;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.);
            ui.heading("Зал");
            ui.horizontal_wrapped(|ui| {
                for n in 1..=12 {
                    let mut b = egui::Button::new(format!("{n:02}")).min_size(egui::vec2(60., 44.));
                    if s.orders.contains_key(&n) {
                        b = b.fill(Color32::from_rgb(255, 215, 146))
                    }
                    if n == table {
                        b = b.stroke(egui::Stroke::new(3_f32, green))
                    }
                    if ui.add(b).clicked() {
                        table = n
                    }
                }
            });
            ui.add_space(16.);
            ui.heading("Меню");
            ui.collapsing("Добавить позицию", |ui| {
                ui.label("Название");
                ui.text_edit_singleline(&mut self.name);
                ui.label("Цена, ₽");
                ui.text_edit_singleline(&mut self.price);
                if ui.button("Сохранить").clicked() {
                    cmd = Some(Product {
                        name: self.name.clone(),
                        price: amount(&self.price).unwrap_or(0),
                    })
                }
            });
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_enabled_ui(
                    s.active && s.orders.get(&table).is_none_or(|o| o.pending.is_none()),
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (item, i) in s.menu.iter().enumerate() {
                                if ui
                                    .add_sized(
                                        [155., 85.],
                                        egui::Button::new(format!(
                                            "{}\n{} ₽",
                                            i.name,
                                            rub(i.price)
                                        )),
                                    )
                                    .clicked()
                                {
                                    cmd = Some(Add { item })
                                }
                            }
                        });
                    },
                );
            });
        });
        if table != self.table {
            self.table = table;
            self.reset()
        } else if let Some(c) = cmd {
            self.msg = self.execute(c).err().unwrap_or_default()
        }
    }
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120., 720.])
            .with_min_inner_size([850., 600.]),
        ..Default::default()
    };
    eframe::run_native(
        "Piffo",
        options,
        Box::new(|cc| {
            let device = Device::configured()?;
            if device != Device::Demo {
                let dir = format!("data/{device:?}");
                fs::create_dir_all(&dir)?;
                std::env::set_current_dir(dir)?;
            }
            fs::create_dir_all("data")?;
            let lock = File::create("data/session.lock")?;
            lock.try_lock().map_err(|_| "Piffo уже запущена")?;
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            cc.egui_ctx.style_mut(|s| {
                s.spacing.item_spacing = egui::vec2(9., 10.);
                s.spacing.button_padding = egui::vec2(12., 9.);
                for f in s.text_styles.values_mut() {
                    f.size += 3.
                }
            });
            let mut app = App {
                state: load()?,
                device,
                table: 1,
                name: String::new(),
                price: String::new(),
                cash: String::new(),
                card: String::new(),
                msg: String::new(),
                _lock: lock,
            };
            app.reset();
            Ok(Box::new(app))
        }),
    )
}
