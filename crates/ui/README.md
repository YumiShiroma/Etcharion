# etcharion-ui

Интерфейс на egui: доки, диалоги, инструменты, лента команд.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`, `etcharion-ops`, `etcharion-dfm`, `etcharion-netlist`, `etcharion-diff`, `etcharion-project`, `etcharion-render`, `etcharion-i18n`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Ни одной строки интерфейса в коде — только ключи локализации. UI-поток не блокируется.

## Что тестируется

`egui_kittest` на сценарии, скриншот-снапшоты.
