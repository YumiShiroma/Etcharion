# etcharion-project

Архив `.etchio`: манифест, версии формата, миграции.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-gerber`, `etcharion-excellon`, `etcharion-ops`, `etcharion-dfm`, `etcharion-netlist`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Читаем v6, пишем v6 до 0.1.0. Архив, записанный Rust, обязан читаться обратно
тем же ридером с тем же каноническим набором слоёв.

## Что тестируется

Round-trip архива, лимиты и защита от path traversal, миграции и
замороженный legacy-корпус.
