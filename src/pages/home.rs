use dioxus::prelude::*;

use crate::pages::impacto::{CardGallery, HubLinks};
use crate::types::Card;

#[component]
pub fn Home(#[props(default)] conversation: Option<i64>) -> Element {
    if conversation.is_some() {
        return rsx! {};
    }
    rsx! {
        document::Title { "Início · Ziken TVCG" }
        CardGallery { cover: true }
        HubLinks {}
    }
}

#[component]
pub(super) fn ImpactIntro(card: Option<Card>) -> Element {
    rsx! {
        section { class: "impact-cover",
            div { class: "impact-hero",
                div { class: "impact-hero-copy",
                    p { class: "impact-kicker", "Ziken Grade" }
                    h1 { "Cada carta" br {} em { "conta." } }
                    p { "Identifique sua carta com uma foto e inicie a avaliação." }
                    div { class: "dex-inline impact-hero-actions",
                        Link { to: "/grade", class: "dex-btn dex-btn-a", "Avaliar carta ↗" }
                        Link { to: "/buy", class: "impact-under", "Explorar loja →" }
                    }
                }
                div { class: "impact-hero-art",
                    img { src: asset!("/assets/brand/257-artwork.png"), alt: "Blaziken", width: "475", height: "475" }
                    span { class: "impact-hero-caption", "#0257 · Blaziken" }
                    if let Some(card) = card {
                        Link { to: format!("/cartas/{}", urlencoding::encode(&card.id)), class: "impact-hero-ticket",
                            if let Some(image) = card.image {
                                img { src: "{image}", alt: "", loading: "lazy", decoding: "async" }
                            }
                            span {
                                small { "Exemplo de nota" }
                                strong { aria_label: "9,5 de 10", "9,5" }
                                small { "{card.name}" }
                            }
                        }
                    }
                }
            }
        }
        nav { class: "impact-strip", aria_label: "Explore o Ziken",
            for (href, label) in [("/cartas", "Cartas"), ("/grade", "Grading"), ("/buy", "Loja"), ("/cartas?catalogo=pokedex", "Pokédex"), ("/times", "Times"), ("/competitivo", "Competitivo")] {
                Link { key: "{href}", to: href, "{label}" }
            }
        }
    }
}
