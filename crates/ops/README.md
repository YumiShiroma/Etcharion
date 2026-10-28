# etcharion-ops

Операции над моделью: команды правок, булевы, панелизация, трафареты, теардропы.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-gerber`, `etcharion-excellon`, `etcharion-odbpp`, `etcharion-ipc2581`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Каждая команда обратима и восстанавливает модель побитово. Одна команда — один шаг undo.

## Что тестируется

Корпус соответствия на геометрии, тесты обратной применимости.
