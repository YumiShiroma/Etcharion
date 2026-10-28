# etcharion-ipc2581

Чтение и запись IPC-2581 (XML).

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Пространства имён XML не теряются. Стек и компоненты читаются в канонические типы.

## Что тестируется

Корпус соответствия, round-trip тесты.
