use piffo_pos::{Command, Item, Profile, Register};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use tiny_http::{Header, Method, Response, Server};

#[derive(Deserialize)]
struct Request {
    revision: u64,
    table: u8,
    command: Command,
}

#[cfg(not(feature = "ru-demo"))]
struct Disabled;
#[cfg(not(feature = "ru-demo"))]
impl Profile for Disabled {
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

fn change(state: &mut Register, profile: &dyn Profile, body: &[u8]) -> Result<(), &'static str> {
    let r: Request = serde_json::from_slice(body).map_err(|_| "Неверный запрос")?;
    #[cfg(not(feature = "ru-demo"))]
    if matches!(r.command, Command::Issue | Command::Confirm) {
        return Err("Модуль расчётов отключён");
    }
    let mut next = state.clone();
    next.execute(profile, r.revision, r.table, r.command)?;
    save(&next).map_err(|_| "Ошибка сохранения")?;
    *state = next;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    #[cfg(feature = "ru-demo")]
    let profile = piffo_ru::Demo;
    #[cfg(not(feature = "ru-demo"))]
    let profile = Disabled;
    let addr = "127.0.0.1:8787";
    let server = Server::http(addr)?;
    fs::create_dir_all("data")?;
    let path = Path::new("data/register.json");
    let mut state: Register = if path.try_exists()? {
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
    println!("Piffo DEMO http://{addr}");
    for mut req in server.incoming_requests() {
        let header = |key: &'static str| {
            req.headers()
                .iter()
                .find(|h| h.field.equiv(key))
                .map(|h| h.value.as_str())
        };
        let valid = header("Host") == Some(addr)
            && header("Origin").is_none_or(|o| o == "http://127.0.0.1:8787");
        let json = header("Content-Type") == Some("application/json");
        let (code, mime, body) = match (req.method(), req.url()) {
            _ if !valid => (403, "text/plain", "Forbidden".into()),
            (&Method::Get, "/") => (200, "text/html", include_str!("index.html").to_string()),
            (&Method::Get, "/api/v1/state") => {
                (200, "application/json", serde_json::to_string(&state)?)
            }
            (&Method::Post, "/api/v1/commands") if json => {
                let mut buf = Vec::new();
                if req.as_reader().take(8193).read_to_end(&mut buf).is_err() || buf.len() > 8192 {
                    (400, "text/plain", "Invalid body".into())
                } else {
                    match change(&mut state, &profile, &buf) {
                        Ok(()) => (200, "application/json", serde_json::to_string(&state)?),
                        Err(e) => (409, "text/plain", e.into()),
                    }
                }
            }
            _ => (404, "text/plain", "Not found".into()),
        };
        let _ = req.respond(
            Response::from_string(body)
                .with_status_code(code)
                .with_header(
                    Header::from_bytes("Content-Type", format!("{mime}; charset=utf-8")).unwrap(),
                )
                .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
        );
    }
    Ok(())
}
