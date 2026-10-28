# etcharion-excellon

Чтение и запись Excellon: сверление, слоты, фрезеровка.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Инструменты канонизируются по диаметру. Парсер не паникует на мусоре.

## Что тестируется

Корпус соответствия, `cargo-fuzz`, round-trip тесты.
