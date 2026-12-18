# Тесты KRYPTOS

Всего: **23 теста** — 13 обычных (unit) и 10 с мок-объектами (test doubles).

Запуск:

```bash
cargo test --workspace          # все 23 теста
cargo test -p kryptos-net       # 4 теста кодека
cargo test -p kryptos-ui        # 19 тестов UI-логики (9 unit + 10 mock)
```

## Где лежат тесты

| Файл | Что тестируется | Тесты |
|---|---|---|
| `crates/net/src/lib.rs` (мод `tests`) | Кодек `ChatCodec` — сериализация/десериализация сообщений LAN-канала | 4 unit |
| `crates/ui/src/lib.rs` (мод `tests`) | Форматирование времени, разбор hex-цветов, рендеринг Markdown в сообщениях, SQLite-хранилище доверия, обработка сетевых событий, решения approve/block, отправка по LAN | 9 unit + 10 mock |

## Мок-объекты

Для мок-тестов в `crates/ui/src/lib.rs` заведены три тестовых двойника, реализующих те же трейты, что и боевые зависимости:

| Мок | Заменяемый боевой объект | Трейт | Назначение |
|---|---|---|---|
| `MockTrustedStore` | `SqliteTrustedStore` (SQLite, файл `kryptos_lan.db`) | `TrustedStore` | Хранит флаг доверия в `HashMap` в памяти |
| `MockEventSink` | `ChannelEventSink` (отправка `UiEvent` в UI-поток через `mpsc`) | `EventSink` | Собирает emitted-события в `Vec` для проверки |
| `MockTransport` | `LanChannelTransport` (отправка в libp2p-канал) | `MessageTransport` | Запоминает `(PeerId, text)` вместо реальной отправки |

Благодаря трейтам (`TrustedStore`, `EventSink`, `MessageTransport`) тесты не трогают диск, сеть и UI-цикл — всё проверяется на двойниках.

## Обычные тесты (13)

### `crates/net/src/lib.rs` — кодек LAN-сообщений

1. **`codec_round_trips_ascii_message`** — записывает `ChatMessage` через `write_request`, проверяет, что на проводе ровно байты текста, затем читает обратно через `read_request` и сверяет сообщение. Проверяет сквозную согласованность записи/чтения ASCII-сообщения.
2. **`codec_reads_utf8_text`** — читает из потока UTF-8-текст с кириллицей и эмодзи («привет 👋») и убеждается, что декодирование не теряет символы.
3. **`codec_read_request_replaces_invalid_utf8`** — подаёт на вход невалидные байты (`0xFF 0xFE`): кодек не падает, а заменяет битые последовательности на `\u{FFFD}` и сохраняет валидный хвост «ok».
4. **`codec_write_response_closes_stream_without_data`** — `write_response`/`read_response` завершают поток пустыми данными: ответ-подтверждение не содержит тела, но закрывает канал корректно.

### `crates/ui/src/lib.rs` — утилиты и хранилище

5. **`parse_hex_parses_valid_colors`** — разбор hex-цвета: с решёткой и пробелами (`" #03D26F "`) и без решётки (`"000000"`); проверяется соответствие RGB-компонент.
6. **`parse_hex_rejects_malformed_colors`** — некорректный ввод (пустая строка, длина ≠ 6, не-hex символ `G`) даёт `None`, без паники.
7. **`format_message_time_today_uses_hours_minutes`** — если сообщение и «сейчас» в один день, время форматируется как `HH:MM` (например, `10:30`).
8. **`format_message_time_other_day_includes_date`** — если дни разные, добавляется дата: `DD.MM HH:MM` (например, `16.12 09:05`).
9. **`format_message_time_use_timestamp_returns_unix`** — при включённом режиме timestamp возвращается unix-время сообщения вместо человекочитаемой строки.
10. **`sqlite_trusted_store_persists_and_reads_trust`** — SQLite-хранилище доверия (in-memory): по умолчанию пир недоверен, `set_trusted(true)` делает его доверенным, повторный вызов с `false` снимает доверие. Проверяет SQL-логику `is_trusted`/`set_trusted`.
11. **`styled_message_text_parses_supported_markdown`** — supported-разметка (`**bold**`, `*курсив*`) парсится `StyledText::from_markdown` и совпадает с эталоном.
12. **`styled_message_text_falls_back_to_plain_text_for_unsupported_markdown`** — неподдерживаемый синтаксис (заголовок `# ...`) не паникует, а рендерится как обычный текст (`from_plain_text`).
13. **`make_message_fills_styled_and_plain_text`** — `make_message` заполняет и plain-поле `text`, и `styled`-поле сообщения; проверяются `outgoing` и содержимое styled-текста.

## Тесты с мок-объектами (10)

### Обработка сетевых событий — `handle_net_event` (мок-хранилище + мок-приёмник)

11. **`handle_discovered_peer_adds_network_and_emits_change`** — событие `PeerDiscovered` добавляет в список LAN-сетей запись с `peer_id`, ssid вида `Peer-xxxxxxxx`, адресом и флагом доверия из `MockTrustedStore` (false), а в `MockEventSink` отправляется `UiEvent::LanChanged`.
12. **`handle_discovered_peer_uses_trusted_flag_from_store`** — если `MockTrustedStore` помечает пира как доверенный, новая запись в списке сразу получает `trusted = true` (подтягивание доверия при обнаружении).
13. **`handle_discovered_peer_does_not_duplicate_existing`** — повторное событие о том же пире не создаёт дубль записи в списке.
14. **`handle_expired_peer_removes_network_and_emits_change`** — событие `PeerExpired` удаляет пир из списка LAN-сетей и отправляет `UiEvent::LanChanged`.
15. **`handle_message_received_forwards_event`** — событие `MessageReceived` не меняет список сетей, а пробрасывает в `MockEventSink` `UiEvent::MessageReceived` с исходными `from` и `text`.

### Решения approve/block — `apply_network_decision` (мок-хранилище)

16. **`apply_approve_decision_marks_trusted_and_persists`** — «одобрить» сеть: запись помечается `trusted = true`, а в `MockTrustedStore` сохраняется `set_trusted(peer, true)`; функция возвращает `true`.
17. **`apply_block_decision_removes_network_and_persists_untrusted`** — «заблокировать» сеть: запись удаляется из списка, в хранилище сохраняется `set_trusted(peer, false)`; остальные записи не затрагиваются.
18. **`apply_decision_ignores_out_of_range_index`** — некорректный индекс (`-1`, `5` при длине списка 1) не изменяет список и не обращается к хранилищу; возвращается `false`.

### Отправка по LAN — `dispatch_lan_message` (мок-транспорт)

19. **`dispatch_lan_message_sends_to_mock_transport_for_valid_peer_id`** — при валидном `PeerId` сообщение парсится и передаётся в `MockTransport` ровно один раз с тем же `PeerId` и текстом; возвращается `true`.
20. **`dispatch_lan_message_skips_invalid_or_empty_peer_id`** — пустой `peer_id` и невалидная строка (`"not-a-peer-id"`) не приводят к отправке; в `MockTransport` ничего не попадает; возвращается `false`.