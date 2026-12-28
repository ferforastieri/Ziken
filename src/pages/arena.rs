use crate::{api, components::PokedexPage, types::TeamsIndexData};
use dioxus::prelude::*;
use serde_json::{Value, json};
#[component]
pub fn Arena() -> Element {
    let teams = use_resource(|| api::get::<TeamsIndexData>("/api/teams"));
    let mut team = use_signal(|| 0i64);
    let mut code = use_signal(String::new);
    let mut game = use_signal(Value::default);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut play = move |action: &str| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let body = json!({"action":action,"code":code(),"team":team(),"turn":game()["turn"]});
        spawn(async move {
            match api::post::<Value, _>("/api/arena", &body).await {
                Ok(reply) => {
                    code.set(reply["code"].as_str().unwrap_or_default().into());
                    game.set(reply);
                }
                Err(err) => error.set(err.message),
            }
            busy.set(false);
        });
    };
    let data = game();
    let actions = serde_json::from_value::<Vec<(String, String)>>(data["actions"].clone()).unwrap_or_default();
    rsx! {
        document::Title {"Arena · Ziken"}
        PokedexPage {title:"Batalha".to_string(),kicker:"ARENA ZIKEN · DOIS JOGADORES".to_string(),
            div {class:"zk-board",
                if data.is_null(){
                    match teams.read().clone(){
                        None=>rsx!{"Carregando times…"},
                        Some(Err(err))=>rsx!{p{"{err.message}"}Link{to:"/login",class:"dex-btn","Entrar"}},
                        Some(Ok(list))=>rsx!{
                            if !list.teams.is_empty(){
                                label { "Seu time"
                                    select {class:"dex-input",value:"{team()}",onchange:move |e|team.set(e.value().parse().unwrap_or_default()),
                                        option{value:"0","Escolha um time"}
                                        for entry in list.teams {option{value:"{entry.id}","{entry.name} · {entry.format}"}}
                                    }
                                }
                                button{class:"dex-btn dex-btn-a",disabled:busy()||team()==0,onclick:move |_|play("create"),"Criar sala"}
                                label {"Convite" input{class:"dex-input",maxlength:12,placeholder:"Código da sala",value:"{code()}",oninput:move |e|code.set(e.value())}}
                                div { class:"zk-switch",
                                    button{disabled:busy()||team()==0||code().trim().is_empty(),onclick:move |_|play("join"),"Entrar na sala"}
                                    button{disabled:busy()||code().trim().is_empty(),onclick:move |_|play("read"),"Retomar partida"}
                                }
                            }
                            Link {to:"/times/novo",class:"dex-btn","Montar time"}
                        }
                    }
                }else{
                    h2{"Sala {code()} · turno {data[\"turn\"]}"} p{"Você é o lado {data[\"side\"]}"}
                    div{class:"zk-duel",
                        for (i,side) in data["sides"].as_array().into_iter().flatten().enumerate(){
                            section{h3{if data["side"]==i+1 {"Você"} else {"Adversário"}}
                                for (n,hp) in side["hp"].as_array().into_iter().flatten().enumerate(){
                                    div{class:"zk-hp", style:"min-width:0;overflow-wrap:anywhere",
                                        span{
                                            if side["active"]==n{"▶ "}
                                            if let Some(name)=side["names"][n].as_str() {"{name}"}else{"Reserva {n+1}"}
                                            " · {hp}%"
                                        }
                                        progress{aria_label:"Vida da posição {n+1}",value:"{hp}",max:"100"}
                                    }
                                }
                            }
                        }
                    }
                    if let Some(result)=data["outcome"].as_str(){
                        h3{"{result}"} button{class:"dex-btn",onclick:move |_|{game.set(Value::Null);code.set(String::new())},"Nova partida"}
                    }else{
                        if actions.is_empty() && !busy(){Watch {game,error}}
                        if data["ready"]==false {p{"Compartilhe o código da sala com seu adversário."}}else if actions.is_empty(){p{"Aguardando a jogada do outro lado…"}}
                        div{class:"zk-switch",
                            for (action,label) in actions{button{disabled:busy(),onclick:move |_|play(&action),"{label}"}}
                        }
                        div{class:"zk-switch",
                            button{disabled:busy(),onclick:move |_|play("read"),"Atualizar"}
                            button{disabled:busy(),onclick:move |_|play("quit"),"Desistir"}
                        }
                    }
                    for line in data["log"].as_array().into_iter().flatten().filter_map(Value::as_str){small{"{line}"}}
                }
                if !error().is_empty(){p{role:"alert","{error()}"}}
                details {summary {"Regras da arena"}
                    p{"Cada posição começa com 100 pontos. Trocas e defesa vêm antes dos ataques simultâneos. Defesa não pode ser repetida. Impacto sempre causa 22 de dano antes da defesa. Os outros ataques usam o dano médio do calculador do Ziken. Só aparecem golpes suportados."}
                    p{"Esgote o time rival ou termine 60 turnos com mais pontos. Salas expiram após 24 horas sem jogadas."}
                }
            }
        }
    }
}

#[component]
fn Watch(mut game: Signal<Value>, mut error: Signal<String>) -> Element {
    use_future(move || async move {
        let current = game();
        let body = json!({"action":"watch","code":current["code"]});
        // Stop after a minute of inactivity. A manual refresh starts a new window.
        for _ in 0..15 {
            let next = api::post::<Value, _>("/api/arena", &body).await;
            if game() != current {
                return;
            }
            match next {
                Ok(row) if row == current => continue,
                Ok(row) => game.set(row),
                Err(err) => error.set(err.message),
            }
            return;
        }
        if game() == current {
            error.set("Atualização automática pausada. Toque em Atualizar para retomar.".into());
        }
    });
    rsx! {}
}
