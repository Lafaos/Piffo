# Карта модулей

| Путь | Ответственность | Быстрая проверка |
|---|---|---|
| [desktop](../desktop/src/main.rs) | Окно egui, выбор режима, загрузка, сохранение, координация печати | cargo run --locked -p piffo |
| [pos](../modules/pos/src/lib.rs) | Register, команды, заказы, смены, история, интерфейс Profile | cargo test --locked -p piffo-ru |
| [ru](../modules/ru/src/lib.rs) | Учебный расчёт сумм и зачёта, сценарии кассы в [тестах](../modules/ru/tests/service.rs) | cargo test --locked -p piffo-ru |
| [fiscal](../modules/fiscal/src/lib.rs) | Режимы устройств, проверка ограничений, команды драйверов и [Windows COM](../modules/fiscal/src/com.rs) | cargo test --locked -p piffo-fiscal |

## Как добавить пакет

1. В корне выполните `cargo new --lib modules/kitchen --name piffo-kitchen`, заменив kitchen на имя модуля. Шаблон modules/* уже включает пакеты. Проверьте результат через `cargo metadata --no-deps --format-version 1`.
2. Определите входные данные и результат. Если нужны типы заказа, подключите piffo-pos по относительному пути. Ядро не зависит от окна и драйверов.
3. В desktop/Cargo.toml подключите пакет. Для отключаемой функции используйте optional dependency и feature с dep:. Проверьте сборку с функцией и без неё. Для новых комбинаций добавьте проверку в CI.
4. Добавьте тест пользовательского сценария и раздел в [описание контрактов](interfaces.md). Укажите порядок обновления, если меняется сохранённый заказ.

Cargo.lock, Cargo.toml и desktop/src/main.rs часто меняются в обеих ветках. При конфликте сначала объедините манифесты, затем согласуйте lock-файл средствами Cargo и проверьте список зависимостей.
