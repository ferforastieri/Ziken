use dioxus::prelude::*;

use crate::components::chat::{ChatHost, ChatWorkspace};
use crate::components::chrome::LEGAL_LINKS;
use crate::safe_area::SafeAreaSignal;
use crate::{AppState, Route};

const CATALOG_ITEMS: [(&str, &str); 2] = [("/cartas", "Cartas"), ("/buy", "Loja")];

fn game_items() -> [(&'static str, &'static str, Asset); 3] {
    [
        ("/times", "Times", asset!("/assets/brand/poke-ball.png")),
        ("/competitivo", "Competitivo", asset!("/assets/brand/vs-seeker.png")),
        ("/batalha", "Batalha", asset!("/assets/brand/ultra-ball.png")),
    ]
}

#[derive(Clone, Copy)]
pub struct PokedexLayoutContext {
    pub menu_open: Signal<bool>,
    pub menu_collapsed: Signal<bool>,
    pub open_sidebar: EventHandler<()>,
    pub close_sidebar: EventHandler<()>,
    pub collapse_sidebar: EventHandler<()>,
}

impl PokedexLayoutContext {
    pub fn menu_expanded(&self) -> bool {
        (self.menu_open)() || !(self.menu_collapsed)()
    }
}

pub fn use_pokedex_layout() -> PokedexLayoutContext {
    use_context::<PokedexLayoutContext>()
}

#[component]
pub fn AppLayout() -> Element {
    let route = use_route::<Route>();
    let active = active_section(&route);
    let requested = match route {
        Route::Home { conversation } => conversation,
        _ => None,
    };
    let full_chat = requested.is_some() || route == (Route::Conversation {});
    let mut chat = ChatHost {
        visible: use_signal(|| false),
        focus: use_signal(|| None),
        reset: use_signal(|| 0),
    };
    use_context_provider(|| chat);
    // Only mount interactive header actions after SSR hydration.
    let mut mounted = use_signal(|| false);
    use_effect(move || mounted.set(true));
    let state = use_app_state();
    let user = (state.user)();
    let authenticated = (state.authenticated)();

    let mut menu_open = use_signal(|| false);
    let mut game_open = use_signal(|| false);
    let mut game_button = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mobile_button = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut menu_collapsed = use_signal(|| false);
    use_effect(use_reactive!(|(route)| {
        let _ = route;
        chat.visible.set(false);
        menu_open.set(false);
        game_open.set(false);
    }));
    let open_sidebar = EventHandler::new(move |_| {
        menu_open.set(true);
        menu_collapsed.set(false);
    });
    let close_sidebar = EventHandler::new(move |_| {
        menu_open.set(false);
    });
    let toggle_sidebar = EventHandler::new(move |_| {
        if menu_open() {
            menu_open.set(false);
        } else {
            menu_open.set(true);
            menu_collapsed.set(false);
        }
    });
    let collapse_sidebar = EventHandler::new(move |_| {
        menu_open.set(false);
        menu_collapsed.set(true);
    });

    let layout = PokedexLayoutContext {
        menu_open,
        menu_collapsed,
        open_sidebar,
        close_sidebar,
        collapse_sidebar,
    };
    use_context_provider(|| layout);
    crate::keyboard::use_keyboard_reveal();

    let signed_in = authenticated || user.is_some();
    let root_style = (use_context::<SafeAreaSignal>())().css_variables();

    rsx! {
        div { class: "dex-root os-root impact-root", style: "{root_style}",
            onfocusin: move |_| {
                if game_open() {
                    game_open.set(false);
                }
            },
            a { class: "dex-skip", href: "#dex-main", "Pular para o conteúdo" }

            div { class: "os-shell",
                header { class: "os-header",
                    div { class: "os-header-inner",
                        div { class: "impact-header-start",
                            Link { to: "/", class: "os-brand",
                                img { src: asset!("/assets/brand/ziken-impacto-dark.svg"), alt: "Ziken TVCG", class: "os-logo" }
                            }
                            nav { class: "os-nav", aria_label: "Catálogo",
                                for (href, label) in CATALOG_ITEMS {
                                    PrimaryLink { key: "{href}", href, label, active }
                                }
                            }
                        }
                        Link { to: "/grade", class: "impact-grade",
                            aria_current: (active == "/grade").then_some("page"), "Grade"
                        }
                        div { class: "impact-header-end",
                            nav { class: "os-nav", aria_label: "VideoGame e Notícias",
                                if mounted() {
                                    div { class: "impact-game",
                                        onfocusin: |event| event.stop_propagation(),
                                        onkeydown: move |event| {
                                            if game_open() && event.key() == Key::Named(NamedKey::Escape) {
                                                event.prevent_default();
                                                game_open.set(false);
                                                restore_focus(game_button());
                                            }
                                        },
                                        button {
                                            r#type: "button",
                                            class: if game_items().iter().any(|(href, _, _)| *href == active) { "impact-game-toggle is-active" } else { "impact-game-toggle" },
                                            aria_expanded: game_open(),
                                            aria_controls: "ziken-videogame",
                                            onmounted: move |event| game_button.set(Some(event.data())),
                                            onclick: move |_| game_open.toggle(),
                                            "VideoGame"
                                            span { aria_hidden: "true", "▾" }
                                        }
                                        div { id: "ziken-videogame", class: "impact-game-links", hidden: !game_open(),
                                            for (href, label, icon) in game_items() {
                                                Link { key: "{href}", to: href, aria_current: (active == href).then_some("page"),
                                                    onclick: move |_| {
                                                        game_open.set(false);
                                                        restore_focus(game_button());
                                                    },
                                                    img { class: "impact-game-icon", src: icon, alt: "" }
                                                    {label}
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    span { class: "impact-game-toggle", "VideoGame ▾" }
                                }
                                PrimaryLink { href: "/noticias", label: "Notícias", active }
                            }
                            div { class: "os-header-actions",
                                if mounted() {
                                    if full_chat {
                                        Link { to: "/conversa", class: "impact-chat-action", aria_current: "page", "Chat" }
                                    } else {
                                        button { class: "impact-chat-action", aria_controls: "impact-chat", aria_expanded: (chat.visible)(),
                                            onclick: move |_| { close_sidebar.call(()); game_open.set(false); chat.open(None); },
                                            "Chat"
                                        }
                                    }
                                }
                                Link { class: "impact-account", to: if signed_in { "/treinador" } else { "/login" },
                                    aria_current: (active == if signed_in { "/treinador" } else { "/login" }).then_some("page"),
                                    if signed_in { "Minha conta" } else { "Entrar" }
                                }
                                MobileNavToggle { open: menu_open, ontoggle: toggle_sidebar, onclose: close_sidebar, button: mobile_button }
                            }
                        }
                    }
                    if (menu_open)() {
                        aside {
                            id: "os-sheet",
                            class: "os-sheet",
                            aria_label: "Menu principal",
                            onkeydown: move |event| {
                                if event.key() == Key::Named(NamedKey::Escape) {
                                    close_sidebar.call(());
                                    restore_focus(mobile_button());
                                }
                            },
                            nav { class: "os-sheet-nav", aria_label: "Navegação principal",
                                for (href, label) in CATALOG_ITEMS {
                                    SheetLink { key: "{href}", href, label, active, onclose: close_sidebar }
                                }
                                SheetLink { href: "/grade", label: "Grade", active, onclose: close_sidebar }
                                div { class: "os-sheet-games", role: "group", aria_label: "VideoGame",
                                    p { "VideoGame" }
                                    for (href, label, icon) in game_items() {
                                        SheetLink { key: "{href}", href, label, icon: Some(icon), active, onclose: close_sidebar }
                                    }
                                }
                                SheetLink { href: "/noticias", label: "Notícias", active, onclose: close_sidebar }
                            }
                            div { class: "os-sheet-actions",
                                if signed_in {
                                    Link { to: "/treinador", class: "os-primary-btn", onclick: move |_| close_sidebar.call(()), "Minha conta" }
                                    Link { to: "/perfil", class: "os-link-btn", onclick: move |_| close_sidebar.call(()), "Perfil" }
                                } else {
                                    Link { to: "/login", class: "os-link-btn", onclick: move |_| close_sidebar.call(()), "Entrar" }
                                    Link { to: "/register", class: "os-primary-btn", onclick: move |_| close_sidebar.call(()), "Criar conta" }
                                }
                            }
                            if user.as_ref().is_some_and(|user| user.is_admin) {
                                Link { to: "/admin/noticias", class: "os-conversation", onclick: move |_| close_sidebar.call(()), "Moderação" }
                            }
                            div { class: "os-sheet-legal",
                                nav { aria_label: "Links legais",
                                    for (href, label) in LEGAL_LINKS {
                                        Link { key: "{href}", to: href, onclick: move |_| close_sidebar.call(()), {label} }
                                    }
                                }
                            }
                        }
                    }
                }

                if game_open() {
                    button {
                        r#type: "button", class: "impact-game-scrim", tabindex: "-1",
                        aria_label: "Fechar VideoGame",
                        onclick: move |_| game_open.set(false),
                    }
                }

                if (menu_open)() {
                    button {
                        r#type: "button",
                        class: "os-sheet-scrim",
                        aria_label: "Fechar menu",
                        tabindex: "-1",
                        onclick: move |_| close_sidebar.call(()),
                    }
                }

                main { id: "dex-main", class: if full_chat { "os-main impact-full-main" } else { "os-main" }, tabindex: "-1",
                    if !full_chat {
                        Outlet::<Route> {}
                    }
                    ChatWorkspace { full: full_chat, requested }
                }

                footer { class: "os-footer",
                    div { class: "os-footer-inner",
                        Link { to: "/", class: "os-brand",
                            img { src: asset!("/assets/brand/ziken-impacto-light.svg"), alt: "Ziken TVCG", class: "os-footer-logo" }
                        }
                        small { "Trading Videogame Card Gaming · Projeto de fã" }
                        nav { class: "os-footer-nav", aria_label: "Links legais",
                            for (href, label) in LEGAL_LINKS {
                                Link { key: "{href}", to: href, {label} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Renders after mount so hydrated SSR pages (Dioxus 0.8 alpha) bind the click
/// listener on a client-created node instead of losing it during hydration.
#[component]
fn MobileNavToggle(
    open: Signal<bool>,
    ontoggle: EventHandler<()>,
    onclose: EventHandler<()>,
    mut button: Signal<Option<std::rc::Rc<MountedData>>>,
) -> Element {
    let mut mounted = use_signal(|| false);
    use_effect(move || mounted.set(true));

    if !(mounted)() {
        return rsx! { span { class: "os-toggle-slot", aria_hidden: "true" } };
    }

    let expanded = (open)();
    rsx! {
        button {
            r#type: "button",
            class: "os-mobile-toggle",
            onmounted: move |event| button.set(Some(event.data())),
            onclick: move |_| ontoggle.call(()),
            onkeydown: move |event| {
                if (open)() && event.key() == Key::Named(NamedKey::Escape) {
                    onclose.call(());
                }
            },
            aria_controls: "os-sheet",
            aria_expanded: if expanded { "true" } else { "false" },
            aria_label: if expanded { "Fechar menu" } else { "Abrir menu" },
            svg { view_box: "0 0 24 24", fill: "none", stroke: "currentColor",
                stroke_width: "1.8", stroke_linecap: "round", width: "20", height: "20",
                path { d: "M4 6h16M4 12h16M4 18h16" }
            }
        }
    }
}

#[component]
fn PrimaryLink(href: &'static str, label: &'static str, active: &'static str) -> Element {
    rsx! {
        Link { to: href, class: if active == href { "is-active" } else { "" },
            aria_current: (active == href).then_some("page"),
            {label}
        }
    }
}

#[component]
fn SheetLink(
    href: &'static str,
    label: &'static str,
    active: &'static str,
    #[props(default)] icon: Option<Asset>,
    onclose: EventHandler<()>,
) -> Element {
    rsx! {
        Link { to: href, class: if active == href { "is-active" } else { "" },
            aria_current: (active == href).then_some("page"),
            onclick: move |_| onclose.call(()),
            if let Some(icon) = icon { img { class: "impact-game-icon", src: icon, alt: "" } }
            {label}
        }
    }
}

fn restore_focus(node: Option<std::rc::Rc<MountedData>>) {
    if let Some(node) = node {
        spawn(async move {
            let _ = node.set_focus(true).await;
        });
    }
}

pub fn active_section(route: &Route) -> &'static str {
    match route {
        Route::Home { conversation: None } => "/",
        Route::Trainer {} => "/treinador",
        Route::GradingPage {} | Route::CertificatePage { .. } => "/grade",
        Route::PokedexShow { .. } | Route::CardsIndex { .. } | Route::CardsShow { .. } => "/cartas",
        Route::NewsIndex { .. } | Route::NewsShow { .. } => "/noticias",
        Route::CompetitiveIndex { .. } | Route::CompetitiveShow { .. } => "/competitivo",
        Route::Buy { .. } => "/buy",
        Route::Arena {} => "/batalha",
        Route::TeamsIndex {}
        | Route::TeamNew { .. }
        | Route::TeamEdit { .. }
        | Route::TeamShow { .. }
        | Route::TeamAnalysis { .. }
        | Route::PublicTeam { .. } => "/times",
        Route::Profile {} => "/perfil",
        Route::Login {} | Route::Register {} => "/login",
        _ => "",
    }
}

pub fn use_app_state() -> AppState {
    use_context::<AppState>()
}
