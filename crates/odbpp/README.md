# etcharion-odbpp

Чтение и запись ODB++: matrix, features, netlists, attrlist.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Порядок слоёв берётся из matrix, а не из имён файлов.
Текст читается как UTF-8, невалидные байты декодируются как Windows-1251:
локальная кодировка Altium не должна скрывать компоненты, цепи и имена.

## Что тестируется

Корпус соответствия, round-trip тесты.
