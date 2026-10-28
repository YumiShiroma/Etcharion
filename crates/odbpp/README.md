# etcharion-odbpp

Чтение и запись ODB++: matrix, features, netlists, attrlist.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Порядок слоёв берётся из matrix, а не из имён файлов.

## Что тестируется

Корпус соответствия, round-trip тесты.
