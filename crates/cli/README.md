# etcharion-cli

CLI на clap: паритет с Python-версией.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-ops`, `etcharion-dfm`, `etcharion-netlist`, `etcharion-diff`, `etcharion-project`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Каждая команда возвращает машинно-читаемый JSON по `--json`. Коды возврата стабильны.

## Что тестируется

Корпус соответствия: вывод совпадает с эталоном.
