use dioxus::prelude::*;

use crate::api;
use crate::components::chat::{ChatHost, FocusCard};
use crate::components::icons::CardsIcon;
use crate::components::tiles::variant_label;
use crate::components::{
    ErrorState, Input, PageSkeleton, Pagination, PokedexBack, PokedexPage, PokedexSprite, PokedexTypes,
    PriceHistoryChart, TradingCardTile, TypeBadge,
};
use crate::format::{format_date, format_money, format_number, pokemon_number, title_case};
use crate::types::{CardSetsData, CardShowData, CardsIndexData, PokemonDetail};

#[derive(Clone)]
enum CardsData {
    Sets(Box<CardSetsData>),
    Cards(CardsIndexData),
}

fn cards_href(set: &str, domain: &str, page: u32, dex: &str) -> String {
    let mut params: Vec<String> = Vec::new();
    if !set.is_empty() {
        params.push(format!("set={}", urlencoding::encode(set)));
    }
    if domain == "pocket" {
        params.push("domain=pocket".to_string());
    }
    if page > 1 {
        params.push(format!("page={page}"));
    }
    if !dex.is_empty() {
        params.push(format!("dex={}", urlencoding::encode(dex)));
    }
    if params.is_empty() {
        "/cartas".to_string()
    } else {
        format!("/cartas?{}", params.join("&"))
    }
}

#[component]
pub fn CardsIndex(
    #[props(default)] set: Option<String>,
    #[props(default)] domain: Option<String>,
    #[props(default)] page: Option<u32>,
    #[props(default)] dex: Option<String>,
    #[props(default)] catalogo: Option<String>,
) -> Element {
    let selected_domain = match domain.as_deref() {
        Some("pocket") => "pocket",
        _ => "tcg",
    };
    let mut filter = use_signal(String::new);
    let selected_set = set.unwrap_or_default();
    let page_number = page.unwrap_or(1).max(1);
    let dex = dex.unwrap_or_default();
    let dex_key = dex.clone();
    let domain_key = selected_domain.to_string();
    let set_key = selected_set.clone();
    let mut resource = use_resource(use_reactive!(
        |(set_key, domain_key, page_number, dex_key)| async move {
            if set_key.trim().is_empty() {
                let path = format!(
                    "/api/cartas/colecoes?{}",
                    api::query_string(&[("domain", &domain_key), ("dex", &dex_key)])
                );
                api::get::<CardSetsData>(&path)
                    .await
                    .map(|data| CardsData::Sets(Box::new(data)))
            } else {
                let path = format!(
                    "/api/cartas?{}",
                    api::query_string(&[
                        ("set", &set_key),
                        ("domain", &domain_key),
                        ("dex", &dex_key),
                        ("page", &page_number.to_string()),
                    ])
                );
                api::get::<CardsIndexData>(&path).await.map(CardsData::Cards)
            }
        }
    ));
    let snapshot = resource.read().clone();

    rsx! {
        document::Title { "Cartas · Ziken" }
        if selected_set.is_empty() {
            header { class: "os-page-head", h1 { "Cartas" } }
            super::impacto::CardGallery {}
            section { class: "os-cards-filters", aria_label: "Filtrar coleções",
                DexFilter { dex: dex.clone(), domain: selected_domain }
                CardDomains { domain: selected_domain, dex: dex.clone() }
            }
        } else {
            PokedexBack { href: cards_href("", selected_domain, 1, &dex), "Voltar para coleções" }
        }
        {match snapshot {
        None => rsx! {
            PageSkeleton {}
        },
        Some(Err(error)) => rsx! {
            div { class: "dex-empty-box", role: "alert",
                p { class: "dex-empty-box-title", "{error.message}" }
            }
        },
        Some(Ok(CardsData::Sets(sets_data))) => {
            let domain_value = if sets_data.domain == "pocket" { "pocket" } else { "tcg" };
            let query = filter().trim().to_lowercase();
            let sets: Vec<_> = sets_data
                .sets
                .into_iter()
                .filter(|item| item.name.to_lowercase().contains(&query) || item.id.to_lowercase().contains(&query))
                .collect();
            rsx! {
                    div { class: "os-cards-page",
                    header { class: "os-page-head",
                        div {
                            h2 { "Coleções" }
                            label { class:"zk-search","Buscar coleção"
                                crate::components::Input { value:filter(),placeholder:"Nome ou código",oninput:move |v|filter.set(v) }
                            }
                        }
                        span { class: "os-page-meta", if sets.len()==1 {"1 COLEÇÃO"}else{{format!("{} COLEÇÕES", sets.len())}} }
                    }
                    if let Some(pokemon) = sets_data.pokemon {
                        FilterPokemon { pokemon, domain: domain_value }
                    }
                    if catalogo.as_deref() == Some("pokedex") {
                        Link { to: cards_href("", domain_value, 1, &dex), class: "dex-link", "Recolher Pokédex" }
                        super::pokedex::PokedexCatalog {}
                    } else {
                        Link {
                            to: format!("{}{}catalogo=pokedex", cards_href("", domain_value, 1, &dex),
                                if domain_value == "pocket" || !dex.is_empty() { "&" } else { "?" }),
                            class: "dex-link", "Explorar Pokédex"
                        }
                    }
                    if sets_data.species_cards_unavailable {
                        div { class: "dex-empty-box", role: "status",
                            p { "Não foi possível consultar as cartas desse Pokémon no TCGdex." }
                            button { class: "dex-btn", onclick: move |_| resource.restart(), "Tentar novamente" }
                        }
                    } else if sets.is_empty() {
                        div { class: "dex-empty-box", role: "status",
                            if !dex.is_empty() && query.is_empty() {
                                p { "Nenhuma coleção deste domínio tem cartas catalogadas para esse Pokémon." }
                            } else {
                                p { "Nenhuma coleção encontrada. Tente outro nome ou código." }
                            }
                        }
                    } else {
                        div { class: "os-set-grid",
                            for set in sets.iter() {
                                {
                                    let href = cards_href(&set.id, domain_value, 1, &dex);
                                    rsx! {
                                        Link { key: "{set.id}", to: href, class: "os-set-card",
                                            Cover { logo:set.logo.clone(), image:set.cover.clone(), name:set.name.clone() }
                                            div { class: "os-set-copy",
                                                b { {set.name.clone()} }
                                                small {
                                                    if let Some(date) = set.release_date.clone() { {format_date(&date).unwrap_or_else(|| date.clone())} " · " }
                                                    if set.card_count == 1 { "1 carta" } else { {format!("{} cartas", set.card_count)} }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Some(Ok(CardsData::Cards(data))) => {
            let listing = data.listing;
            let domain_value = if listing.domain == "pocket" { "pocket" } else { "tcg" };
            let set_id = selected_set.clone();
            let set_name = listing.set_name.clone().unwrap_or_else(|| "Coleção".to_string());
            let total = listing.total.unwrap_or(listing.items.len() as u32);
            rsx! {
                    div { class: "os-cards-page",
                    header { class: "os-page-head",
                        div {
                            p { class: "dex-page-kicker", "COLEÇÃO · CARTAS" }
                            h1 { {set_name.clone()} }
                            p {
                                if total == 1 { "1 carta" } else { {format!("{} cartas", total)} }
                                if let Some(date) = listing.set_release_date.as_deref().and_then(format_date) { " · lançamento {date}" }
                            }
                        }
                        CardDomains { domain: domain_value, dex: dex.clone() }
                    }
                    if listing.items.is_empty() {
                        div { class: "dex-empty-box",
                            p { class: "dex-empty-box-title", "NENHUMA CARTA NESTA COLEÇÃO" }
                            if dex.is_empty() {
                                p { "As cartas desta coleção ainda não estão disponíveis." }
                            } else {
                                p { "Nenhuma carta correspondente nesta página da coleção." }
                            }
                        }
                    } else {
                        div { class: "os-card-grid",
                            for card in listing.items.iter() {
                                {
                                    let url = format!("/cartas/{}", urlencoding::encode(&card.id));
                                    let params = api::query_string(&[
                                        ("domain", domain_value), ("dex", &dex), ("page", &listing.page.to_string()),
                                    ]);
                                    let href = format!("{url}?{params}");
                                    let price = format_money(card.price_usd, "USD")
                                        .or_else(|| format_money(card.price_eur, "EUR"))
                                        .unwrap_or_else(|| "Sem preço".to_string());
                                    rsx! {
                                        Link { key: "{card.id}", to: href, class: "os-card-tile",
                                            if let Some(image) = card.image.clone() {
                                                img { src: "{image}", alt: "{card.name}", loading: "lazy", decoding: "async" }
                                            } else {
                                                span { class: "os-hover-fallback", "SEM IMAGEM" }
                                            }
                                            b { {title_case(&card.name)} }
                                            small { {card.rarity.clone().unwrap_or_else(|| "Carta Pokémon".to_string())} }
                                            span { class: "os-card-price", {price} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Pagination {
                        base_path: "/cartas".to_string(),
                        page: listing.page,
                        has_previous: listing.has_previous,
                        has_next: listing.has_next,
                        params: vec![
                            ("set".to_string(), set_id.clone()),
                            ("domain".to_string(), if domain_value == "pocket" { "pocket".to_string() } else { String::new() }),
                            ("dex".to_string(), dex.clone()),
                        ],
                    }
                }
            }
        }
        }}
    }
}

#[component]
fn DexFilter(dex: String, domain: &'static str) -> Element {
    let nav = use_navigator();
    let mut value = use_signal(|| dex.clone());
    let applied = dex.clone();
    use_effect(use_reactive!(|(applied)| value.set(applied)));

    rsx! {
        form { class: "os-dex-filter",
            onsubmit: move |event| {
                event.prevent_default();
                nav.push(cards_href("", domain, 1, value().trim()));
            },
            label { r#for: "cards-dex", "Número nacional da Pokédex" }
            div { class: "dex-inline",
                Input { id: "cards-dex".to_owned(), input_mode: "numeric".to_owned(), value: value(), placeholder: "Ex.: 025", maxlength: "8", oninput: move |text| value.set(text) }
                button { r#type: "submit", class: "dex-btn dex-btn-a", "Filtrar" }
                if !dex.is_empty() {
                    Link { to: cards_href("", domain, 1, ""), class: "dex-link", "Limpar filtro" }
                }
            }
        }
    }
}

#[component]
fn CardDomains(domain: &'static str, dex: String) -> Element {
    rsx! {
        nav { class: "os-tabs", aria_label: "Domínio de cartas",
            for (key, label) in [("tcg", "TCG"), ("pocket", "Pocket")] {
                Link { key: "{key}", to: cards_href("", key, 1, &dex), class: if key == domain { "is-active" } else { "" },
                    aria_current: (key == domain).then_some("page"),
                    {label}
                }
            }
        }
    }
}

#[component]
fn FilterPokemon(pokemon: PokemonDetail, domain: &'static str) -> Element {
    let name = title_case(&pokemon.name);
    rsx! {
        article { class: "os-dex-result", aria_label: "Pokémon filtrado",
            PokedexSprite { id: Some(i64::from(pokemon.id)), name: name.clone() }
            div {
                p { class: "dex-meta", {pokemon_number(pokemon.id)} }
                h3 { "{name}" }
                if let Some(genus) = pokemon.genus { p { "{genus}" } }
                PokedexTypes { types: pokemon.types }
                p { "{format_number(pokemon.height_m, 1)} m · {format_number(pokemon.weight_kg, 1)} kg" }
                Link { to: format!("/pokedex/{}?domain={domain}&dex={}", pokemon.id, pokemon.id), class: "dex-link", "Abrir ficha completa" }
            }
        }
    }
}

#[component]
pub fn CardsShow(
    card: String,
    #[props(default)] domain: Option<String>,
    #[props(default)] page: Option<u32>,
    #[props(default)] dex: Option<String>,
) -> Element {
    let mut host = use_context::<ChatHost>();
    let mut enlarged = use_signal(|| false);
    let key = card.clone();
    let resource = use_resource(use_reactive!(|(key)| async move {
        let encoded = urlencoding::encode(&key);
        api::get::<CardShowData>(&format!("/api/cartas/{encoded}")).await
    }));
    let snapshot = resource.read().clone();

    match snapshot {
        None => rsx! {
            document::Title { "Carta · Ziken" }
            PageSkeleton {}
        },
        Some(Err(error)) => rsx! {
            document::Title { "Carta · Ziken" }
            ErrorState {
                status: (error.status != 0).then_some(error.status),
                title: if error.is_not_found() { "Carta não encontrada".to_string() } else { "Não foi possível carregar a carta".to_string() },
                description: Some(error.message),
            }
        },
        Some(Ok(data)) => {
            let card = data.card;
            let focus = FocusCard {
                id: card.id.clone(),
                name: card.name.clone(),
                image: card.image.clone(),
                set_name: card.set_name.clone(),
                price: format_money(card.price_usd, "USD").or_else(|| format_money(card.price_eur, "EUR")),
            };
            let has_prices = card.variants.iter().any(|variant| !variant.prices.is_empty());
            let has_history = !card.usd_history.is_empty() || !card.eur_history.is_empty();
            let release_date = card.set_release_date.as_deref().and_then(format_date);
            let meta = card.rarity.clone().unwrap_or_else(|| "CARTA".to_string());
            let local_or_set = card
                .local_id
                .as_ref()
                .map(|id| format!("#{id}"))
                .unwrap_or_else(|| card.set_id.clone());
            let caption = format!(
                "{} · {}",
                card.set_name,
                release_date.unwrap_or_else(|| "SEM DATA".to_string())
            );
            let title = format!("{} · Cartas", card.name);
            let back = if let Some(domain) = &domain {
                cards_href(&card.set_id, domain, page.unwrap_or(1), dex.as_deref().unwrap_or(""))
            } else {
                "/cartas".to_owned()
            };

            rsx! {
                document::Title { "{title}" }
                PokedexPage {
                    title: card.name.clone(),
                    kicker: "ÁLBUM DE CARTAS · PREÇOS DE REFERÊNCIA".to_string(),
                    meta: Some(meta),
                    div { class: "dex-inline",
                        button { class: "dex-btn", onclick: move |_| host.open(Some(focus.clone())), "Perguntar ao Ziken" }
                    }
                    PokedexBack { href: back, if domain.is_some() { "Voltar para a coleção" } else { "Voltar ao catálogo" } }

                    div { class: "dex-card-hero",
                        div {
                            figure { class: "dex-panel dex-card-figure",
                                div { class: "dex-spread",
                                    span { class: "dex-meta", {local_or_set} }
                                    span { class: "dex-chip", {card.rarity.clone().unwrap_or_else(|| "CARTA".to_string())} }
                                }
                                div { style: "margin-top: 8px",
                                    if let Some(image) = card.image.clone() {
                                        button {class:if enlarged(){"zk-lens enlarged"}else{"zk-lens"},aria_label:"Ampliar carta",aria_pressed:enlarged(),onclick:move |_|enlarged.toggle(),
                                            img { src: "{image}", alt: "{card.name}" }
                                        }
                                    } else {
                                        div { style: "display: grid; place-items: center; aspect-ratio: 63 / 88; border: 2px dashed #7a8d7f; border-radius: 7px; color: #c8c2c0",
                                            "SEM IMAGEM"
                                        }
                                    }
                                }
                                figcaption { class: "dex-meta", style: "margin-top: 6px", {caption} }
                            }
                            p { class: "dex-meta", style: "margin-top: 8px",
                                "PREÇOS EM USD E EUR · SEM FRETE OU IMPOSTOS"
                            }
                        }

                        article { class: "dex-panel",
                            div { class: "dex-inline", style: "margin-top: 6px",
                                for kind in card.types.iter() {
                                    TypeBadge { key: "{kind}", kind: kind.clone() }
                                }
                            }

                            dl { class: "dex-dl", style: "margin-top: 12px",
                                div { style: "display: contents",
                                    dt { "COLEÇÃO" }
                                    dd { {card.set_name.clone()} }
                                }
                                div { style: "display: contents",
                                    dt { "RARIDADE" }
                                    dd { {card.rarity.clone().unwrap_or_else(|| "—".to_string())} }
                                }
                                div { style: "display: contents",
                                    dt { "CATEGORIA" }
                                    dd { {card.category.as_deref().map(title_case).unwrap_or_else(|| "—".to_string())} }
                                }
                                div { style: "display: contents",
                                    dt { "HP" }
                                    dd { {card.hp.map(|hp| hp.to_string()).unwrap_or_else(|| "—".to_string())} }
                                }
                                div { style: "display: contents",
                                    dt { "NÚMERO" }
                                    dd { {card.local_id.clone().unwrap_or_else(|| "—".to_string())} }
                                }
                            }

                            h2 { class: "dex-section-title", style: "margin-top: 14px", "PREÇOS POR VARIANTE" }
                            if has_prices {
                                ul { class: "dex-price-list", style: "margin-top: 6px",
                                    for variant in card.variants.iter() {
                                        if variant.prices.is_empty() {
                                            li { key: "{variant.key}-empty",
                                                div { class: "dex-price-row",
                                                    span { {variant_label(variant)} }
                                                    span { class: "dex-meta", "SEM PREÇO DE MERCADO" }
                                                }
                                            }
                                        } else {
                                            for price in variant.prices.iter() {
                                                li { key: "{variant.key}-{price.source}-{price.currency}",
                                                    div { class: "dex-price-row",
                                                        span { {variant_label(variant)} }
                                                        strong {
                                                            {format_money(Some(price.amount), &price.currency).unwrap_or_default()}
                                                        }
                                                        span { class: "dex-meta",
                                                            {if price.source == "tcgplayer" { "TCGplayer" } else { "Cardmarket" }}
                                                            " · {price.currency} · "
                                                            {format_date(&price.observed_on).unwrap_or_default()}
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else {
                                p { class: "dex-note", "Esta carta não tem preço de mercado disponível." }
                            }

                            div { class: "dex-inline", style: "margin-top: 14px",
                                Link { to: "/cartas", class: "dex-btn dex-btn-a",
                                    span { class: "dex-face", "A" }
                                    "VOLTAR AO CATÁLOGO"
                                }
                            }
                        }
                    }

                    section { style: "margin-top: 14px",
                        h2 { class: "dex-section-title", "HISTÓRICO DE PREÇOS" }
                        p { class: "dex-section-sub",
                            "Maior valor por dia entre as variantes, a partir dos snapshots sincronizados."
                        }
                        if has_history {
                            div { class: "dex-grid dex-grid-2", style: "margin-top: 8px",
                                if !card.usd_history.is_empty() {
                                    PriceHistoryChart {
                                        title: "TCGplayer · USD".to_string(),
                                        currency: "USD".to_string(),
                                        points: card.usd_history.clone(),
                                    }
                                }
                                if !card.eur_history.is_empty() {
                                    PriceHistoryChart {
                                        title: "Cardmarket · EUR".to_string(),
                                        currency: "EUR".to_string(),
                                        points: card.eur_history.clone(),
                                    }
                                }
                            }
                        } else {
                            p { class: "dex-note", "Sem histórico de preços para esta carta." }
                        }
                    }

                    if !card.related.is_empty() {
                        section { style: "margin-top: 14px",
                            h2 { class: "dex-section-title", "OUTRAS CARTAS DE {card.set_name.to_uppercase()}" }
                            div { class: "dex-grid dex-grid-3", style: "margin-top: 8px",
                                for related in card.related {
                                    TradingCardTile { key: "{related.id}", card: related }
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
fn Cover(logo: Option<String>, image: Option<String>, name: String) -> Element {
    let mut failed = use_signal(|| false);
    let mut missing = use_signal(|| false);
    rsx! {span {class:"os-set-logo",
        if let Some(url)=logo.filter(|_|!failed()){
            img {src:"{url}",alt:"{name}",loading:"lazy",onerror:move |_|failed.set(true)}
        } else if let Some(url)=image.filter(|_|!missing()){
            img {class:"zk-cover",src:"{url}",alt:"Carta da coleção {name}",loading:"lazy",onerror:move |_|missing.set(true)}
        } else {CardsIcon {class:"os-icon"}}
    }}
}
