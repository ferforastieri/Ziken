use dioxus::prelude::*;
use serde_json::json;

use crate::api;
use crate::components::controls::{Button, ButtonKind, Input};
use crate::components::icons::ChevronIcon;
use crate::components::sprite::brand_pixel;
use crate::types::{ChatMessageView, ChatResponse, ChatView, Citation, GuestChatResponse, HomeData};

#[component]
fn LinkedText(text: String) -> Element {
    let tokens: Vec<String> = text.split_inclusive(char::is_whitespace).map(str::to_string).collect();
    rsx! {
        for (index, token) in tokens.iter().enumerate() {
            {
                let trimmed = token.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ')' | ']'));
                let suffix = &token[trimmed.len()..];
                if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
                    rsx! {
                        a { key: "{index}", href: "{trimmed}", target: "_blank", rel: "noreferrer",
                            {trimmed}
                            {suffix}
                        }
                    }
                } else if trimmed.starts_with("/certificado/") {
                    rsx! {
                        Link { key: "{index}", to: trimmed.to_string(), class: "dex-inline-link",
                            {trimmed}
                            {suffix}
                        }
                    }
                } else {
                    rsx! { span { key: "{index}", {token.clone()} } }
                }
            }
        }
    }
}

#[component]
fn MessageText(text: String) -> Element {
    rsx! {div{class:"zk-prose",
        for (idx,line) in text.lines().filter(|s|!s.trim().is_empty()).enumerate(){
            if let Some(title)=line.strip_prefix("### ").or_else(||line.strip_prefix("## ")){
                h3{key:"{idx}",{title.replace("**","")}}
            }else if let Some(item)=line.strip_prefix("- ").or_else(||line.strip_prefix("* ")){
                div{class:"zk-point",key:"{idx}",MessageLine{text:item.to_string()}}
            }else{
                MessageLine{key:"{idx}",text:line.to_string()}
            }
        }
    }}
}

#[component]
fn MessageLine(text: String) -> Element {
    let parts: Vec<String> = text
        .split("**")
        .enumerate()
        .map(|(index, part)| {
            if index % 2 == 1 {
                format!("\u{1}{part}\u{1}")
            } else {
                part.to_string()
            }
        })
        .collect();
    rsx! {
        p { class: "dex-message-text",
            for (index, part) in parts.iter().enumerate() {
                if part.starts_with('\u{1}') && part.ends_with('\u{1}') && part.chars().count() >= 2 {
                    strong { key: "{index}", {&part[1..part.len() - 1]} }
                } else {
                    LinkedText { key: "{index}", text: part.clone() }
                }
            }
        }
    }
}

#[component]
fn Citations(citations: Vec<Citation>) -> Element {
    if citations.is_empty() {
        return rsx! {};
    }
    rsx! {
        aside { class: "dex-citations", aria_label: "Fontes da resposta",
            p { class: "dex-citations-title", "MAIS INFORMAÇÕES" }
            ol {
                for (index, citation) in citations.iter().enumerate() {
                    li { key: "{citation.label}-{index}",
                        span { class: "dex-citation-no", aria_hidden: "true",
                            {format!("{:02}", index + 1)}
                        }
                        span { class: "dex-citation-body",
                            if let Some(url) = citation.url.clone() {
                                a { href: "{url}", target: "_blank", rel: "noreferrer", {citation.label.clone()} }
                            } else {
                                span { {citation.label.clone()} }
                            }
                            span { class: "dex-citation-source",
                                {citation.source.clone()}
                                if let Some(retrieved) = citation.retrieved_at.clone() {
                                    " · {retrieved}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn cited_species(citations: &[Citation]) -> Option<String> {
    citations.iter().find_map(|citation| {
        let name = citation.url.as_deref()?.strip_prefix("/pokedex/")?;
        (!name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')).then(|| name.to_string())
    })
}

#[component]
fn SpeciesPanel(name: String) -> Element {
    use crate::format::{stat_label, title_case, type_label};
    let data = use_resource(use_reactive!(|(name)| async move {
        api::get::<crate::types::PokemonDetail>(&format!("/api/resumo/{name}")).await
    }));
    let Some(Ok(mon)) = data.read().clone() else {
        return rsx! {};
    };
    let types = mon
        .types
        .iter()
        .map(|kind| type_label(kind))
        .collect::<Vec<_>>()
        .join("  /  ");
    rsx! {
        Link { class: "species-panel", to: format!("/pokedex/{}", mon.name),
            div {
                small { {format!("Pokédex nacional  /  Nº {:04}", mon.id)} }
                h2 { {title_case(&mon.name)} }
                b { "{types}" }
                div { class: "species-stats",
                    for stat in &mon.stats {
                        div { key: "{stat.name}", class: "dex-stat-row",
                            span { {stat_label(&stat.name)} }
                            span { class: "dex-stat-track", span { class: "dex-stat-bar", style: "width: {stat.value.min(150) * 100 / 150}%" } }
                            b { "{stat.value}" }
                        }
                    }
                }
            }
            img { src: "{mon.image}", alt: "{mon.name}" }
        }
    }
}

#[component]
fn AssistantRow(message: ChatMessageView, is_last: bool) -> Element {
    let citations = message.citations.clone().unwrap_or_default();
    let portrait = brand_pixel(255);
    let species = cited_species(&citations);
    let mut names: Vec<(String, Option<i64>)> = Vec::new();
    let mut cards = Vec::new();
    for item in &citations {
        if let Some(name) = cited_species(std::slice::from_ref(item))
            && !names.iter().any(|(key, _)| key == &name)
        {
            names.push((name, item.pokemon_id));
        }
        if let Some(id) = item.url.as_deref().and_then(|url| url.strip_prefix("/cartas/"))
            && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'.')
            && !cards.contains(&id)
        {
            cards.push(id);
        }
    }
    rsx! {
        article { class: "dex-msg dex-msg-assistant",
            span { class: "dex-portrait", aria_hidden: "true",
                img { src: "{portrait}", alt: "", width: "96", height: "96" }
            }
            div { class: "dex-msg-body",
                p { class: "dex-nameplate",
                    span { "Ziken" }
                    span { class: "dex-nameplate-sub", "ASSISTENTE" }
                }
                div { class: "dex-dialogue",
                    MessageText { text: message.content.clone() }
                    if is_last {
                        if names.len()>1{
                            div {class:"zk-lineup",
                                for (name,id) in names.iter().take(6){
                                    Link {to:format!("/pokedex/{name}"),key:"{name}",
                                        crate::components::PokedexSprite {id:*id,name:name.clone(),class:"zk-mini".to_string()}
                                        {crate::format::title_case(name)}
                                    }
                                }
                                Link { to: format!("/times/novo?pokemon={}", urlencoding::encode(&names.iter().take(6).map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(","))),
                                    class: "dex-btn", "Revisar e montar time"
                                }
                            }
                        }else if let Some(name)=species {SpeciesPanel {name}}
                        if !cards.is_empty(){div {class:"zk-lineup", for id in cards.iter().take(3){AnswerCard{key:"{id}",id:id.to_string()}}}}
                    }
                    Citations { citations:citations.clone() }
                    if is_last {
                        p { class: "dex-dialogue-foot", "Respostas podem conter erros. Confira nas fontes." }
                    }
                }
            }
        }
    }
}

#[component]
fn UserRow(message: ChatMessageView) -> Element {
    rsx! {
        article { class: "dex-msg dex-msg-user",
            div { class: "dex-msg-body",
                p { class: "dex-nameplate dex-nameplate-user",
                    span { "VOCÊ" }
                }
                div { class: "dex-dialogue dex-dialogue-user",
                    MessageText { text: message.content.clone() }
                }
            }
        }
    }
}

#[component]
fn Typing() -> Element {
    let portrait = brand_pixel(256);
    rsx! {
        div { class: "dex-typing",
            span { class: "dex-portrait dex-portrait-small", aria_hidden: "true",
                img { src: "{portrait}", alt: "", width: "96", height: "96" }
            }
            div {
                p { class: "dex-typing-title",
                    "ZIKEN ESTÁ CONSULTANDO"
                    span { class: "dex-typing-dots", aria_hidden: "true",
                        span {}
                        span {}
                        span {}
                    }
                }
                p { class: "dex-typing-sub", "Pokédex, cartas, preços e meta competitivo." }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct FocusCard {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
    pub set_name: String,
    pub price: Option<String>,
}

impl From<&crate::types::Card> for FocusCard {
    fn from(card: &crate::types::Card) -> Self {
        Self {
            id: card.id.clone(),
            name: card.name.clone(),
            image: card.image.clone(),
            set_name: card.set_name.clone(),
            price: crate::format::format_money(card.price_usd, "USD")
                .or_else(|| crate::format::format_money(card.price_eur, "EUR")),
        }
    }
}

#[derive(Clone, Copy)]
pub struct ChatHost {
    pub visible: Signal<bool>,
    pub focus: Signal<Option<FocusCard>>,
    pub reset: Signal<u64>,
}

impl ChatHost {
    pub fn open(&mut self, card: Option<FocusCard>) {
        if let Some(card) = card
            && self.focus.peek().as_ref() != Some(&card)
        {
            self.focus.set(Some(card));
            self.reset += 1;
        }
        self.visible.set(true);
    }

    fn clear(&mut self) {
        self.focus.set(None);
        self.reset += 1;
    }
}

#[component]
pub fn ChatWorkspace(full: bool, requested: Option<i64>) -> Element {
    let mut host = use_context::<ChatHost>();
    let state = crate::components::layout::use_app_state();
    let navigator = use_navigator();
    let mut started = use_signal(|| false);
    let mut selected = use_signal(|| requested);
    let mut refresh = use_signal(|| 0u64);
    let mut recent = use_signal(|| false);
    let mut heading = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let drawer = (host.visible)();
    let visible = full || drawer;
    use_effect(use_reactive!(|(full, requested)| {
        if full {
            host.visible.set(false);
        }
        if let Some(id) = requested {
            selected.set(Some(id));
            host.focus.set(None);
        }
    }));
    use_effect(use_reactive!(|(visible, drawer)| {
        if visible {
            started.set(true);
        }
        if drawer && let Some(node) = heading() {
            spawn(async move {
                let _ = node.set_focus(true).await;
            });
        }
    }));
    let owner = (state.user)().map(|user| user.id);
    use_effect(use_reactive!(|(owner)| {
        let _ = owner;
        host.clear();
    }));

    let conversation = if host.focus.read().is_some() { None } else { selected() };
    let reset = (host.reset)();
    let active = started() || visible;
    if !active {
        return rsx! {};
    }
    let content = if full {
        "impact-chat-room"
    } else if drawer {
        "impact-chat-drawer"
    } else {
        "impact-chat-hidden"
    };
    let reset_chat = move |_| {
        selected.set(None);
        host.clear();
        if full && requested.is_some() {
            navigator.replace(crate::Route::Conversation {});
        }
    };
    let close = move |_| host.visible.set(false);
    let session = rsx! {
        ChatSession {
            key: "{owner:?}-{conversation:?}-{reset}",
            conversation,
            authenticated: (state.authenticated)(),
            updated: move |_| refresh += 1,
        }
    };

    rsx! {
        if full { document::Title { "Conversa · Ziken TVCG" } }
        if !full && drawer {
            button { class: "impact-chat-scrim", aria_label: "Fechar conversa", tabindex: "-1", onclick: close }
        }
        section { id: "impact-chat", class: "{content}", aria_label: "Chat Ziken",
            onkeydown: move |event| {
                if drawer && event.key() == Key::Named(NamedKey::Escape) {
                    host.visible.set(false);
                }
            },
            if !full && drawer {
                header { class: "impact-drawer-head",
                    strong { tabindex: "-1", onmounted: move |event| heading.set(Some(event.data())), "Chat Ziken" }
                    div { class: "dex-inline",
                        button { class: "dex-btn", aria_label: "Nova conversa", onclick: reset_chat, "+" }
                        Link { class: "dex-btn", to: "/conversa", "Tela inteira ↗" }
                        button { class: "dex-btn", aria_label: "Fechar conversa", onclick: close, "×" }
                    }
                }
            }
            div { class: "impact-chat-frame",
                aside { class: "impact-chat-nav", aria_label: "Histórico da conversa",
                    button { class: "os-new-chat", onclick: reset_chat, "Nova conversa +" }
                    nav { aria_label: "Atalhos do chat",
                        for (href, title) in [("/grade", "Grading"), ("/buy", "Loja"), ("/cartas", "Cartas"), ("/pokedex", "Pokédex"), ("/times", "Times"), ("/competitivo", "Competitivo"), ("/noticias", "Notícias")] {
                            Link { key: "{href}", to: href, class: "os-conversation", "{title}" }
                        }
                    }
                    button { class: "impact-history-toggle", aria_expanded: recent(), onclick: move |_| recent.toggle(), "Recentes" }
                    div { class: if recent() { "impact-chat-history is-open" } else { "impact-chat-history" },
                        p { class: "impact-kicker", "Recentes" }
                        ChatHistory { refresh, conversation }
                    }
                    if let Some(user) = (state.user)() {
                        Link { to: "/perfil", class: "impact-chat-account", "{user.name}" }
                    } else {
                        Link { to: "/login", class: "impact-chat-account", "Entrar" }
                    }
                }
                {session}
            }
        }
    }
}

#[component]
fn ChatHistory(refresh: Signal<u64>, conversation: Option<i64>) -> Element {
    let state = crate::components::layout::use_app_state();
    let history = use_resource(move || async move {
        let _ = refresh();
        if (state.authenticated)() {
            Some(api::get::<HomeData>("/api/conversas").await)
        } else {
            None
        }
    });
    match history.read().as_ref() {
        None => rsx! { p { "Carregando histórico…" } },
        Some(None) => rsx! { p { "Entre para guardar suas conversas." } },
        Some(Some(Err(error))) => rsx! { p { role: "alert", "{error.message}" } },
        Some(Some(Ok(data))) => rsx! {
            if data.conversations.is_empty() { p { "Nenhuma conversa ainda." } }
            for item in &data.conversations {
                Link { key: "{item.id}", to: format!("/?conversation={}", item.id), class: "os-conversation",
                    aria_current: (conversation == Some(item.id)).then_some("page"),
                    "{item.title}"
                }
            }
        },
    }
}

#[component]
fn ChatSession(conversation: Option<i64>, authenticated: bool, updated: EventHandler<()>) -> Element {
    let resource = use_resource(use_reactive!(|(conversation, authenticated)| async move {
        if let Some(id) = conversation.filter(|_| authenticated) {
            api::get::<HomeData>(&format!("/api/conversas?conversation={id}"))
                .await
                .map(|data| data.chat)
        } else {
            Ok(None)
        }
    }));
    match resource.read().as_ref() {
        None => rsx! { p { class: "impact-chat-status", "Carregando conversa…" } },
        Some(Err(error)) => rsx! { p { class: "impact-chat-status", role: "alert", "{error.message}" } },
        Some(Ok(chat)) => {
            rsx! { PokedexChat { chat: chat.clone(), authenticated, conversation_id: conversation, updated } }
        }
    }
}

#[component]
fn ChatWelcome() -> Element {
    let state = crate::components::layout::use_app_state();
    let user = (state.user)();
    rsx! {
        div { class: "impact-chat-welcome",
            img { src: asset!("/assets/brand/255-artwork.png"), alt: "", width: "88", height: "88" }
            h1 {
                if let Some(user) = user { "Oi, {user.name}." } else { "Oi, treinador." }
                br {} em { "O que vamos fazer?" }
            }
        }
    }
}

#[component]
fn FocusedCard(card: FocusCard, choose: EventHandler<String>) -> Element {
    let mut show_price = use_signal(|| false);
    let href = format!("/cartas/{}", urlencoding::encode(&card.id));
    rsx! {
        section { class: "impact-focus-card", aria_label: "Carta em foco",
            Link { to: href.clone(), class: "impact-focus-link",
                if let Some(image) = &card.image { img { src: "{image}", alt: "", loading: "lazy" } }
                span { small { "Carta em foco · {card.set_name}" } strong { "{card.name}" } }
                span { aria_hidden: "true", "↗" }
            }
            div { class: "dex-inline",
                button { class: "dex-btn", aria_expanded: show_price(), onclick: move |_| show_price.toggle(), "Quanto custa?" }
                button { class: "dex-btn", onclick: move |_| choose.call("Como avaliar esta carta?".into()), "Como avaliar?" }
            }
            if show_price() {
                div { class: "impact-quoted-price", role: "status",
                    if let Some(price) = &card.price {
                        p { "Preço de referência: " strong { "{price}" } }
                    } else {
                        p { "Sem preço de referência no catálogo." }
                    }
                    div { class: "dex-inline",
                        Link { to: href, class: "dex-link", "Ver ficha e histórico" }
                        Link { to: format!("/buy?card={}", urlencoding::encode(&card.id)), class: "dex-link", "Ver estoque" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn PokedexChat(
    chat: Option<ChatView>,
    authenticated: bool,
    conversation_id: Option<i64>,
    updated: EventHandler<()>,
) -> Element {
    let host = use_context::<ChatHost>();
    let mut current_id = use_signal(|| conversation_id);
    let mut thread = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut chat_state = use_signal(|| chat);
    let mut guest_messages = use_signal(Vec::<ChatMessageView>::new);
    let mut input = use_signal(String::new);
    let mut partial = use_signal(String::new);
    let mut processing = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut last_message = use_signal(String::new);
    let mut generation = use_signal(|| 0_u64);
    let messages = if authenticated {
        chat_state
            .read()
            .as_ref()
            .map(|view| view.messages.clone())
            .unwrap_or_default()
    } else {
        guest_messages.read().clone()
    };
    let has_messages = !messages.is_empty();

    let mut send = move |text: String| {
        let message = text.trim().to_string();
        if message.is_empty() || processing() {
            return;
        }
        let card_id = host.focus.read().as_ref().map(|card| card.id.clone());
        last_message.set(message.clone());
        error.set(None);
        partial.set(String::new());
        processing.set(true);
        let current_generation = generation() + 1;
        generation.set(current_generation);
        if authenticated {
            input.set(message.clone());
            spawn(async move {
                let result = api::chat::<ChatResponse>(
                    false,
                    json!({ "message": message, "card_id": card_id, "conversation_id": current_id() }),
                    move |text| {
                        if generation() == current_generation {
                            partial.write().push_str(text);
                        }
                    },
                )
                .await;
                if generation() != current_generation {
                    return;
                }
                match result {
                    Ok(response) => {
                        if let Some(updated_chat) = response.chat {
                            current_id.set(Some(updated_chat.conversation_id));
                            chat_state.set(Some(updated_chat));
                            updated.call(());
                        }
                        input.set(String::new());
                    }
                    Err(failure) => {
                        error.set(Some(failure.message));
                    }
                }
                if generation() == current_generation {
                    processing.set(false);
                }
            });
        } else {
            let history: Vec<serde_json::Value> = guest_messages
                .read()
                .iter()
                .filter(|item| item.role == "user" || item.role == "assistant")
                .rev()
                .take(10)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|item| json!({ "role": item.role, "content": item.content }))
                .collect();
            guest_messages.write().push(ChatMessageView {
                role: "user".to_string(),
                content: message.clone(),
                ..Default::default()
            });
            input.set(String::new());
            spawn(async move {
                let result = api::chat::<GuestChatResponse>(
                    true,
                    json!({ "message": message, "card_id": card_id, "history": history }),
                    move |text| {
                        if generation() == current_generation {
                            partial.write().push_str(text);
                        }
                    },
                )
                .await;
                if generation() != current_generation {
                    return;
                }
                match result {
                    Ok(response) => {
                        guest_messages.write().push(response.reply);
                    }
                    Err(failure) => {
                        {
                            let mut list = guest_messages.write();
                            if list
                                .last()
                                .is_some_and(|last| last.role == "user" && last.content == message)
                            {
                                list.pop();
                            }
                        }
                        input.set(message.clone());
                        error.set(Some(failure.message));
                    }
                }
                if generation() == current_generation {
                    processing.set(false);
                }
            });
        }
    };

    let scroll_changed = (messages.len(), processing());
    use_effect(use_reactive!(|(scroll_changed)| {
        let _ = scroll_changed;
        if let Some(node) = thread() {
            spawn(async move {
                let _ = node
                    .scroll_to_with_options(ScrollToOptions {
                        behavior: ScrollBehavior::Instant,
                        vertical: ScrollLogicalPosition::End,
                        horizontal: ScrollLogicalPosition::Nearest,
                    })
                    .await;
            });
        }
    }));
    let submit = move |event: FormEvent| {
        event.prevent_default();
        send(input());
    };
    let send_from_button = move |_| send(input());
    let send_from_key = move |event: KeyboardEvent| {
        if event.key() == Key::Named(NamedKey::Enter)
            || matches!(&event.key(), Key::Character(text) if text == "\n" || text == "\r")
        {
            event.prevent_default();
            send(input());
        }
    };
    let retry = move |_| {
        let previous = last_message();
        send(previous);
    };
    let cancel = move |_| {
        generation.set(generation() + 1);
        processing.set(false);
        input.set(String::new());
    };
    let choose = EventHandler::new(move |text: String| {
        input.set(text);
    });

    rsx! {
        div { class: "dex-chat",
            if has_messages || processing() || host.focus.read().is_some() {
                h1 { class: "sr-only", "Chat com Ziken" }
            }

            div { class: "dex-thread", role: "log", aria_live: "polite", aria_relevant: "additions", aria_label: "Mensagens da conversa", tabindex: "0",
                div { class: "dex-thread-inner",
                    if !has_messages && !processing() && host.focus.read().is_none() {
                        ChatWelcome {}
                    }
                    if let Some(card) = (host.focus)() {
                        FocusedCard { key: "{card.id}", card, choose }
                    }

                    if has_messages {
                        div { class: "dex-thread-list",
                            for (index, message) in messages.iter().enumerate() {
                                if message.role == "assistant" {
                                    AssistantRow {
                                        key: "{message.role}-{index}",
                                        message: message.clone(),
                                        is_last: index + 1 == messages.len(),
                                    }
                                } else {
                                    UserRow { key: "{message.role}-{index}", message: message.clone() }
                                }
                            }
                        }
                    }

                    if processing() {
                        if partial().is_empty(){Typing {}}else{
                            div {class:"dex-dialogue zk-stream",role:"status", MessageText{text:partial()}}
                        }
                    }

                    if let Some(message) = error() {
                        div { class: "dex-chat-error", role: "alert",
                            p { class: "dex-chat-error-title", "FALHA NA CONSULTA" }
                            p { {message} }
                            if !last_message().is_empty() {
                                button { r#type: "button", class: "dex-menu-option", onclick: retry,
                                    span { class: "dex-option-cursor", aria_hidden: "true", ChevronIcon {} }
                                    "TENTAR DE NOVO"
                                }
                            }
                        }
                    }
                    div { onmounted: move |event| thread.set(Some(event.data())) }
                }
            }

            div { class: "dex-composer",
                form { onsubmit: submit,
                    label { r#for: "dex-chat-input", class: "sr-only", "Pergunte ao Ziken" }
                    div { class: if processing() { "dex-composer-box is-busy" } else { "dex-composer-box" },
                        Input {
                            id: "dex-chat-input".to_string(),
                            value: "{input}",
                            placeholder: "Pergunte sobre cartas, times ou jogos…".to_string(),
                            maxlength: "2000".to_string(),
                            disabled: processing(),
                            autocomplete: "off".to_string(),
                            oninput: move |value| input.set(value),
                            onkeydown: send_from_key,
                        }
                        Link { to: "/grade", class: "dex-btn impact-upload", "+ Enviar foto" }
                        if processing() {
                            Button {
                                kind: ButtonKind::Secondary,
                                button_type: "button".to_string(),
                                class: "dex-submit dex-submit-cancel",
                                onclick: cancel,
                                span { class: "dex-button-face dex-button-b", "B" }
                                span { "Cancelar" }
                            }
                        } else {
                            Button {
                                kind: ButtonKind::Primary,
                                button_type: "button".to_string(),
                                class: "dex-submit",
                                disabled: input().trim().is_empty(),
                                aria_label: "Enviar mensagem".to_string(),
                                onclick: send_from_button,
                                span { aria_hidden: "true", "↑" }
                            }
                        }
                    }
                }
                div { class: "impact-chat-shortcuts",
                    Link { to: "/grade", class: "dex-btn", "Avaliar uma carta ↗" }
                    Link { to: "/times/novo", class: "dex-btn", "Montar um time ↗" }
                    Link { to: "/buy", class: "dex-btn", "Ver loja ↗" }
                    button { class: "dex-btn", onclick: move |_| choose.call("Quais são as características do Blaziken?".into()), "Blaziken" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_requires_a_local_species_citation() {
        let source = |url: &str| Citation {
            url: Some(url.into()),
            ..Default::default()
        };
        assert_eq!(
            cited_species(&[source("https://example.org/pokedex/mew"), source("/pokedex/../perfil")]),
            None
        );
        assert_eq!(
            cited_species(&[source("/cartas/base1-4"), source("/pokedex/mr-mime")]).as_deref(),
            Some("mr-mime")
        );
    }
}

#[component]
fn AnswerCard(id: String) -> Element {
    let key = id.clone();
    let data = use_resource(use_reactive!(|(key)| async move {
        api::get::<crate::types::CardShowData>(&format!("/api/cartas/{key}")).await
    }));
    let Some(Ok(data)) = data.read().clone() else {
        return rsx! {};
    };
    let card = data.card;
    let price = crate::format::format_money(card.price_usd, "USD")
        .or_else(|| crate::format::format_money(card.price_eur, "EUR"))
        .unwrap_or_default();
    let encoded = urlencoding::encode(&id);
    rsx! {
        div { class: "impact-card-answer",
            Link { to: format!("/cartas/{encoded}"),
                if let Some(image) = card.image { img { src: "{image}", alt: "", loading: "lazy" } }
                b { "{card.name}" } small { "{card.set_name}" } strong { "{price}" }
            }
            Link { to: format!("/buy?card={encoded}"), class: "dex-btn", "Ver estoque" }
        }
    }
}
