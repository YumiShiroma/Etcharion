# etcharion-ipc2581

Чтение и запись IPC-2581 (XML).

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Пространства имён XML не теряются. Стек, компоненты, `PinRef`, inline-формы
и пользовательские примитивы (`DictionaryUser`/`EntryUser`) читаются в
канонические типы; полые фигуры сохраняют полосу между контурами.

## Что тестируется

Корпус соответствия, round-trip тесты, user-примитивы, inline-формы и
привязка выводов по `PinRef`.
