# etcharion-app

Точка входа: сборка зависимостей, окно, CLI-режим.

## Разрешённые зависимости

`etcharion-model`, `etcharion-ui`, `etcharion-cli`, `etcharion-i18n`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Единственное место, где разрешён `anyhow`. Паника в рабочем потоке превращается в отчёт.

## Что тестируется

Дымовой тест запуска.
