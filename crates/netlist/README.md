# etcharion-netlist

Извлечение связности, сравнение с IPC-D-356, тест-точки.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-ops`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Union-find по меди и сверлам; результат не зависит от порядка обхода.

## Что тестируется

Корпус соответствия, сравнение с эталонным нет-листом.
