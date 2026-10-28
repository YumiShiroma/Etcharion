# Etcharion — инструкции проекта

Etcharion — открытая CAM/DFM-станция для технологической подготовки производства
печатных плат. Linux, нативный Vulkan, Rust. Каноническая модель — целые
нанометры. Этот файл — закон для любого агента и человека, работающего в
репозитории. Если правило здесь противоречит удобству, побеждает правило.

## Команды

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace          # или cargo test --workspace
cargo xtask check-arch
cargo xtask i18n-check
```

Перед коммитом обязательны все пять. `cargo xtask parity` и `cargo xtask bench`
подключаются на этапе 0.0.3.

## Архитектурные правила

### Граф зависимостей как закон

Разрешения только в одну сторону:

```text
model <- geom <- {gerber, excellon, odbpp, ipc2581} <- ops <- dfm/netlist/diff <- project <- cli
model <- columnar <- render <- ui <- app
```

`model` не зависит ни от чего, кроме `std`, `serde`, `serde_json` и `thiserror`. `ui` не
знает про парсеры. Проверяется не глазами, а `cargo xtask check-arch`: обход
`cargo metadata` и падение на запрещённом ребре.

Разрешённые рёбра — это **потолок, а не цель**. Новое ребро допустимо, только
если без него нельзя, и тогда оно сначала появляется в таблице ниже, в
`docs/architecture.md` и в `xtask/src/main.rs`.

| Крейт | Может зависеть от |
|---|---|
| `etcharion-model` | — |
| `etcharion-geom` | model |
| `etcharion-gerber` | model, geom |
| `etcharion-excellon` | model, geom |
| `etcharion-odbpp` | model, geom |
| `etcharion-ipc2581` | model, geom |
| `etcharion-columnar` | model |
| `etcharion-ops` | model, geom, columnar, gerber, excellon, odbpp, ipc2581 |
| `etcharion-dfm` | model, geom, columnar, ops |
| `etcharion-netlist` | model, geom, columnar, ops |
| `etcharion-diff` | model, geom, columnar, ops |
| `etcharion-project` | model, geom, columnar, gerber, excellon, odbpp, ipc2581, ops, dfm, netlist, diff |
| `etcharion-render` | model, geom, columnar |
| `etcharion-i18n` | — |
| `etcharion-ui` | model, geom, columnar, ops, dfm, netlist, diff, project, render, i18n |
| `etcharion-cli` | model, geom, columnar, ops, dfm, netlist, diff, project |
| `etcharion-app` | все продуктовые крейты |
| `xtask` | — (инструмент разработчика, не продуктовый крейт) |

Ограничения на внешние зависимости:

- `model` — только `serde`, `serde_json` и `thiserror`. `serde_json` разрешён
  как модель данных `serde`: элементы библиотеки хранят полезную нагрузку в
  JSON, иначе чужие элементы не пережили бы сохранение.
- `egui`/`eframe` — только в `ui`.
- `wgpu`/`winit` — только в `render`.
- `clap` — только в `cli`.
- Парсеры (`gerber`, `excellon`, `odbpp`, `ipc2581`) не знают про `ops`.

### Единицы — типами, а не комментариями

`struct Nm(i64)`, `struct Deg(f64)`, `struct Mm(f64)`. Голый `i64` в публичных
сигнатурах запрещён. `Mm` живёт только на границе UI и рендера. В Python это
дисциплина, в Rust это ошибка компиляции — не упускать.

### Инварианты — в конструкторах

`BBox::new` не даёт `max < min`. `Region` требует ≥3 точек и правильного
обхода колец. `Aperture` валидируется при создании. Никаких «правильных по
договорённости» структур, которые можно собрать неправильно.

### Детерминизм — контракт, а не побочный эффект

Округление до нм, удаление коллинеарных вершин, старт кольца с
лексикографически минимальной точки, дырки по часовой стрелке, сортировка по
bbox. Записано в `docs/geometry.md` и покрыто `proptest`, а не «как
получилось».

### Ошибки

`thiserror` в библиотеках, `anyhow` только в `app` и `cli`.
`unwrap`/`expect`/`panic!` запрещены в библиотеках: `clippy::unwrap_used`,
`clippy::expect_used`, `clippy::panic` стоят в `deny` на уровне воркспейса.
В тестах разрешены через `#![cfg_attr(test, allow(...))]` в корне крейта.
Парсеры обязаны возвращать `Result` на любом мусоре.

### Потоки

UI-поток никогда не блокируется. Снимки `Arc<ColumnarLayer>` уходят в рабочие
потоки, результаты — через `crossbeam-channel`. `rayon` только внутри чистых
функций, без общего состояния.

### Паники

`panic = "abort"` в release. Паника в рабочем потоке ловится на границе и
превращается в отчёт, а не в мёртвое окно.

### unsafe

`#![forbid(unsafe_code)]` во всех крейтах. Если понадобится (dlopen Vulkan,
mmap) — отдельный маленький крейт с явным разрешением и комментарием,
объясняющим инвариант.

### Публичный API

По умолчанию `pub(crate)`. Всё `pub` — это semver-обязательство.
`publish = false` во всех крейтах до 0.1.0.

## Контроль версий

**Trunk-based.** `master` всегда зелёный, короткие ветки, линейная история без
merge-коммитов. Никакой долгоживущей `dev`.

- Ветки: `feat/0.0.2-columnar`, `fix/gerber-macro-rotation`, `perf/render-lod`.
- Коммиты: Conventional Commits. Scope — имя крейта: `feat(gerber):`,
  `perf(render):`, `docs(roadmap):`. В теле — почему, не что.
- Теги: аннотированные `v0.0.1`. Версия в `Cargo.toml` через
  `version.workspace = true`, одна на весь воркспейс.
- `master` защищён с 0.0.1: CI обязателен, push напрямую запрещён,
  `Signed-off-by` обязателен.
- `release/0.0.5` — только если нужен хотфикс после тега.

## Данные

`fixtures-private/` в `.gitignore`, как в Python. Реальные платы — никогда в
репозиторий. Крупные тестовые наборы — по переменной `ETCHARION_FIXTURES`, не
через LFS.

## Корпус соответствия

Корпус коммитится. Он генерируется из Python-оракула, но хранится в
репозитории: это тестовый оракул. Рядом — скрипт перегенерации и CI-проверка
воспроизводимости. Подробности — `docs/parity.md`.

Старый репозиторий `openCAM` используется только на чтение. Его состояние
фиксируется хешем, а не тегом: мы его не трогаем.

## Документация

```text
docs/
├── architecture.md      граф крейтов и правила границ
├── geometry.md          единицы, инварианты, детерминизм
├── render.md            пайплайны, буферы, LOD, выбор адаптера
├── formats/             gerber.md, excellon.md, odbpp.md, ipc2581.md, project.md
├── dfm.md, panelization.md, roadmap.md
├── benchmarks.md        датированные замеры с окружением
├── parity.md            как устроен корпус и как его обновлять
└── adr/                 0001-render-backend.md, 0002-boolean-kernel.md, ...
```

- ADR на каждое необратимое решение. Формат: контекст, варианты, решение,
  последствия. ADR не редактируются — только помечаются «заменён на NNNN».
- README в каждом крейте: назначение, разрешённые зависимости, инварианты, что
  тестируется.
- `#![warn(missing_docs)]` на `model` и `geom`; `//!` в каждом модуле объясняет
  назначение и инварианты.
- `docs/roadmap.md` обновляется в том же коммите, что и поведение.
- Каждый замер дописывается в `docs/metrics-log.md`: команда, профиль сборки,
  фикстура, результат. Сводные таблицы — в `docs/benchmarks.md`.
- `CHANGELOG.md` генерируется `git-cliff` из коммитов, по этапам.
- Этот файл переписывается под Rust: команды, границы крейтов, запреты.

## Качество и процесс

**Definition of Done** для любого изменения: `cargo fmt --check`,
`clippy -D warnings`, `nextest`, `insta`-снапшоты, корпус соответствия зелёный,
документация и roadmap обновлены, для perf-коммита — замер.

**CI, три джобы:** lint+test на каждый push; parity (нужен Python-оракул) на
каждый PR и ночью; bench раз в неделю с записью чисел в `docs/benchmarks.md`.

**Фаззинг парсеров с первого дня.** `cargo-fuzz` на `gerber` и `excellon`:
вход — недоверенные файлы, свойство — «не паникует, не зависает».

**Бюджеты производительности как тесты.** `criterion` с порогом регрессии,
`dhat` для подсчёта аллокаций на объект модели. Числа фиксируются с датой и
окружением.

**MSRV** зафиксирован в `rust-toolchain.toml` и поднимается осознанно.

**Зависимости:** минимум, `cargo-deny` (лицензии, дубликаты, уязвимости),
`cargo-machete` (неиспользуемые). Все egui-крейты строго одной версии —
`cargo tree --duplicates` в CI.

## Интерфейс

- `egui` 0.36 + кастомный проход `wgpu` через `frame.wgpu_render_state()`.
  Плата и интерфейс рисуются в одну поверхность, без композитинга виджетов.
- Выбор GPU явный: `--gpu discrete|integrated|index:N|software`, диагностика в
  «О программе».
- i18n обязательна: ни одной строки интерфейса в коде, только ключи. Ресурсы в
  `crates/i18n/locales/<lang>/etcharion.ftl`. `cargo xtask i18n-check` падает на
  расхождении наборов ключей между локалями.

## Чего не делать

- Не добавлять крейт, не добавив его в таблицу и в `xtask`.
- Не тащить `anyhow` в библиотеки, а `unwrap` — вообще куда-либо, кроме тестов.
- Не вводить глобальное изменяемое состояние.
- Не коммитить реальные производственные данные.
- Не начинать оптимизацию без профиля и не закрывать перф-задачу без числа.
- Не менять формат проекта без ADR.
