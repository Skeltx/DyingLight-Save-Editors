# Dying Light Family Save Editors

**Русский** | [English](README.en.md) · [English changelog](CHANGELOG.en.md)

[![Лицензия: MIT](https://img.shields.io/badge/лицензия-MIT-3da639?style=flat-square)](LICENSE)
[![Платформа: Windows 10/11 x64](https://img.shields.io/badge/платформа-Windows%2010%2F11%20x64-0078D4?style=flat-square)](https://github.com/Skeltx/DyingLight-Save-Editors/releases)
[![Rust](https://img.shields.io/badge/Rust-stable-CE422B?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Статус: альфа](https://img.shields.io/badge/статус-alpha-F59E0B?style=flat-square)](CHANGELOG.md)

Три **самостоятельных редактора сохранений** для Windows (Rust + Tauri 2) с общим ядром и общим интерфейсом, но собственным именем, иконкой, темой, папкой данных и бэкапов:

- **Dying Light — Save Editor** — `DyingLightSaveEditor.exe`
- **Dying Light 2 — Save Editor** — `DyingLight2SaveEditor.exe`
- **Dying Light: The Beast — Save Editor** — `DyingLightBeastSaveEditor.exe`

Каждый редактор умеет открывать сейвы своей игры, менять предметы и навыки, экспортировать **Item List** в `.txt`, работать с **пресетами** и **бэкапами**. В поставку не входят сейвы, `.rpack`, извлечённые иконки, обложки, таблицы локализации и другие файлы игр Techland.

> **Статус — альфа `v0.1.2-alpha`.** Редакторы собираются и проходят тесты на копиях реальных сейвов (открытие → правка → сохранение → повторное открытие). Загрузка изменённых копий в самой игре автоматически не проверялась — перед использованием проверяйте копию в игре.

## Скачать

Готовые сборки лежат в разделе **[Releases](https://github.com/Skeltx/DyingLight-Save-Editors/releases)**. В каждом архиве — портативный `.exe`, установщик NSIS, инструкция и лицензии.

| Редактор | Поддерживаемая версия | Архив |
|---|---|---|
| Dying Light | 1.55.0 · Steam build 24076292 | [DyingLight1_SaveEditor_v0.1.2-alpha.zip](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLight1_SaveEditor_v0.1.2-alpha.zip) |
| Dying Light 2: Stay Human | 1.31.0 · `Patch31_v142` · Steam build 27228168 | [DyingLight2_SaveEditor_v0.1.2-alpha.zip](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLight2_SaveEditor_v0.1.2-alpha.zip) |
| Dying Light: The Beast | 1.8.1 · `DLTB_Patch07_v220` · Steam build 26402545 | [DyingLightTheBeast_SaveEditor_v0.1.2-alpha.zip](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLightTheBeast_SaveEditor_v0.1.2-alpha.zip) |

Контрольные суммы архивов: [SHA256SUMS.txt](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/SHA256SUMS.txt). Все изменения по версиям — в [CHANGELOG.md](CHANGELOG.md).

**Требования:** Windows 10/11 x64 и Microsoft Edge WebView2 Runtime (в Windows 10/11 уже установлен; установщик поставит недостающее). Права администратора не нужны. Для DL1 рядом с `DyingLightSaveEditor.exe` должна лежать папка `tools` с `editor.exe` — она уже входит в архив.

## Скриншоты

![Dying Light — инвентарь и хранилище](docs/screenshots/dl1-items.png)

| Dying Light | Dying Light 2 | Dying Light: The Beast |
|---|---|---|
| ![Dying Light — обзор](docs/screenshots/dl1-overview.png) | ![Dying Light 2 — обзор](docs/screenshots/dl2-overview.png) | ![The Beast — обзор](docs/screenshots/beast-overview.png) |
| ![Dying Light — карточка предмета](docs/screenshots/dl1-item-edit.png) | ![Dying Light 2 — инвентарь](docs/screenshots/dl2-items.png) | ![The Beast — инвентарь](docs/screenshots/beast-items.png) |
| ![Dying Light — Item List](docs/screenshots/dl1-itemlist.png) | ![Dying Light 2 — Item List](docs/screenshots/dl2-itemlist.png) | ![The Beast — Item List](docs/screenshots/beast-itemlist.png) |

## Возможности

- **Открытие сейвов:** список найденных слотов (Steam `userdata`, библиотеки Steam, «Документы») или выбор файла вручную; поддерживаются пути с кириллицей. Одинаковые пути дедуплицируются, а для Steam-сейвов показывается **ник игрока и аккаунт** — одинаковые имена файлов у разных аккаунтов больше не выглядят дублями.
- **Метки сейвов:** своё название и теги для каждого сохранения. Хранятся локально (`labels.json` в папке данных редактора) и по желанию вшиваются в **gzip-заголовок сейва** (FEXTRA): сжатые данные и контрольная сумма не меняются. Вместе с меткой вшивается **автор** — имя и ссылка на профиль (Steam/GitHub), так что другой пользователь редактора увидит, кто поставил метку.
- **Профили автора (локальные):** несколько профилей в `%LOCALAPPDATA%\DLFamilyEditors\profiles.json` (общие для всех трёх редакторов) — имя, Steam ID/ссылка и GitHub. При первом запуске профиль заполняется из локального Steam-аккаунта; активный профиль подписывает новые метки. Это не вход в аккаунт и не проверка владения, а декларативная подпись со ссылками на публичные профили.
- **DL1:** раздел «Инвентарь» с вкладками «Все», «Рюкзак», «Хранилище», «Экипировка», «Быстрый доступ» и «Косметика» — редкость (`attributes.color`), чертёж (`craftPlan`), слоты улучшений (`upgradeSockets` до 6 слотов), боеприпасы (`ammoId`), количество, прочность (`condition`), ремонты, числовой ID и внутреннее имя предмета; замена предмета по каталогу `validitemids.scr` установленной игры (2550 имён, поиск и выбор прототипа); дублирование и удаление; переключатель языка названий RU/EN (строки читаются из `DataEn.pak`/`DataRu.pak` вашей установленной игры); здоровье, ярость, наличные инвентаря и хранилища, прошедшие дни, время суток. В разделе «Косметика» — открытие и закрытие обликов игрока и багги по отдельности или кнопкой «Открыть всё» (списки `SgAppearances` / `SgVehicleAppearances` в сейве). Навыки показаны в виде игрового дерева: переключаемые ветки «Сила», «Ловкость», «Выживание», «Багги» и «Легенда» со связями и требованиями, русские названия, ввод своего числа изученных навыков в ветке (для «Легенды» — уровень 0…250), кнопка быстрого переключения 0/1 у обычных навыков, поле уровня 0…65535, легендарные навыки и сводка «Уровень и легенда»; при изменении синхронизируется соответствующий бафф навыка.
- **DL2 / The Beast:** предметы в фиксированных слотах — ID в пределах размера слота, уровень, seed, количество, прочность; удаление слота с проверкой целостности сейва; редактирование очков базовых и легендарных навыков.
- **Item List:** выбор предметов и полей открытого сейва, RU/EN, два формата `.txt` (блоки «Поле: значение» или одна строка на предмет через запятую), кодировка UTF-8 с BOM. Экспорт работает и в режиме «только чтение».
- **Пресеты** `.dlpreset.json`: снимок статов предметов текущего сейва и применение к сейву той же игры. Пресет другой игры помечается и блокируется.
- **Бэкапы:** ручные с заметкой и автоматические перед записью, установкой в слот и восстановлением; настраиваемая ротация, своя папка, восстановление, экспорт и удаление.
- **Безопасная запись:** атомарная замена через временный файл; «Сохранить», «Сохранить как…», «Установить в слот», **«Свап сохранений»** (обмен содержимым двух `.sav`-слотов, когда игровых слотов не хватает; метки переезжают вместе с содержимым, оба файла уходят в бэкап); проверка свободного места до записи.
- **Защита версий:** для DL2 и The Beast версия берётся из заголовка сейва (`EVersion::…`). При несовпадении с поддерживаемой сейв открывается **только для чтения** (правка, запись, установка в слот и пресеты заблокированы, Item List доступен). Для DL1 версия определяется по установленной игре; если она отличается от проверенной, запись блокируется. Если игра не найдена, версия DL1 не определяется и запись разрешена с предупреждением.
- **Оформление:** у каждого приложения своя тёмная тема; обложка берётся из локальных файлов (своя → кэш Steam `librarycache` → обои из папки игры), иначе используется тематический фон. В поставку обложки не вшиты.
- **Настройки:** папка/EXE игры, обложка, автобэкапы, язык и формат Item List по умолчанию — собраны в компактные карточки с иконками.

## Ограничения альфы

- **DL1-движок** — обёртка над проверенным MIT-конвертером SteffenL (`editor.exe sample/update`); собственный Rust-код читает локализацию/список обликов из паков игры и патчит списки косметики в секции 102 сейва после конвертера. Адаптер изолирован в `crates/dl-formats/src/dl1.rs`, `dl1_loc.rs` и `dl1_cosmetics.rs`.
- **DL2 / The Beast** — редактирование только в фиксированных слотах, без добавления, дублирования и перемещения предметов. Поля «уровень», «seed», «количество» могут быть служебными/битовыми — большие значения игра может не принять. Удаление поддерживается не для каждого слота: после удаления сейв повторно разбирается и сравнивается с исходным, при расхождении файл не изменяется.
- **Иконки и названия предметов** — тематические заглушки; для DL1 названия и описания читаются из локализации установленной игры (`DW/DataEn.pak`, `DW/DataRu.pak`) прямо на вашем компьютере и в поставку не входят, а для DL2/Beast используются осмысленные идентификаторы из таблиц ID. Если папка игры не найдена, DL1 показывает внутренние имена.
- **Проверка в игре** не автоматизирована: тесты проверяют round-trip на копиях сейвов, бэкапы и восстановление. После записи загрузите проверочную копию в игре; Steam Cloud может перезаписать локальный файл — на время проверки синхронизацию лучше отключить.
- **Только Windows x64.** Поддержки Linux/macOS и мобильных версий нет.

## Быстрый старт

1. Закройте игру и скачайте архив своего редактора из [Releases](https://github.com/Skeltx/DyingLight-Save-Editors/releases).
2. Распакуйте архив целиком (для DL1 — вместе с папкой `tools`) и запустите `.exe` из папки. Установщик нужен только если нет WebView2 или хочется ярлык.
3. На вкладке «Обзор» выберите найденный сейв или укажите файл вручную.
4. Внесите правки и нажмите «Сохранить» (оригинал уйдёт в бэкап) или «Сохранить как…», чтобы работать с копией. Для проверки удобнее «Сохранить как…» и загрузить копию в игре.
5. Проверьте изменённый сейв в игре. Если что-то пошло не так — восстановите оригинал из вкладки «Бэкапы».

## Сборка из исходников

Требования: Windows 10/11 x64, Rust stable (MSVC, `x86_64-pc-windows-msvc`), Node.js и `@tauri-apps/cli` 2.x (команда `tauri`), WebView2 Runtime.

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# Проверка и отладочная сборка всех крейтов
cargo test --workspace --locked
cargo build -p dl-app-dl1 -p dl-app-dl2 -p dl-app-beast

# Релизная сборка и установщик NSIS (из папки нужного крейта)
cd crates\dl-app-dl1;  tauri build
cd ..\dl-app-dl2;      tauri build
cd ..\dl-app-beast;    tauri build
```

Фронтенд (`apps/ui`) вшивается в `.exe` при сборке (`frontendDist = "../../apps/ui"`). Для DL1 установщик кладёт `editor.exe` в `tools/editor.exe`. Готовые exe и установщики появляются в `target\release\`; папка `dist\` используется только для локальной сборки архивов и в репозиторий не входит.

## Тесты

```powershell
# Без реальных сейвов: 25 тестов, тесты с DL_TEST_SAVE_* корректно пропускаются
cargo test --workspace --locked

# Полный прогон на копиях реальных сейвов (оригиналы не изменяются)
$env:DL_TEST_SAVE_DL1   = "...\239140\remote\out\save\save_coop_0.sav"
$env:DL_TEST_SAVE_DL2   = "...\534380\remote\out\save\save_main_2.sav"
$env:DL_TEST_SAVE_BEAST = "...\3008130\remote\out\save\save_ft_0.sav"
$env:DL_TEST_ENV        = "1"   # также включить проверку определения игр и обложек
cargo test --workspace --locked -- --test-threads=1
```

Покрыто: лимиты и валидация полей (включая `NaN`/`Inf`), рендер Item List, пресеты и их привязка к игре, бэкапы и ротация, атомарная запись, нехватка свободного места, кириллица в путях, отклонение мусорных и чужих файлов, режим «только чтение» для неизвестной версии, полный поток приложения для всех трёх игр и round-trip движков на копиях реальных сейвов.

## Структура репозитория

```text
apps/ui/                        общий фронтенд: index.html, styles.css, app.js, иконки
crates/dl-core/                 модели, лимиты, Item List, пресеты, бэкапы, настройки (без UI и Tauri)
crates/dl-formats/              движки: dl1.rs (SteffenL CLI), dl2beast_engine.rs + dl2beast/ (MIT Marcel-TO),
                                таблицы ID и bin/editor.exe
crates/dl-app-core/             Tauri-команды (36), состояние, определение игры/обложек/версий/ников Steam и профилей, тесты потока
crates/dl-app-dl1/              Tauri-приложение DL1: конфиг, иконки, окно, ресурс tools/editor.exe
crates/dl-app-dl2/              Tauri-приложение DL2
crates/dl-app-beast/            Tauri-приложение The Beast
docs/screenshots/               скриншоты интерфейса для README
tools/make_icons.py             генератор оригинальных иконок приложений
.github/workflows/ci.yml        CI: cargo test --workspace --locked на Windows
CHANGELOG.md                    история версий
```

## Лицензии и правовая информация

- **Код редакторов** — MIT, см. [LICENSE](LICENSE).
- **Парсер DL2/Beast и таблицы ID** основаны на MIT-проекте Marcel T.O ([DL2_Save_Editor](https://github.com/Marcel-TO/DL2_Save_Editor)); текст лицензии — [LICENSE-MIT-DL2-Save-Editor.txt](LICENSE-MIT-DL2-Save-Editor.txt) и `ЛИЦЕНЗИИ.txt` в поставках.
- **`editor.exe` для DL1** — MIT-утилита SteffenL (Dying Light Save Editor v0.1.0, © 2020 Steffen André Langnes, https://www.steffenl.com/), поставляется без изменений.
- **Tauri, Rust-крейты и WebView2** — под своими открытыми лицензиями (MIT/Apache-2.0).
- **Dying Light, Dying Light 2 и Dying Light: The Beast** — товарные знаки Techland. Редакторы не являются официальным продуктом Techland и не содержат файлов игры.

## Обратная связь

- [Issues](https://github.com/Skeltx/DyingLight-Save-Editors/issues) — ошибки, вопросы и предложения.
- [Releases](https://github.com/Skeltx/DyingLight-Save-Editors/releases) — сборки и контрольные суммы.
- [CHANGELOG.md](CHANGELOG.md) — что изменилось между версиями.
