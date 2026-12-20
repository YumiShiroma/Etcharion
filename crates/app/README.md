# etcharion-app

Точка входа: сборка зависимостей, окно, CLI-режим.

## Разрешённые зависимости

Все продуктовые крейты: `etcharion-model`, `geom`, `gerber`, `excellon`,
`odbpp`, `ipc2581`, `dxf`, `ops`, `dfm`, `netlist`, `diff`, `project`,
`render`, `ui`, `i18n`.

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Единственное место, где разрешён `anyhow`. Паника в рабочем потоке превращается в отчёт.

## Что тестируется

CLI-команды и их JSON-отчёты, загрузка форматов, дымовой тест запуска.
