// сообщения которые гоняем между клиентом и сервером
// сериализуем через serde_json - значит на проводе обычный json

use serde::{Deserialize, Serialize};

// то что шлёт клиент на сервер
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type")]
pub enum ClientMsg {
    Login { name: String },
    Chat { text: String },
    Join { room: String },
    Dm { to: String, text: String },
}

// то что сервер шлёт обратно клиенту
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type")]
pub enum ServerMsg {
    // обычное сообщение в комнате
    Chat { from: String, text: String },
    // приватка
    Dm { from: String, text: String },
    // @упоминание
    Mention { from: String, text: String },
    // зашёл в комнату - тут же история последних сообщений
    JoinedRoom { room: String, history: Vec<ChatLine> },
    // системка: кто вошёл/вышел
    UserJoined { name: String },
    UserLeft { name: String },
    // список онлайн
    UserList { users: Vec<String> },
    // ошибки или просто текст от сервера
    System { text: String },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ChatLine {
    pub from: String,
    pub text: String,
}
