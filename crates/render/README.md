# etcharion-render

Рендер на wgpu: пайплайны, тайлы, LOD, глифовый атлас, выбор адаптера.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`, `etcharion-columnar`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Кадр не аллоцирует. Выбор GPU явный и логируется. Падение контекста не убивает окно.

## Что тестируется

Замеры FPS на 1M объектов, тест выбора адаптера.
