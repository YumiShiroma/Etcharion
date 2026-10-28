# etcharion-project

Архив `.etcharion`: манифест, версии формата, миграции.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-gerber`, `etcharion-excellon`, `etcharion-odbpp`, `etcharion-ipc2581`, `etcharion-ops`, `etcharion-dfm`, `etcharion-netlist`, `etcharion-diff`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Читаем v6, пишем v6 до 0.1.0. Архив, записанный Rust, обязан открываться Python-оракулом.

## Что тестируется

Корпус: round-trip проекта в обе стороны.
