use crate::{api, components::PokedexPage, types::Store};
use dioxus::prelude::*;
use serde_json::{Value, json};

fn price(cents: i64) -> String {
    format!("R$ {},{:02}", cents / 100, cents % 100)
}

#[derive(Clone, Copy, PartialEq)]
enum StoreView {
    Cards,
    Games,
    GameDetail,
}

#[component]
pub fn Buy(#[props(default)] card: Option<String>) -> Element {
    let mut store = use_resource(|| api::get::<Store>("/api/buy"));
    let mut basket = use_signal(Vec::<i64>::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut pending = use_signal(|| (0i64, String::new()));
    let mut tab = use_signal(|| if card.is_some() { "card" } else { "collection" });
    let mut view = use_signal(|| StoreView::Cards);
    use_effect(use_reactive!(|(card)| {
        view.set(StoreView::Cards);
        tab.set(if card.is_some() { "card" } else { "collection" });
        basket.set(Vec::new());
    }));
    let mut submit = move |body: Value| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        spawn(async move {
            match api::post::<Value, _>("/api/buy", &body).await {
                Ok(_) => basket.set(vec![]),
                Err(err) => error.set(err.message),
            }
            pending.set((0, String::new()));
            store.restart();
            busy.set(false);
        });
    };
    let snapshot = store.read().clone();
    rsx! {
        document::Title{"Loja · Ziken"}
        PokedexPage{title:"Loja".to_string(),kicker:"Cartas e jogos".to_string(),
            div { class: "zk-switch", role: "group", aria_label: "Seções da loja",
                button { aria_pressed: view() == StoreView::Cards,
                    onclick: move |_| view.set(StoreView::Cards), "Cartas" }
                button { aria_pressed: view() != StoreView::Cards,
                    onclick: move |_| view.set(StoreView::Games), "Jogos" }
            }
            if view() != StoreView::Cards {
                section { class: "zk-game-layout", aria_label: "Jogos físicos",
                    div { class: "zk-game-media",
                        span { "Imagem indisponível" }
                    }
                    article { class: "zk-board",
                        small { "JOGOS FÍSICOS" }
                        h2 { if view() == StoreView::GameDetail { "Detalhe do jogo" } else { "Jogos indisponíveis" } }
                        if view() == StoreView::GameDetail {
                            dl { class: "zk-game-specs",
                                div { dt { "Plataforma" } dd { "Sem informação" } }
                                div { dt { "Formato" } dd { "Sem informação" } }
                                div { dt { "Condição" } dd { "Sem informação" } }
                                div { dt { "Disponibilidade" } dd { "Indisponível" } }
                            }
                            p { "A reserva de jogos está indisponível." }
                            button { class: "dex-btn", onclick: move |_| view.set(StoreView::Games), "Voltar aos jogos" }
                        } else {
                            p { "Nenhum jogo está disponível para reserva." }
                            button { class: "dex-btn", onclick: move |_| view.set(StoreView::GameDetail), "Ver detalhes" }
                        }
                    }
                }
            } else {
            if !error().is_empty(){p{role:"alert","{error()}"}}
            match snapshot{
                None=>rsx!{"Carregando loja…"},
                Some(Err(e))=>rsx!{p{role:"alert","{e.message}"}},
                Some(Ok(data))=>{
                    let selected=basket();
                    let total:i64=data.stock.iter().filter(|l|selected.contains(&l.id)).map(|l|i64::from(l.cents)).sum();
                    let reserved=data.orders.iter().any(|o|o.mine&&o.status=="reserved");
                    let in_section = |lot: &crate::types::BuyLot| match card.as_ref().filter(|_| tab() == "card") {
                        Some(id) => lot.contents.contains(id),
                        None => lot.kind == tab(),
                    };
                    rsx!{
                        p{class:"dex-section-sub","Reserve aqui. O vendedor combina o pagamento e o envio pelo e-mail da conta."}
                        if let Some(id) = &card {
                            p { Link { to: format!("/cartas/{}", urlencoding::encode(id)), class: "dex-link", "Voltar à carta" } }
                        }
                        if data.admin{
                            AddLot {busy:busy(),onsave:submit}
                        }
                        for order in data.orders{
                            article{key:"{order.id}",class:"zk-board",
                                small{"PEDIDO #{order.id} · " match order.status.as_str(){"reserved"=>"Reservado","cancelled"=>"Cancelado",_=>"Enviado"}}
                                h2{"{order.title} · {price(order.amount)}"}
                                if let Some(email)=order.email {p{"{email}"}}
                                if order.mine && order.sealed && order.status!="cancelled" && order.cards.len()<(order.quantity as usize){
                                    button{class:"dex-btn dex-btn-a",disabled:busy(),onclick:{let shown=order.cards.len();move |_|submit(json!({"action":"open","id":order.id,"shown":shown}))},
                                        "Revelar carta {order.cards.len()+1} de {order.quantity}"}
                                }
                                div{class:"zk-lineup",for card in order.cards.iter().rev(){
                                    Link{to:format!("/cartas/{}",card.id),
                                        if let Some(url)=&card.image{img{src:"{url}",alt:"{card.name}",loading:"lazy"}}
                                        "{card.name}" small{"{card.id}"}
                                    }
                                }}
                                if data.admin && order.status=="reserved"{
                                    div{class:"zk-switch",
                                        if pending().0==order.id{
                                            button{disabled:busy(),onclick:move |_|submit(json!({"action":pending().1,"id":order.id})),
                                                if pending().1=="ship"{"Confirmar envio físico"}else{"Confirmar cancelamento"}}
                                            button{onclick:move |_|pending.set((0,String::new())),"Voltar"}
                                        }else{
                                            button{onclick:move |_|pending.set((order.id,"ship".into())),"Marcar enviado"}
                                            button{onclick:move |_|pending.set((order.id,"cancel".into())),"Cancelar pedido"}
                                        }
                                    }
                                }
                            }
                        }
                        div{class:"zk-switch",
                            if card.is_some() {
                                button { aria_pressed: tab()=="card", onclick: move |_| { tab.set("card"); basket.set(vec![]); }, "Com esta carta" }
                            }
                            for (key,label) in [("collection","Coleções"),("custom","Monte o pacote"),("pack","Abrir pacotes")]{
                                button{aria_pressed:tab()==key,onclick:move |_|{tab.set(key);basket.set(vec![]);},"{label}"}
                            }
                        }
                        if tab()=="pack"{p{"Conteúdo físico definido antes da reserva. Revele as cartas uma a uma."}}
                        if !data.stock.iter().any(in_section){
                            div{class:"zk-board",h2{"Sem estoque nesta seção"}p{"As unidades disponíveis aparecerão aqui."}}
                        }
                        div{class:"zk-products",
                            for lot in data.stock.into_iter().filter(in_section){
                                article{key:"{lot.id}",class:"zk-product",
                                    if let Some(url)=&lot.image{img{src:"{url}",alt:"{lot.title}",loading:"lazy"}}
                                    else{div{class:"zk-pack","ZKN" small{"{lot.quantity} CARTAS"}}}
                                    h3{"{lot.title}"} small{"{lot.quantity} un. · {price(i64::from(lot.cents))}"}
                                    if !lot.contents.is_empty() {
                                        details {summary {"Ver cartas"}
                                            for id in &lot.contents {
                                                div {Link { class:"dex-link", to:format!("/cartas/{}",urlencoding::encode(id)), "{id}" }}
                                            }
                                        }
                                    }
                                    if data.admin {
                                        button{class:"dex-btn",disabled:busy(),onclick:move |_|submit(json!({"action":"withdraw","id":lot.id})),"Retirar da vitrine"}
                                    }
                                    if !reserved{
                                        button{class:"dex-btn",aria_pressed:selected.contains(&lot.id),disabled:busy(),onclick:move |_|{
                                            let mut chosen=basket();
                                            if chosen.contains(&lot.id){chosen.retain(|n|*n!=lot.id);}
                                            else if tab()=="custom"{if chosen.len()<30{chosen.push(lot.id);}}
                                            else{chosen=vec![lot.id];}
                                            basket.set(chosen);
                                        },if selected.contains(&lot.id){"Remover"}else{"Selecionar"}}
                                    }
                                }
                            }
                        }
                        if !selected.is_empty() && !reserved{
                            div{class:"zk-board",
                                h3{"Total dos produtos · {price(total)}"}
                                if data.signed_in{
                                    button{class:"dex-btn dex-btn-a",disabled:busy()||total==0,onclick:move |_|submit(json!({"action":"reserve","lots":basket(),"amount":total})),"Confirmar pedido e reservar"}
                                }else{Link{to:"/login",class:"dex-btn","Entrar para reservar"}}
                            }
                        }
                    }
                }
            }
            }
        }
    }
}

#[component]
fn AddLot(busy: bool, onsave: EventHandler<Value>) -> Element {
    let mut title = use_signal(String::new);
    let mut kind = use_signal(|| "collection".to_owned());
    let mut cents = use_signal(String::new);
    let mut cards = use_signal(String::new);
    rsx! {
        details{class:"zk-meta",summary{"Cadastrar unidade física"}
            form{class:"zk-board",onsubmit:move |e|{
                e.prevent_default();
                let codes=cards().split_whitespace().map(str::to_owned).collect::<Vec<_>>();
                onsave.call(json!({"action":"list","title":title(),"kind":kind(),"cents":cents().parse::<i32>().ok(),"cards":codes}));
                cards.set(String::new());
            },
                label{"Produto" input{class:"dex-input",required:true,maxlength:100,value:"{title()}",oninput:move |e|title.set(e.value())}}
                label{"Tipo" select{class:"dex-input",value:"{kind()}",onchange:move |e|kind.set(e.value()),
                    option{value:"collection","Coleção"}option{value:"custom","Carta avulsa para pacote personalizado"}option{value:"pack","Pacote para abrir"}
                }}
                label{"Preço em centavos de real" input{class:"dex-input",r#type:"number",min:1,required:true,value:"{cents()}",oninput:move |e|cents.set(e.value())}}
                label{"Códigos do catálogo, separados por espaço, na ordem de abertura"
                    textarea{class:"dex-input",required:true,placeholder:"Exemplo: base1-4",value:"{cards()}",oninput:move |e|cards.set(e.value())}
                }
                button{class:"dex-btn",disabled:busy,r#type:"submit","Publicar uma unidade"}
            }
        }
    }
}
