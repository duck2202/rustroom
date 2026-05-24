use std::collections::HashMap;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use rustroom::{ChatLine, ClientMsg, ServerMsg};

// сколько последних сообщений храним в каждой комнате
const HISTORY_LIMIT: usize = 20;

// что мы знаем про каждого игрока
struct Player {
    room: String,
    // через этот канал отправляем игроку исходящие сообщения
    tx: mpsc::UnboundedSender<ServerMsg>,
}

// общее состояние сервера - живёт под Arc<Mutex<...>>
struct State {
    // ключ - имя игрока
    players: HashMap<String, Player>,
    // ключ - имя комнаты, значение - история
    rooms: HashMap<String, Vec<ChatLine>>,
}

type Shared = Arc<Mutex<State>>;

#[tokio::main]
async fn main() {
    let state: Shared = Arc::new(Mutex::new(State {
        players: HashMap::new(),
        rooms: HashMap::new(),
    }));

    let addr = "127.0.0.1:9001";
    let listener = TcpListener::bind(addr).await.expect("не смог занять порт");
    println!("сервер запущен на {addr}");

    loop {
        let (stream, who) = listener.accept().await.unwrap();
        println!("подключение от {who}");
        let st = state.clone();
        // каждое подключение - в свой таск, иначе сервер встанет
        tokio::spawn(async move {
            handle(stream, st).await;
        });
    }
}

async fn handle(stream: TcpStream, state: Shared) {
    // апгрейдим tcp до websocket
    let ws = match accept_async(stream).await {
        Ok(ws) => ws,
        Err(e) => {
            println!("handshake провалился: {e}");
            return;
        }
    };

    // делим на чтение и запись чтобы можно было использовать в разных тасках
    let (mut sink, mut reader) = ws.split();

    // канал по которому всё что нужно отправить клиенту -> уйдёт в sink
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMsg>();

    // ждём логин - первое сообщение должно быть Login, иначе закрываем
    let name = loop {
        match reader.next().await {
            Some(Ok(Message::Text(t))) => {
                let parsed: Result<ClientMsg, _> = serde_json::from_str(&t);
                match parsed {
                    Ok(ClientMsg::Login { name }) => {
                        if name.trim().is_empty() {
                            return;
                        }
                        break name;
                    }
                    _ => continue,
                }
            }
            Some(Ok(_)) => continue,
            _ => return,
        }
    };

    // проверка - имя занято?
    {
        let s = state.lock().await;
        if s.players.contains_key(&name) {
            // имя занято - тихо отвалимся (можно было бы выслать ошибку, но и так сойдёт)
            return;
        }
    }

    // регистрируем игрока в комнате general
    let room = "general".to_string();
    {
        let mut s = state.lock().await;
        s.rooms.entry(room.clone()).or_insert_with(Vec::new);
        s.players.insert(
            name.clone(),
            Player {
                room: room.clone(),
                tx: tx.clone(),
            },
        );
    }

    // отправляем новичку историю комнаты
    let history = {
        let s = state.lock().await;
        s.rooms.get(&room).cloned().unwrap_or_default()
    };
    let _ = tx.send(ServerMsg::JoinedRoom {
        room: room.clone(),
        history,
    });

    // всем сообщаем что зашёл новый
    broadcast_all(&state, ServerMsg::UserJoined { name: name.clone() }).await;
    push_userlist(&state).await;

    // таск который тянет сообщения из канала и шлёт в websocket
    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let json = match serde_json::to_string(&msg) {
                Ok(j) => j,
                Err(_) => continue,
            };
            if sink.send(Message::Text(json.into())).await.is_err() {
                break;
            }
        }
    });

    // таск который читает что прислал клиент
    let name_for_recv = name.clone();
    let state_for_recv = state.clone();
    let recv_task = tokio::spawn(async move {
        while let Some(item) = reader.next().await {
            let msg = match item {
                Ok(Message::Text(t)) => t,
                Ok(Message::Close(_)) => break,
                Ok(_) => continue,
                Err(_) => break,
            };
            let parsed: Result<ClientMsg, _> = serde_json::from_str(&msg);
            if let Ok(cm) = parsed {
                process(cm, &name_for_recv, &state_for_recv).await;
            }
        }
    });

    // ждём пока какой-то из тасков не завершится (клиент отвалился)
    tokio::select! {
        _ = send_task => {}
        _ = recv_task => {}
    }

    // зачистка - убираем игрока, оповещаем остальных
    {
        let mut s = state.lock().await;
        s.players.remove(&name);
    }
    broadcast_all(&state, ServerMsg::UserLeft { name: name.clone() }).await;
    push_userlist(&state).await;
    println!("{name} отключился");
}

// разбираем что прислал клиент и обрабатываем
async fn process(msg: ClientMsg, who: &str, state: &Shared) {
    match msg {
        ClientMsg::Chat { text } => {
            // достаём в какой комнате игрок
            let room = {
                let s = state.lock().await;
                match s.players.get(who) {
                    Some(p) => p.room.clone(),
                    None => return,
                }
            };

            // пишем в историю комнаты, режем до лимита
            {
                let mut s = state.lock().await;
                let h = s.rooms.entry(room.clone()).or_insert_with(Vec::new);
                h.push(ChatLine {
                    from: who.to_string(),
                    text: text.clone(),
                });
                if h.len() > HISTORY_LIMIT {
                    let drop_n = h.len() - HISTORY_LIMIT;
                    h.drain(0..drop_n);
                }
            }

            // ищем @упоминания в тексте
            for word in text.split_whitespace() {
                if let Some(target) = word.strip_prefix('@') {
                    // убираем хвост из знаков препинания
                    let target = target.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
                    if target.is_empty() || target == who {
                        continue;
                    }
                    let s = state.lock().await;
                    if let Some(p) = s.players.get(target) {
                        let _ = p.tx.send(ServerMsg::Mention {
                            from: who.to_string(),
                            text: text.clone(),
                        });
                    }
                }
            }

            // рассылаем сообщение всем кто в этой же комнате
            broadcast_room(
                state,
                &room,
                ServerMsg::Chat {
                    from: who.to_string(),
                    text,
                },
            )
            .await;
        }

        ClientMsg::Join { room } => {
            let room = room.trim().to_string();
            if room.is_empty() {
                return;
            }

            // меняем игроку комнату и берём историю новой
            let history = {
                let mut s = state.lock().await;
                if let Some(p) = s.players.get_mut(who) {
                    p.room = room.clone();
                }
                s.rooms.entry(room.clone()).or_insert_with(Vec::new).clone()
            };

            // достаём канал игрока чтобы послать ему историю и подтверждение
            let tx = {
                let s = state.lock().await;
                s.players.get(who).map(|p| p.tx.clone())
            };
            if let Some(tx) = tx {
                let _ = tx.send(ServerMsg::JoinedRoom { room, history });
            }
        }

        ClientMsg::Dm { to, text } => {
            let s = state.lock().await;
            if let Some(p) = s.players.get(&to) {
                let _ = p.tx.send(ServerMsg::Dm {
                    from: who.to_string(),
                    text,
                });
            } else {
                // получателя нет онлайн - скажем отправителю
                if let Some(me) = s.players.get(who) {
                    let _ = me.tx.send(ServerMsg::System {
                        text: format!("пользователь '{to}' не онлайн"),
                    });
                }
            }
        }

        // повторный login игнорим
        ClientMsg::Login { .. } => {}
    }
}

async fn broadcast_room(state: &Shared, room: &str, msg: ServerMsg) {
    let s = state.lock().await;
    for p in s.players.values() {
        if p.room == room {
            let _ = p.tx.send(msg.clone());
        }
    }
}

async fn broadcast_all(state: &Shared, msg: ServerMsg) {
    let s = state.lock().await;
    for p in s.players.values() {
        let _ = p.tx.send(msg.clone());
    }
}

async fn push_userlist(state: &Shared) {
    let s = state.lock().await;
    let mut users: Vec<String> = s.players.keys().cloned().collect();
    users.sort();
    for p in s.players.values() {
        let _ = p.tx.send(ServerMsg::UserList {
            users: users.clone(),
        });
    }
}
