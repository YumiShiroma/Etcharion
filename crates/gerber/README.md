# etcharion-gerber

Чтение и запись RS-274X/X2/X3, включая макроапертуры и атрибуты объектов.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Парсер не паникует на мусоре и возвращает `Result`. Вывод байт-идентичен Python-оракулу на корпусе.

## Что тестируется

Замороженный legacy-корпус (`cargo xtask legacy`), conformance-кейсы,
round-trip тесты и `cargo-fuzz`.
