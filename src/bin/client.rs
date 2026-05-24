use std::io::{BufRead, Write};

use crossterm::style::Stylize;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use rustroom::{ClientMsg, ServerMsg};

const SERVER_URL: &str = "ws://127.0.0.1:9001";

#[tokio::main]
async fn main() {
    // спрашиваем имя в стандартном консольном режиме
    print!("введи имя: ");
    std::io::stdout().flush().unwrap();
    let mut name = String::new();
    std::io::stdin().read_line(&mut name).unwrap();
    let name = name.trim().to_string();
    if name.is_empty() {
        println!("пустое имя нельзя");
        return;
    }

    // подключаемся к серверу
    let (ws, _) = match connect_async(SERVER_URL).await {
        Ok(v) => v,
        Err(e) => {
            println!("не получилось подключиться: {e}");
            return;
        }
    };
    println!("{}", "подключено, набирай сообщения. команды: /join <room>, /dm <ник> <текст>".dark_grey());

    let (mut sink, mut reader) = ws.split();

    // шлём логин
    let login = ClientMsg::Login { name: name.clone() };
    let json = serde_json::to_string(&login).unwrap();
    sink.send(Message::Text(json.into())).await.unwrap();

    // канал из ввода клавиатуры -> в websocket
    let (tx, mut rx) = mpsc::unbounded_channel::<ClientMsg>();

    // таск который слушает сервер и печатает
    let recv_task = tokio::spawn(async move {
        while let Some(item) = reader.next().await {
            let text = match item {
                Ok(Message::Text(t)) => t,
                Ok(Message::Close(_)) => break,
                Ok(_) => continue,
                Err(_) => break,
            };
            let msg: ServerMsg = match serde_json::from_str(&text) {
                Ok(m) => m,
                Err(_) => continue,
            };
            show(msg);
        }
    });

    // таск который шлёт в websocket то что положили в канал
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

    // блокирующее чтение stdin нельзя крутить прямо в async,
    // поэтому уносим в отдельный поток через spawn_blocking
    let tx_for_input = tx.clone();
    let input_task = tokio::task::spawn_blocking(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            if line.trim().is_empty() {
                continue;
            }
            match parse(&line) {
                Some(msg) => {
                    if tx_for_input.send(msg).is_err() {
                        break;
                    }
                }
                None => {
                    println!("{}", "не понял команду".red());
                }
            }
        }
    });

    // ждём любую из штук - дальше выходим
    tokio::select! {
        _ = recv_task => {}
        _ = send_task => {}
        _ = input_task => {}
    }
}

// разбираем что ввёл юзер
fn parse(line: &str) -> Option<ClientMsg> {
    if let Some(rest) = line.strip_prefix("/join ") {
        let room = rest.trim().to_string();
        if room.is_empty() {
            return None;
        }
        return Some(ClientMsg::Join { room });
    }

    if let Some(rest) = line.strip_prefix("/dm ") {
        let mut it = rest.splitn(2, ' ');
        let to = it.next()?.trim().to_string();
        let text = it.next()?.trim().to_string();
        if to.is_empty() || text.is_empty() {
            return None;
        }
        return Some(ClientMsg::Dm { to, text });
    }

    // если начинается со слэша но не одна из наших команд - ругаемся
    if line.starts_with('/') {
        return None;
    }

    Some(ClientMsg::Chat {
        text: line.to_string(),
    })
}

// показываем сообщение от сервера в терминал, разными цветами
fn show(msg: ServerMsg) {
    match msg {
        ServerMsg::Chat { from, text } => {
            println!("{}: {}", from.cyan(), text);
        }
        ServerMsg::Dm { from, text } => {
            let line = format!("[DM от {from}] {text}");
            println!("{}", line.magenta());
        }
        ServerMsg::Mention { from, text } => {
            let line = format!("[@упоминание от {from}] {text}");
            println!("{}", line.yellow());
        }
        ServerMsg::JoinedRoom { room, history } => {
            let header = format!("--- ты теперь в комнате [{room}] ---");
            println!("{}", header.green());
            if history.is_empty() {
                println!("{}", "  (история пуста)".dark_grey());
            } else {
                for line in history {
                    println!("  {}: {}", line.from.dark_cyan(), line.text);
                }
            }
            println!("{}", "--- конец истории ---".green());
        }
        ServerMsg::UserJoined { name } => {
            let line = format!(">> {name} вошёл");
            println!("{}", line.dark_green());
        }
        ServerMsg::UserLeft { name } => {
            let line = format!("<< {name} вышел");
            println!("{}", line.dark_red());
        }
        ServerMsg::UserList { users } => {
            let line = format!("онлайн ({}): {}", users.len(), users.join(", "));
            println!("{}", line.dark_grey());
        }
        ServerMsg::System { text } => {
            println!("{}", text.yellow());
        }
    }
}
