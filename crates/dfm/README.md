# etcharion-dfm

Движок правил, профили производства, стримы, waivers, отчёты.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-ops`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Находки неизменяемы. Порядок находок детерминирован и не зависит от обхода хеш-таблиц.

## Что тестируется

Корпус соответствия: отчёт совпадает с Python-эталоном.
