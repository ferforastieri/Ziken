use dioxus::prelude::*;

use crate::api;
use crate::components::chat::{ChatHost, FocusCard};
use crate::components::layout::use_app_state;
use crate::components::{ErrorState, PageSkeleton, PokedexPage, PokedexSprite, PriceHistoryChart};
use crate::format::{format_money, title_case};
use crate::types::{Card, CardShowData, GradingHistoryData, TeamShowData, TeamView, TeamsIndexData};

#[component]
pub fn Conversation() -> Element {
    rsx! {}
}

#[component]
pub fn Gallery() -> Element {
    rsx! {
        document::Title { "Galeria · Ziken TVCG" }
        CardGallery {}
        HubLinks {}
    }
}

fn cycle(index: usize, count: usize, forward: bool) -> usize {
    (index + if forward { 1 } else { count - 1 }) % count
}

#[component]
pub fn CardGallery(#[props(default)] cover: bool) -> Element {
    let resource = use_resource(|| api::get::<Vec<Card>>("/api/galeria"));
    let snapshot = resource.read().clone();
    let first = snapshot
        .as_ref()
        .and_then(|result| result.as_ref().ok())
        .and_then(|cards| cards.first())
        .cloned();
    rsx! {
        if cover {
            super::home::ImpactIntro { card: first }
        }
        match snapshot {
            None => rsx! { PageSkeleton {} },
            Some(Err(error)) => rsx! { ErrorState { title: "Não foi possível carregar a galeria".to_owned(), description: Some(error.message) } },
            Some(Ok(cards)) if cards.is_empty() => rsx! {
                section { class: "impact-empty", h2 { "Galeria" } p { "Nenhuma carta disponível na galeria." } Link { to: "/cartas", class: "dex-btn", "Ver catálogo" } }
            },
            Some(Ok(cards)) => rsx! { GalleryStage { cards } },
        }
    }
}

#[component]
fn GalleryStage(cards: Vec<Card>) -> Element {
    let mut index = use_signal(|| 0usize);
    let mut touch = use_signal(|| None::<f64>);
    let mut host = use_context::<ChatHost>();
    let count = cards.len();
    let selected = index() % count;
    let card = &cards[selected];
    let visible = count.min(5);
    let first = (selected + count - (visible - 1) / 2) % count;
    let details = format!("/cartas/{}", urlencoding::encode(&card.id));
    let price = format_money(card.price_usd, "USD").or_else(|| format_money(card.price_eur, "EUR"));
    let focus_card = FocusCard::from(card);
    rsx! {
        section { class: "impact-gallery", aria_label: "Galeria de cartas",
            div { aria_live: "polite",
                p { class: "impact-kicker", "Coleção em foco · {selected + 1} de {count}" }
                h2 { "{card.name}" }
            }
            div { class: "impact-gallery-flow",
                ontouchstart: move |event| {
                    touch.set(event.touches().first().map(|point| point.client_coordinates().x));
                },
                ontouchend: move |event| {
                    let origin = touch.take();
                    if let (Some(origin), Some(point)) = (origin, event.touches_changed().first()) {
                        let distance = point.client_coordinates().x - origin;
                        if distance.abs() > 48.0 {
                            index.set(cycle(selected, count, distance < 0.0));
                        }
                    }
                },
                ontouchcancel: move |_| touch.set(None),
                onkeydown: move |event| {
                    let forward = match event.key() {
                        Key::Named(NamedKey::ArrowRight) => true,
                        Key::Named(NamedKey::ArrowLeft) => false,
                        _ => return,
                    };
                    event.prevent_default();
                    index.set(cycle(selected, count, forward));
                },
                for offset in 0..visible {
                    {
                    let position = (first + offset) % count;
                    let item = &cards[position];
                    rsx! {
                    button { key: "{item.id}", r#type: "button", class: if position == selected { "impact-art is-selected" } else { "impact-art" },
                        aria_label: "{item.name}", aria_pressed: position == selected,
                        onclick: move |_| index.set(position),
                        if let Some(image) = &item.image {
                            img { src: "{image}", alt: "", loading: "lazy", decoding: "async" }
                        } else {
                            span { "{item.name}" }
                        }
                    }
                    }
                    }
                }
            }
            div { class: "impact-gallery-controls",
                button { class: "dex-btn", disabled: count < 2, aria_label: "Carta anterior", onclick: move |_| index.set(cycle(selected, count, false)), "←" }
                div { p { "{card.set_name}" } strong { {price.unwrap_or_else(|| "Preço indisponível".into())} } }
                button { class: "dex-btn", disabled: count < 2, aria_label: "Próxima carta", onclick: move |_| index.set(cycle(selected, count, true)), "→" }
            }
            div { class: "dex-inline impact-centered",
                Link { to: details, class: "dex-btn dex-btn-a", "Conhecer a carta" }
                button { class: "dex-btn", onclick: move |_| host.open(Some(focus_card.clone())), "Perguntar ao Ziken" }
                Link { to: "/cartas", class: "impact-under", "Catálogo completo" }
            }
        }
    }
}

#[component]
pub fn HubLinks() -> Element {
    rsx! {
        section { class: "impact-hubs",
            h2 { "Seu espaço" }
            div { class: "impact-hub-grid",
                Link { to: "/painel", class: "impact-gate", small { "Laudos e preços" } strong { "Meu painel ↗" } }
                Link { to: "/treinador", class: "impact-gate", small { "Times e batalhas" } strong { "Treinador ↗" } }
                Link { to: "/conversa", class: "impact-gate", small { "Consulte o assistente" } strong { "Chat Ziken ↗" } }
            }
        }
    }
}

#[component]
pub fn Dashboard() -> Element {
    let state = use_app_state();
    let reports = use_resource(move || async move {
        if (state.authenticated)() {
            Some(api::get::<GradingHistoryData>("/api/grading").await)
        } else {
            None
        }
    });
    let prices = use_resource(|| api::get::<Vec<Card>>("/api/galeria"));
    rsx! {
        document::Title { "Meu painel · Ziken TVCG" }
        PokedexPage { title: "Meu painel".to_owned(), kicker: "Minha coleção".to_owned(),
            div { class: "dex-inline",
                Link { to: "/grade", class: "dex-btn dex-btn-a", "Nova avaliação" }
                Link { to: "/perfil", class: "dex-btn", "Perfil" }
            }
            div { class: "impact-hub-grid impact-dashboard",
                section { class: "impact-module",
                    h2 { "Último laudo" }
                    match reports.read().as_ref() {
                        None => rsx! { p { "Carregando laudos…" } },
                        Some(None) => rsx! { Link { to: "/login", class: "dex-link", "Entre para acessar seus laudos." } },
                        Some(Some(Err(error))) => rsx! { p { role: "alert", "{error.message}" } },
                        Some(Some(Ok(data))) => match data.reports.first() {
                            Some(report) => rsx! {
                                p { "{report.title}" }
                                strong { class: "impact-score", "{report.grade_label}" }
                                Link { to: report.certificate_url.clone(), class: "dex-link", "Ver certificado" }
                            },
                            None => rsx! { p { "Você ainda não tem laudos." } },
                        },
                    }
                    Link { to: "/grade", class: "impact-under", "Abrir Ziken Grade →" }
                }
                section { class: "impact-module",
                    h2 { "Preços de cartas" }
                    match prices.read().as_ref() {
                        None => rsx! { p { "Carregando preços…" } },
                        Some(Err(error)) => rsx! { p { role: "alert", "{error.message}" } },
                        Some(Ok(cards)) => rsx! {
                            if cards.is_empty() { p { "Nenhuma carta disponível." } }
                            if let Some(card) = cards.iter().find(|card| card.price_usd.is_some() || card.price_eur.is_some()) {
                                DashboardChart { key: "{card.id}", id: card.id.clone() }
                            }
                            for card in cards.iter().take(3) {
                                Link { key: "{card.id}", class: "impact-price-row", to: format!("/cartas/{}", urlencoding::encode(&card.id)),
                                    span { "{card.name}" }
                                    strong { {format_money(card.price_usd, "USD").or_else(|| format_money(card.price_eur, "EUR")).unwrap_or_else(|| "Indisponível".into())} }
                                }
                            }
                        },
                    }
                    Link { to: "/galeria", class: "impact-under", "Ver galeria →" }
                }
                section { class: "impact-module",
                    h2 { "Meu time" }
                    LatestTeam {}
                    Link { to: "/times", class: "impact-under", "Ver meus times →" }
                }
                section { class: "impact-module",
                    h2 { "Loja" }
                    Link { to: "/buy", class: "impact-under", "Ver estoque e reservas →" }
                }
                section { class: "impact-module",
                    h2 { "Chat Ziken" }
                    Link { to: "/conversa", class: "impact-under", "Abrir conversa →" }
                }
            }
        }
    }
}

#[component]
fn DashboardChart(id: String) -> Element {
    let history = use_resource(use_reactive!(|(id)| async move {
        api::get::<CardShowData>(&format!("/api/cartas/{}", urlencoding::encode(&id))).await
    }));
    match history.read().as_ref() {
        None => rsx! { p { "Carregando histórico de preços…" } },
        Some(Err(error)) => rsx! { p { role: "alert", "{error.message}" } },
        Some(Ok(data)) => {
            let card = &data.card;
            let (currency, points) = if card.usd_history.is_empty() {
                ("EUR", &card.eur_history)
            } else {
                ("USD", &card.usd_history)
            };
            if points.is_empty() {
                rsx! { p { "Histórico de preços indisponível." } }
            } else {
                let recent = points.len().saturating_sub(30);
                rsx! { PriceHistoryChart { title: card.name.clone(), currency: currency.to_owned(), points: points[recent..].to_vec() } }
            }
        }
    }
}

#[component]
fn LatestTeam() -> Element {
    let state = use_app_state();
    let team = use_resource(move || async move {
        if !(state.authenticated)() {
            return Ok(None);
        }
        let data = api::get::<TeamsIndexData>("/api/teams").await?;
        match data.teams.first() {
            Some(team) => api::get::<TeamShowData>(&format!("/api/teams/{}", team.id))
                .await
                .map(|data| Some(data.team)),
            None => Ok(None),
        }
    });
    match team.read().as_ref() {
        None => rsx! { p { "Carregando time…" } },
        Some(Err(error)) => rsx! { p { role: "alert", "{error.message}" } },
        Some(Ok(Some(team))) => rsx! { Roster { team: team.clone() } },
        Some(Ok(None)) if (state.authenticated)() => {
            rsx! { Link { to: "/times/novo", class: "dex-link", "Montar meu primeiro time" } }
        }
        Some(Ok(None)) => rsx! { Link { to: "/login", class: "dex-link", "Entre para ver seu time." } },
    }
}

#[component]
fn Roster(team: TeamView) -> Element {
    let mut index = use_signal(|| 0usize);
    rsx! {
        h3 { "{team.name}" }
        if let Some(member) = team.slots.get(index()).or_else(|| team.slots.first()) {
            div { class: "impact-member", aria_live: "polite",
                PokedexSprite { id: member.pokemon_id, name: title_case(&member.species) }
                Link { to: format!("/pokedex/{}", urlencoding::encode(&member.species)), {title_case(&member.species)} }
            }
        } else {
            p { "O time ainda está vazio." }
        }
        div { class: "impact-roster",
            for (position, member) in team.slots.iter().enumerate() {
                button { key: "{member.slot}", class: "dex-btn", aria_pressed: position == index(), aria_label: "{member.species}",
                    onclick: move |_| index.set(position),
                    PokedexSprite { id: member.pokemon_id, name: String::new() }
                }
            }
        }
        div { class: "dex-inline",
            Link { to: format!("/times/{}", team.id), class: "dex-link", "Ver time" }
            Link { to: format!("/times/{}/analise", team.id), class: "dex-link", "Ver análise" }
        }
    }
}

#[component]
pub fn Trainer() -> Element {
    rsx! {
        document::Title { "Treinador · Ziken TVCG" }
        PokedexPage { title: "Vamos jogar?".to_owned(), kicker: "Área do treinador".to_owned(),
            div { class: "impact-trainer",
                section { class: "impact-module impact-trainer-team", h2 { "Minha formação" } LatestTeam {} }
                div { class: "impact-hub-grid",
                    for (href, title, description) in [
                        ("/times", "Times", "Minha formação"), ("/batalha", "Batalha", "Entrar na arena"),
                        ("/pokedex", "Pokédex", "Consultar Pokémon"), ("/galeria", "Cartas", "Ver galeria"),
                        ("/grade", "Grading", "Ver laudos"), ("/conversa", "Chat", "Pedir ajuda"),
                    ] {
                        Link { key: "{href}", to: href, class: "impact-gate", small { "{description}" } strong { "{title} ↗" } }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cycle;

    #[test]
    fn gallery_wraps_in_both_directions() {
        assert_eq!(cycle(0, 5, false), 4);
        assert_eq!(cycle(4, 5, true), 0);
        assert_eq!(cycle(0, 1, false), 0);
    }
}
