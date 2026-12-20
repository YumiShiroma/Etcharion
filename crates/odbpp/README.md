# etcharion-odbpp

Чтение и запись ODB++: matrix, features, netlists, attrlist.

## Разрешённые зависимости

`etcharion-model`, `etcharion-geom`; внешние `encoding_rs`, `chardetng`,
`zip`, `flate2` и `tar` для чтения файлов в любой кодировке и распаковки
ZIP/`.tgz`.

Полная таблица рёбер — в `AGENTS.md` и `docs/architecture.md`. Проверяется
`cargo xtask check-arch`.

## Инварианты

Порядок слоёв берётся из matrix, а не из имён файлов.
Текст читается как UTF-8, UTF-16/32 по BOM или эвристике, иначе определяется
`chardetng` и декодируется через `encoding_rs`: локальная кодировка экспортёра
не должна скрывать компоненты, цепи, имена и профиль платы.
Если matrix не содержит контура, `steps/<step>/profile` читается как слой
`Profile` типа Border; явный контур из matrix остаётся главным.

## Что тестируется

Корпус соответствия, round-trip тесты.
