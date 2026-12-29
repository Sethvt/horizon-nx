//! "Always and Forever", the love edition's frame, drawn as Seth's mockup: a dark sidebar with the
//! name, the pages and the player's card at its foot; Home's "Ready to play?" with the instance
//! picker and Play along the bottom, over the couple's scene (`scenery/src/love.rs`).
//!
//! Only while the scene shows (the glass look, dark, with its scene): every other look keeps the
//! original frame.
use super::*;
use horizon_launcher::bundled_game;
use horizon_launcher::instances::{Instance, Kind as InstanceKind};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

/// The sidebar's width.
pub(crate) const SIDE: f32 = 240.;
/// How far Home's bottom row sits from the sidebar and the window's foot.
const BAR_LEFT: f32 = 50.;
const BAR_BOTTOM: f32 = 36.;
/// The instance picker's height, and Play's beside it.
const PICKER_H: f32 = 64.;

const PANEL: u32 = 0x140b20;
const LAVENDER: u32 = 0xc4b5fd;
const PILL: u32 = 0x4c2a85;
const PILL_EDGE: u32 = 0xa78bfa;
const CARD: u32 = 0x5b2d9e;
const ONLINE: u32 = 0x4ade80;
const MENU: u32 = 0x1c1030;

/// The instance picker's list is open.
static PICKER_OPEN: AtomicBool = AtomicBool::new(false);

fn label(size: f32, weight: FontWeight, color: u32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(gpui::rgb(color))
        .whitespace_nowrap()
}

impl Launcher {
    /// The love edition's frame is on: the glass look in the dark with its scene.
    pub(crate) fn love_on(&self) -> bool {
        horizon_launcher_scenery::love::ON
            && self.theme.glass
            && self.theme.dark
            && self.theme.scene
    }

    /// The sidebar: the name, the pages, then the player's card.
    pub(crate) fn love_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let brand = div()
            .flex()
            .flex_col()
            .px(px(30.))
            .pt(px(26.))
            .child(
                label(28., FontWeight::BOLD, 0xffffff)
                    .whitespace_normal()
                    .line_height(px(32.))
                    .child("Always and Forever"),
            )
            .child(
                label(15., FontWeight::NORMAL, LAVENDER)
                    .mt(px(6.))
                    .child("\u{2665} Love edition"),
            );

        // The pages, as the mockup lists them; Servers stays, the Wardrobe only where the
        // launcher would show it, and Skins opens Ely.by's skins.
        let mut items: Vec<(&'static str, Option<Page>)> = vec![
            ("Play", Some(Page::Play)),
            ("Versions", Some(Page::Versions)),
            ("Mods", Some(Page::Mods)),
            ("Servers", Some(Page::Servers)),
        ];
        if self.wardrobe_shown() {
            items.push(("Wardrobe", Some(Page::Wardrobe)));
        }
        items.push(("Skins", None));
        items.push(("Settings", Some(Page::Settings)));

        let mut nav = div().flex().flex_col().gap(px(10.)).px(px(16.)).mt(px(40.));
        for (name, page) in items {
            let on = page == Some(self.page);
            let row = div()
                .id(SharedString::from(format!("love-nav-{name}")))
                .relative()
                .flex()
                .items_center()
                .gap(px(16.))
                .h(px(46.))
                .px(px(20.))
                .rounded(px(10.))
                .cursor_pointer()
                .when(on, |d| d.bg(gpui::rgb(PILL)))
                .when(!on, |d| d.hover(|s| s.bg(gpui::rgba(0xffffff14))))
                .when(on, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(6.))
                            .bottom(px(6.))
                            .w(px(4.))
                            .rounded(px(2.))
                            .bg(gpui::rgb(PILL_EDGE)),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .size(px(15.))
                        .border_2()
                        .border_color(gpui::rgba(0xffffffd9)),
                )
                .child(
                    label(
                        17.,
                        if on {
                            FontWeight::BOLD
                        } else {
                            FontWeight::NORMAL
                        },
                        if on { 0xffffff } else { 0xe4defa },
                    )
                    .child(tr(name)),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    PICKER_OPEN.store(false, AtomicOrdering::Relaxed);
                    match page {
                        Some(page) => this.go(page),
                        None => cx.open_url("https://ely.by/skins"),
                    }
                    cx.notify();
                }));
            nav = nav.child(row);
        }

        div()
            .id("love-sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SIDE))
            .h_full()
            .font_family(horizon_theme::glass::FONT)
            .bg(gpui::rgba((PANEL << 8) | 0xeb))
            .border_r_1()
            .border_color(gpui::rgba(0xffffff1a))
            .occlude()
            .child(brand)
            .child(nav)
            .child(div().flex_1())
            .child(self.love_account_card(cx))
            .into_any_element()
    }

    /// The player's card at the sidebar's foot: their face, name and "Ely.by". Signed out it
    /// signs in; signed in it opens who can play, above it.
    fn love_account_card(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let face = self.accounts.selected().map(|a| a.uuid.clone());
        let signed_in = face.is_some();
        let (name, _) = self.who_plays();
        let name = if signed_in {
            name
        } else {
            tr("Sign in").to_string()
        };
        let picture = div()
            .flex_none()
            .size(px(48.))
            .rounded(px(4.))
            .overflow_hidden()
            .child(
                self.profile_heads
                    .draw(face.as_deref(), 48., 4., self.scale, &t),
            );
        let card = div()
            .id("love-account")
            .flex()
            .items_center()
            .gap(px(14.))
            .h(px(86.))
            .px(px(14.))
            .rounded(px(14.))
            .bg(gpui::rgb(CARD))
            .border_1()
            .border_color(gpui::rgba(0xffffff2e))
            .cursor_pointer()
            .hover(|s| s.bg(gpui::rgb(0x6a36b4)))
            .child(picture)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        label(18., FontWeight::BOLD, 0xffffff)
                            .truncate()
                            .child(name),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .size(px(9.))
                                    .rounded_full()
                                    .bg(gpui::rgb(if signed_in { ONLINE } else { 0x9ca3af })),
                            )
                            .child(label(14., FontWeight::NORMAL, LAVENDER).child("Ely.by")),
                    ),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if this.closed_by_this_press(event) {
                    return;
                }
                if !signed_in {
                    this.sign_in_to_play();
                } else {
                    this.account_menu = !this.account_menu;
                    if this.account_menu {
                        this.accounts = Accounts::load();
                        this.load_profile_heads();
                    }
                }
                cx.notify();
            }));
        div()
            .relative()
            .mx(px(16.))
            .mb(px(16.))
            .child(card)
            .children(self.love_account_menu(cx))
    }

    /// Who can play, above the card: pick one, sign in with another, or manage them in Settings.
    fn love_account_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.account_menu {
            return None;
        }
        let now = self.accounts.selected().map(|a| a.uuid.clone());
        let row = |id: SharedString| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .h(px(40.))
                .px(px(12.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(gpui::rgba(0xffffff17)))
        };
        let mut menu = div()
            .id("love-account-menu")
            .absolute()
            .bottom(px(94.))
            .left_0()
            .right_0()
            .p(px(6.))
            .flex()
            .flex_col()
            .rounded(px(12.))
            .bg(gpui::rgb(MENU))
            .border_1()
            .border_color(gpui::rgba(0xffffff26))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.account_menu = false;
                this.menu_closed_at = Some(event.position);
                cx.notify();
            }));
        for (i, player) in self.players().into_iter().enumerate() {
            let chosen = now.as_ref() == Some(&player.uuid);
            let who = player.uuid.clone();
            menu = menu.child(
                row(SharedString::from(format!("love-player-{i}")))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                label(15., FontWeight::SEMIBOLD, 0xffffff)
                                    .truncate()
                                    .child(player.name),
                            )
                            .child(
                                label(
                                    12.,
                                    FontWeight::NORMAL,
                                    if player.needs_sign_in {
                                        0xfbbf24
                                    } else {
                                        LAVENDER
                                    },
                                )
                                .child(tr(player.subtitle)),
                            ),
                    )
                    .when(chosen, |d| {
                        d.child(label(15., FontWeight::BOLD, PILL_EDGE).child("\u{2713}"))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.play_as(&who);
                        cx.notify();
                    })),
            );
        }
        menu = menu
            .child(
                row("love-player-add".into())
                    .child(
                        label(14., FontWeight::NORMAL, 0xffffff).child(tr("Sign in with Ely.by")),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.account_menu = false;
                        this.sign_in_to_play();
                        cx.notify();
                    })),
            )
            .child(
                row("love-player-manage".into())
                    .child(label(14., FontWeight::NORMAL, 0xffffff).child(tr("Manage accounts")))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.account_menu = false;
                        this.go(Page::Settings);
                        cx.notify();
                    })),
            );
        Some(menu.into_any_element())
    }

    /// Home's head: "Welcome back" over "Ready to play?", then what Play still needs.
    pub(crate) fn love_home_head(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .pt(px(40.))
            .font_family(horizon_theme::glass::FONT)
            .child(label(16., FontWeight::NORMAL, LAVENDER).child("Welcome back"))
            .child(
                label(36., FontWeight::BOLD, 0xffffff)
                    .mt(px(4.))
                    .child("Ready to play?"),
            )
            .children(self.prepare_notice(cx).map(|notice| notice.mt(px(16.))))
            .children(
                self.client_error
                    .clone()
                    .map(|error| glass_home::play_notice(error, &t).mt(px(12.))),
            )
    }

    /// Home's bottom row, over the scene: the instance picker and Play. None without anything
    /// to play yet (the page says what it waits for).
    pub(crate) fn love_play_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let java = self.selected_instance().and_then(|i| i.java.clone());
        let tag = self
            .selected()
            .cloned()
            .or_else(|| java.is_some().then(String::new))?;
        let prepared = java.is_some() || backend::is_prepared(&tag);
        let instance = self.selected_instance().cloned();
        let (name, sub) = match &instance {
            Some(i) => (
                i.name.clone(),
                match (&i.java, &i.version) {
                    (Some(_), _) => tr("Java Edition").to_string(),
                    (None, Some(v)) => v.clone(),
                    (None, None) => tr("Latest build").to_string(),
                },
            ),
            None => ("Horizon".to_string(), tr("Latest build").to_string()),
        };
        let open = PICKER_OPEN.load(AtomicOrdering::Relaxed);
        let picker = div()
            .id("love-picker")
            .flex()
            .items_center()
            .w(px(310.))
            .h(px(PICKER_H))
            .px(px(22.))
            .rounded(px(12.))
            .bg(gpui::rgba(0xffffff1f))
            .border_1()
            .border_color(gpui::rgba(0xffffff2e))
            .cursor_pointer()
            .hover(|s| s.bg(gpui::rgba(0xffffff29)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        label(18., FontWeight::BOLD, 0xffffff)
                            .truncate()
                            .child(name),
                    )
                    .child(
                        label(14., FontWeight::NORMAL, 0xd8ccf5)
                            .truncate()
                            .child(sub),
                    ),
            )
            .child(label(14., FontWeight::NORMAL, 0xffffff).child(if open {
                "\u{25B2}"
            } else {
                "\u{25BC}"
            }))
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                PICKER_OPEN.store(
                    !PICKER_OPEN.load(AtomicOrdering::Relaxed),
                    AtomicOrdering::Relaxed,
                );
                cx.notify();
            }));
        let list = open.then(|| self.love_picker_list(instance.as_ref(), cx));
        // As high as the picker, and on its row: the Game version row sits above them both.
        let play = self.play_group_sized(&tag, prepared, PICKER_H, cx);
        Some(
            div()
                .absolute()
                .left(px(SIDE + BAR_LEFT))
                .bottom(px(BAR_BOTTOM))
                .flex()
                .items_end()
                .gap(px(20.))
                .font_family(horizon_theme::glass::FONT)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(self.love_version_switch(cx))
                        .child(div().relative().child(picker).children(list)),
                )
                .child(div().w(px(260.)).child(play))
                .into_any_element(),
        )
    }

    /// The game version the switch shows: the selected instance's when it is one of the two,
    /// else the remembered choice.
    pub(crate) fn love_game_version(&self) -> &'static str {
        self.selected_instance()
            .and_then(bundled_game::version_of)
            .unwrap_or_else(bundled_game::wanted)
    }

    /// Plays `version` from now on (remembered): selects its instance, or imports the bundled
    /// builds first when the 26.3 instance isn't made yet.
    pub(crate) fn select_game_version(&mut self, version: &'static str) {
        bundled_game::set_wanted(version);
        let found = self
            .instances
            .list
            .iter()
            .find(|i| bundled_game::plays_in(version, i))
            .cloned();
        match found {
            Some(instance) => self.select_instance(&instance),
            None => self.import_bundled_game(),
        }
    }

    /// After the bundled builds are imported: the remembered game version's instance plays, unless
    /// the player picked another instance of their own.
    pub(crate) fn follow_game_version(&mut self) {
        let wanted = bundled_game::wanted();
        let mine = self
            .selected_instance()
            .is_some_and(|i| bundled_game::version_of(i).is_none());
        if mine || self.selected_instance().and_then(bundled_game::version_of) == Some(wanted) {
            return;
        }
        if let Some(instance) = self
            .instances
            .list
            .iter()
            .find(|i| bundled_game::plays_in(wanted, i))
            .cloned()
        {
            self.select_instance(&instance);
        }
    }

    /// "Game version  26.3 | 26.4.1" over the picker, in the love look: which Minecraft Play
    /// starts. 26.4.1 unless the player chose 26.3, and remembered.
    fn love_version_switch(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.love_game_version();
        let mut row = div()
            .id("love-version-switch")
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(14.))
            .pr(px(4.))
            .py(px(4.))
            .rounded(px(12.))
            .bg(gpui::rgba(0x1c1030d9))
            .border_1()
            .border_color(gpui::rgba(0xffffff2e))
            .child(
                label(14., FontWeight::NORMAL, LAVENDER)
                    .mr(px(8.))
                    .child(tr("Game version")),
            );
        for version in bundled_game::VERSIONS {
            let chosen = version == on;
            row = row.child(
                div()
                    .id(SharedString::from(format!("love-version-{version}")))
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .when(chosen, |d| {
                        d.bg(gpui::rgb(PILL)).border_1().border_color(gpui::rgb(PILL_EDGE))
                    })
                    .when(!chosen, |d| d.hover(|s| s.bg(gpui::rgba(0xffffff17))))
                    .child(label(
                        15.,
                        FontWeight::BOLD,
                        if chosen { 0xffffff } else { 0xd8ccf5 },
                    ).child(version))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        PICKER_OPEN.store(false, AtomicOrdering::Relaxed);
                        this.select_game_version(version);
                        cx.notify();
                    })),
            );
        }
        div().flex().child(row).into_any_element()
    }

    /// The picker's list, above it: every instance to play, then editing the chosen one.
    fn love_picker_list(&self, chosen: Option<&Instance>, cx: &mut Context<Self>) -> AnyElement {
        let chosen_id = chosen.map(|i| i.id.clone());
        let mut list = div()
            .id("love-picker-list")
            .absolute()
            .bottom(px(72.))
            .left_0()
            .w(px(310.))
            .max_h(px(360.))
            .overflow_y_scroll()
            .p(px(6.))
            .flex()
            .flex_col()
            .rounded(px(12.))
            .bg(gpui::rgb(MENU))
            .border_1()
            .border_color(gpui::rgba(0xffffff26))
            .occlude()
            .on_mouse_down_out(cx.listener(|_, _: &gpui::MouseDownEvent, _, cx| {
                PICKER_OPEN.store(false, AtomicOrdering::Relaxed);
                cx.notify();
            }));
        for i in self.instances.list.iter() {
            if !matches!(i.kind, InstanceKind::Default | InstanceKind::Own) {
                continue;
            }
            let on = chosen_id.as_deref() == Some(i.id.as_str());
            let pick = i.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("love-pick-{}", i.id)))
                    .flex()
                    .items_center()
                    .h(px(40.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(gpui::rgb(PILL)))
                    .when(!on, |d| d.hover(|s| s.bg(gpui::rgba(0xffffff17))))
                    .child(
                        label(15., FontWeight::MEDIUM, 0xffffff)
                            .truncate()
                            .child(i.name.clone()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        PICKER_OPEN.store(false, AtomicOrdering::Relaxed);
                        this.select_instance(&pick);
                        cx.notify();
                    })),
            );
        }
        if let Some(instance) = chosen.cloned() {
            list = list.child(
                div()
                    .id("love-pick-edit")
                    .flex()
                    .items_center()
                    .h(px(40.))
                    .px(px(12.))
                    .mt(px(4.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|s| s.bg(gpui::rgba(0xffffff17)))
                    .child(
                        label(14., FontWeight::NORMAL, LAVENDER).child(tr("Edit this instance…")),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        PICKER_OPEN.store(false, AtomicOrdering::Relaxed);
                        this.open_instance_sheet(instance.clone(), glass_sheet::SheetTab::General);
                        cx.notify();
                    })),
            );
        }
        list.into_any_element()
    }
}
