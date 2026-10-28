# etcharion-diff

Сравнение ревизий платы и нет-листов.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-ops`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Отчёт детерминирован: записи сортируются по ключу, а не по порядку входа.

## Что тестируется

`insta`-снапшоты отчётов.
