## rustroom

Terminal-based mini social network in Rust: WebSocket chat with rooms, DMs and `@mentions`.

[English](#english) | [Русский](#русский)

---

## English

A small console chat written to learn async Rust (Tokio + tokio-tungstenite).
One process is the server, the rest are clients connected over WebSocket.
Everything lives in the terminal — no browser, no UI framework.

### Features

- General chat broadcasted to everyone in the same room
- Rooms via `/join <name>` — each room has its own message stream
- Direct messages via `/dm <user> <text>`
- `@mention` notifications when your nickname appears in someone's message
- Last 20 messages of a room are replayed when you join it
- Live join/leave notifications and online user list

### Stack

- `tokio` — async runtime
- `tokio-tungstenite` — WebSocket on top of Tokio
- `serde` + `serde_json` — wire protocol
- `crossterm` — terminal colors

### Requirements

- Rust 1.85+ (edition 2024)
- Windows / Linux / macOS

### Build

```
cargo build
```

### Run

Open three terminals in the project root.

Terminal 1 (server):

```
cargo run --bin server
```

Terminals 2, 3, ... (one per client):

```
cargo run --bin client
```

The client will ask for a nickname and drop you into the `general` room.
The server listens on `127.0.0.1:9001` — change `SERVER_URL` in `src/bin/client.rs`
and the `bind()` address in `src/bin/server.rs` if you need a different port.

### Client commands

- plain text — send a message to the current room
- `/join <room>` — switch room (created on the fly if it didn't exist)
- `/dm <user> <text>` — direct message
- `@username` inside any message — pings that user

### Test it manually

1. Start server in one terminal, two clients in two others
2. Send a normal message from client A — client B should see it in cyan
3. From client A: `/dm <name_of_B> hello` — client B sees the DM in magenta
4. From client A: `мяу @<name_of_B>` — client B gets a yellow mention line plus the regular message
5. From client B: `/join rust` — B is now in another room and won't see A's messages until A also joins
6. Send a few lines in `rust`, reconnect a new client and `/join rust` — it should receive the recent history

### Project layout

```
src/
  lib.rs          shared message protocol (ClientMsg / ServerMsg enums)
  bin/
    server.rs     server: shared state, broadcast, rooms, history
    client.rs     client: stdin loop + WebSocket reader + colored output
```

---

## Русский

Маленький консольный чат, написанный чтобы поучить асинхронный Rust (Tokio + tokio-tungstenite).
Один процесс — сервер, остальные — клиенты по WebSocket.
Всё в терминале, никакого браузера и UI-фреймворков.

### Возможности

- Общий чат внутри комнаты
- Комнаты через `/join <name>` — у каждой свой поток сообщений
- Личные сообщения через `/dm <ник> <текст>`
- Уведомления при `@упоминании` твоего ника
- При входе в комнату — последние 20 сообщений истории
- Уведомления о входе/выходе и онлайн-список

### Стек

- `tokio` — асинхронный рантайм
- `tokio-tungstenite` — WebSocket поверх Tokio
- `serde` + `serde_json` — протокол сообщений
- `crossterm` — цвета в терминале

### Что нужно

- Rust 1.85+ (edition 2024)
- Windows / Linux / macOS

### Сборка

```
cargo build
```

### Запуск

Открой три терминала в корне проекта.

Терминал 1 (сервер):

```
cargo run --bin server
```

Терминалы 2, 3, ... (по одному на клиент):

```
cargo run --bin client
```

После запуска клиент спросит имя и закинет в комнату `general`.
Сервер слушает `127.0.0.1:9001` — если нужен другой порт, поменяй
`SERVER_URL` в `src/bin/client.rs` и адрес в `bind()` в `src/bin/server.rs`.

### Команды клиента

- обычный текст — отправить сообщение в текущую комнату
- `/join <room>` — перейти в комнату (создаётся если не существовала)
- `/dm <ник> <текст>` — личное сообщение
- `@ник` внутри сообщения — пинг пользователю

### Как потыкать руками

1. Запусти сервер в одном терминале, два клиента в двух других
2. Отправь обычное сообщение с клиента A — на B придёт голубым
3. С клиента A: `/dm <имя_B> привет` — на B придёт фиолетовая DM
4. С клиента A: `мяу @<имя_B>` — на B придёт жёлтая строка упоминания плюс обычное сообщение
5. С клиента B: `/join rust` — B теперь в другой комнате и не видит сообщений A пока A не зайдёт туда же
6. Напиши несколько строк в `rust`, переподключи нового клиента и сделай `/join rust` — он получит последнюю историю

### Структура проекта

```
src/
  lib.rs          общий протокол (enum ClientMsg / ServerMsg)
  bin/
    server.rs     сервер: общее состояние, broadcast, комнаты, история
    client.rs     клиент: цикл ввода + чтение WebSocket + цветной вывод
```
