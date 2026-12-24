# Совместная разработка

Каждый участник работает в своей копии репозитория и открывает в Codex корень Piffo. Для публикации веток в этом репозитории нужен доступ на запись. Владелец управляет [доступом](https://github.com/Lafaos/Piffo/settings/access).

## Первая задача

Выберите или создайте [задачу](https://github.com/Lafaos/Piffo/issues), назначьте одного исполнителя и укажите критерии готовности, модули и зависимости. Перед стартом проверьте [открытые PR](https://github.com/Lafaos/Piffo/pulls). Разделение ролей в [плане](ROADMAP.md) можно менять от задачи к задаче.

В новой рабочей папке выполните

```powershell
git clone https://github.com/Lafaos/Piffo.git
cd Piffo
git fetch origin
git switch --no-track -c feature/42-table-map origin/develop
```

В существующей чистой копии достаточно двух последних команд. Замените 42 и table-map на номер и название задачи. Префиксы веток — feature/, fix/, docs/ и chore/. Передайте Codex номер задачи, ожидаемый результат и ссылку на связанный PR. Пример запроса

> Прочитай AGENTS.md. Работаем в feature/42-table-map. Добавь отображение занятых столов по данным Register. Существующие правила оплаты сохраняются. Проверь пустой и занятый зал.

## Проверки

Установите стабильный Rust для Windows x64, rustfmt и clippy. Сведения о компиляторе и запуске есть в [README](README.md). Запускайте команды в корне проекта.

```powershell
$env:PIFFO_KKT = 'demo'
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --workspace --all-targets -- -D warnings
cargo +stable test --locked --workspace
cargo +stable check --locked -p piffo --no-default-features
cargo +stable build --release --locked -p piffo
```

Для интерфейса откройте учебную кассу и повторите [пример заказа](README.md#запуск). Для ККТ укажите покрытые имитацией случаи и отдельно результаты стенда. В [GitHub Actions](https://github.com/Lafaos/Piffo/actions/workflows/ci.yml) проверка Windows x64 / Rust запускается для PR в develop и main, при push в эти ветки и вручную. Push только в рабочую ветку без PR проверку не запустит.

## Публикация и ревью

Проверьте `git status -sb` и `git diff`. Добавьте только файлы задачи через `git add` и проверьте их командой `git diff --cached`. Пример для изменения интерфейса

```powershell
git add desktop/src/main.rs
git diff --cached --check
git commit -m "Отобразить занятые столы в зале"
git push -u origin HEAD
```

1. Откройте [Pull Request](https://github.com/Lafaos/Piffo/compare) из своей ветки, выбрав develop в поле base. В описании укажите Refs #42. Ссылка не закрывает задачу автоматически при слиянии в промежуточную ветку.
2. Второй участник проверяет сценарий, границы задачи, совместимость и результаты CI. Исправления отправляются в ту же ветку. Дождитесь успешной проверки и одобрения коллеги.
3. Если develop изменилась, в чистой рабочей ветке выполните `git fetch origin`, затем `git merge origin/develop`. При конфликте сравните обе реализации и согласуйте общий контракт. После разрешения конфликтов выполните проверки и обычный push. Не заменяйте чужую работу целиком. Для отмены начатого слияния есть `git merge --abort`.
4. Объедините рабочую ветку в develop через Squash and merge. После проверки результата удалите только свою завершённую ветку. В задаче отметьте, что изменение включено в develop.
5. Для выпуска создайте [PR из develop в main](https://github.com/Lafaos/Piffo/compare/main...develop). Перечислите задачи через Closes #42, укажите проверенные сценарии и ограничения. Используйте merge commit, чтобы сохранить общую историю долгоживущих веток.

Это договорённости команды. Обязательное ревью и блокировку прямых push можно отдельно включить в настройках GitHub.
