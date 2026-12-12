//! The Friends space: a friend list with what everyone is listening to, direct messages and profiles.
//! It takes over the sidebar and the right panel while it is open, the way Discord's home does.
use super::chat_media_ui::{self as media_ui, PhotoView, Recorded};
use super::friends::{Friend, Listening, Outgoing, Person, Playing};
use super::*;
use chrono::{Local, TimeZone};

const GREEN: Color32 = Color32::from_rgb(0x3B, 0xA5, 0x5C);
const OFFLINE: Color32 = Color32::from_gray(0x6B);
const RED: Color32 = Color32::from_rgb(0xED, 0x42, 0x45);

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum FriendsTab {
    #[default]
    Online,
    All,
    Pending,
    Add,
}

/// A person's small round picture (or initials), for lists in groups.
pub(super) fn paint_avatar_small(ui: &egui::Ui, rect: egui::Rect, person: &Person, uri: Option<String>) {
    paint_person(ui, rect, &person.display_name, uri, None, crate::skins::shade(0x1D));
}

/// A filled eight-lobed rosette; `color` gives each rim point's colour from its direction, `centre` the middle's.
fn rosette(painter: &egui::Painter, center: egui::Pos2, r: f32, centre: Color32, color: impl Fn(egui::Vec2) -> Color32) {
    const STEPS: usize = 96;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, centre);
    for i in 0..STEPS {
        let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        let dir = egui::vec2(a.cos(), a.sin());
        mesh.colored_vertex(center + dir * r * (0.93 + 0.07 * (a * 8.).cos()), color(dir));
    }
    for i in 0..STEPS as u32 { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % STEPS as u32); }
    painter.add(egui::Shape::mesh(mesh));
}

/// The verified badge, in a liquid-glass style: a soft blue glow, a rosette that shades from light blue (top left) to deep blue,
/// a bright rim, a glossy highlight over the top and a white check with a little depth.
pub(super) fn paint_badge(painter: &egui::Painter, center: egui::Pos2, size: f32) {
    let r = size / 2.;
    let glow = |alpha: u8| Color32::from_rgba_unmultiplied(40, 150, 255, alpha);
    for (scale, alpha) in [(1.55, 14), (1.38, 22), (1.2, 34)] { rosette(painter, center, r * scale, glow(alpha), |_| glow(0)); }
    let light = egui::vec2(-0.7, -0.7);
    rosette(painter, center, r, Color32::from_rgb(34, 150, 245), |dir| {
        let t = (dir.x * light.x + dir.y * light.y) * 0.5 + 0.5; // 1 towards the light, 0 away
        let mix = |a: u8, b: u8| (b as f32 + (a as f32 - b as f32) * t) as u8;
        Color32::from_rgb(mix(120, 8), mix(212, 96), mix(255, 214))
    });
    // bright rim, brighter on the lit side
    let ring: Vec<egui::Pos2> = (0..=96).map(|i| { let a = i as f32 / 96. * std::f32::consts::TAU; center + egui::vec2(a.cos(), a.sin()) * r * (0.9 + 0.07 * (a * 8.).cos()) * 0.97 }).collect();
    painter.add(egui::Shape::line(ring, egui::Stroke::new((r * 0.07).max(0.6), Color32::from_white_alpha(70))));
    // glossy highlight: a crescent over the upper part, fading downwards
    let mut gloss = egui::Mesh::default();
    const G: usize = 24;
    for i in 0..=G {
        let a = (195. + 150. * i as f32 / G as f32).to_radians();
        gloss.colored_vertex(center + egui::vec2(a.cos() * 0.80, a.sin() * 0.84) * r, Color32::from_white_alpha(120));
        gloss.colored_vertex(center + egui::vec2(a.cos() * 0.76, a.sin() * 0.40 - 0.06) * r, Color32::from_white_alpha(0));
    }
    for i in 0..G as u32 { let k = i * 2; gloss.add_triangle(k, k + 1, k + 2); gloss.add_triangle(k + 1, k + 3, k + 2); }
    painter.add(egui::Shape::mesh(gloss));
    // check, with a soft shadow under it
    let at = |dy: f32| [(-0.42, 0.02), (-0.12, 0.32), (0.44, -0.30)].map(|(x, y)| center + egui::vec2(x, y + dy) * r);
    let width = (r * 0.24).max(1.5);
    painter.add(egui::Shape::line(at(0.07).to_vec(), egui::Stroke::new(width, Color32::from_rgba_unmultiplied(0, 40, 110, 90))));
    let check = at(0.);
    painter.add(egui::Shape::line(check.to_vec(), egui::Stroke::new(width, Color32::WHITE)));
    for point in [check[0], check[2]] { painter.circle_filled(point, (r * 0.12).max(0.75), Color32::WHITE); }
}

/// A name in the style its owner chose, with the verified badge after it when the account is verified.
pub(super) fn put_name(ui: &mut egui::Ui, id: &str, name: &str, size: f32, bold: bool) {
    let style = super::name_style::of(ui.ctx(), id);
    let verified = riff_core::dang::verified(id);
    if style.is_none() && !verified {
        let mut text = RichText::new(name).size(size);
        if bold { text = text.bold(); }
        ui.add(egui::Label::new(text).truncate().selectable(false));
        return;
    }
    let badge = (size * 0.95).max(13.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        let room = (ui.available_width() - if verified { badge + 5. } else { 0. }).max(24.);
        match &style {
            Some(style) => { super::name_style::show(ui, name, size, bold, style, room - 8.); }
            None => {
                let mut text = RichText::new(name).size(size);
                if bold { text = text.bold(); }
                ui.add(egui::Label::new(text).truncate().selectable(false));
            }
        }
        if verified {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(badge, badge), egui::Sense::hover());
            paint_badge(ui.painter(), rect.center(), badge);
        }
    });
}

fn initials(name: &str) -> String {
    let letters: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if letters.is_empty() { "?".into() } else { letters }
}

/// A round picture with initials underneath (shown until the picture loads) and an optional status dot.
fn paint_person(ui: &egui::Ui, rect: egui::Rect, name: &str, uri: Option<String>, online: Option<bool>, ring: Color32) {
    let painter = ui.painter();
    painter.circle_filled(rect.center(), rect.width() / 2., roy_account_ui::tint_for(name));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initials(name),
        egui::FontId::proportional(rect.width() * 0.38),
        crate::skins::overlay(230),
    );
    if let Some(uri) = uri {
        App::paint_cover(ui, rect, &uri, (rect.width() / 2.) as u8);
    }
    if let Some(online) = online {
        let at = rect.right_bottom() - egui::vec2(rect.width() * 0.14, rect.width() * 0.14);
        let radius = rect.width() * 0.17;
        painter.circle_filled(at, radius + 2.5, ring);
        painter.circle_filled(at, radius, if online { GREEN } else { OFFLINE });
    }
}

fn clock(seconds: i64) -> String {
    Local
        .timestamp_opt(seconds, 0)
        .single()
        .map_or_else(String::new, |t| t.format("%H:%M").to_string())
}

fn day_label(seconds: i64) -> String {
    let Some(day) = Local.timestamp_opt(seconds, 0).single().map(|t| t.date_naive()) else {
        return String::new();
    };
    let today = Local::now().date_naive();
    if day == today {
        tr("Today").into()
    } else if today.pred_opt() == Some(day) {
        tr("Yesterday").into()
    } else {
        day.format(tr("%b %e, %Y")).to_string()
    }
}

fn last_seen(seconds: Option<i64>) -> String {
    let Some(seconds) = seconds else {
        return tr("Offline").into();
    };
    let ago = (chrono::Utc::now().timestamp() - seconds).max(0);
    match ago {
        0..=89 => tr("Just went offline").into(),
        90..=3599 => trf("Last seen {} min ago", &[&(ago / 60)]),
        3600..=86_399 => trf("Last seen {} h ago", &[&(ago / 3600)]),
        _ => trf("Last seen {} d ago", &[&(ago / 86_400)]),
    }
}

impl App {
    /// Asks before playing what a friend is listening to, then plays the best match once the search has answered.
    fn listen_tick(&mut self, ctx: &egui::Context) {
        if let Some((title, artist)) = self.listen_ask.clone() {
            let mut answer = None;
            egui::Window::new(tr("Play this song?")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0., 0.)).show(ctx, |ui| {
                ui.label(RichText::new(&title).bold());
                ui.label(RichText::new(&artist).color(crate::skins::muted()));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if ui.button(tr("Play")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
            if let Some(yes) = answer {
                self.listen_ask = None;
                if yes {
                    self.query = format!("{title} {artist}");
                    self.search_source = 0;
                    self.search();
                    self.listen_play = Some(Instant::now());
                }
            }
        }
        if let Some(since) = self.listen_play {
            if self.search_pending == 0 && !self.search_matches.is_empty() {
                self.listen_play = None;
                let track = self.search_matches[0].clone();
                self.play(&track);
            } else if since.elapsed() > Duration::from_secs(15) {
                self.listen_play = None;
            }
        }
    }

    /// Called once a frame: keeps the friends service in step with the account and with what is playing.
    pub(super) fn friends_tick(&mut self, ctx: &egui::Context) {
        let (endpoint, token) = self.roy_account.session();
        self.social.follow(endpoint, token);
        super::video_bg::follow(endpoint, token, token.and(self.roy_account.user_id()));
        // The shop says which lyric looks the account owns and lists the moving backgrounds: wanted from the start.
        self.social.want_shop();
        let playing = self.player["track_id"]
            .as_str()
            .and_then(|id| self.library.tracks.get(id))
            .map(|track| {
                let duration = self.player["duration"].as_f64().filter(|d| *d > 0.).unwrap_or(track.duration);
                (
                    Playing {
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        cover: track.cover.clone().filter(|c| c.starts_with("https://")),
                        duration,
                        playing: self.player["paused"] == false,
                    },
                    self.player["position"].as_f64().unwrap_or(0.),
                )
            });
        // In a group the open conversation is the channel's chat.
        let open = match (&self.open_group, &self.open_channel) {
            (Some(_), Some(channel)) => Some(format!("ch:{channel}")),
            _ => self.open_chat.clone(),
        };
        // Nobody reads a chat that is out of sight, so its messages stay unread and ring.
        let away = self.chats_hidden();
        let open = open.filter(|_| !away);
        let watching = self.page == Page::Friends && !away;
        self.social.tick(watching, open.as_deref(), playing);
        if let Some((text, error)) = self.social.notice.take() {
            self.friends_notice = Some((tr_dyn(&text), error, Instant::now()));
        }
        if self.friends_notice.as_ref().is_some_and(|n| n.2.elapsed() > Duration::from_secs(6)) {
            self.friends_notice = None;
        }
        self.groups_tick(ctx);
        self.listen_tick(ctx);
        if let Some(id) = &self.open_chat
            && self.social.loaded
            && self.social.friend(id).is_none()
        {
            self.open_chat = None;
        }
        // A friend's songs arrived for Blend: mix them with yours into a playlist.
        if let Some((name, theirs)) = self.social.taste.take() {
            match riff_core::mixes::blend_with_friend(&self.library, &theirs) {
                Some((tracks, shared, percent)) => {
                    self.send("mix-saved", "mix.apply", json!({"name":format!("Blend: You & {name}"),"tracks":tracks,"play":false}));
                    self.friends_notice = Some((trf("You and {}: {}% match. {} songs you both have, {} in all, saved to your playlists.", &[&name, &percent, &shared, &tracks.len()]), false, Instant::now()));
                }
                None => {
                    self.friends_notice = Some((tr("Like or play a few songs first, so there is something to blend.").into(), true, Instant::now()));
                }
            }
        }
    }

    fn badge_count(&self) -> usize {
        self.social.requests() + self.social.unread_total() as usize
    }

    /// The title-bar button, to the left of Home, that opens the Friends space.
    pub(super) fn friends_button(&mut self, ui: &mut egui::Ui) {
        let active = self.page == Page::Friends;
        let (rect, response) = ui.allocate_exact_size(egui::vec2(42., 42.), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, tr("Friends")));
        let accent = ui.visuals().selection.bg_fill;
        let fill = if active { accent.gamma_multiply(0.23) } else { ui.style().interact(&response).bg_fill };
        let center = rect.center();
        let painter = ui.painter();
        painter.circle_filled(center, 20., fill);
        if response.has_focus() {
            painter.circle_stroke(center, 20., egui::Stroke::new(1.5_f32, accent));
        }
        let ink = if active { accent } else { ui.visuals().text_color() };
        let stroke = egui::Stroke::new(1.8_f32, ink);
        // Two people: a front one with a round head and shoulders, a smaller one behind.
        painter.circle_stroke(center + egui::vec2(-3., -5.), 4.2, stroke);
        painter.add(egui::Shape::line(
            [(-10., 9.), (-9., 4.), (-3., 2.), (3., 4.), (4., 9.)]
                .map(|(x, y)| center + egui::vec2(x, y))
                .to_vec(),
            stroke,
        ));
        painter.add(egui::Shape::line(
            [(4., -8.), (7., -7.), (8.5, -3.5), (7., -1.), (10., 3.), (10.5, 9.)]
                .map(|(x, y)| center + egui::vec2(x, y))
                .to_vec(),
            egui::Stroke::new(1.5_f32, ink.gamma_multiply(0.8)),
        ));
        let count = self.badge_count();
        if count > 0 {
            let at = center + egui::vec2(13., -13.);
            painter.circle_filled(at, 8.5, Self::chrome(ui.ctx()));
            painter.circle_filled(at, 7., RED);
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                if count > 9 { "9+".to_owned() } else { count.to_string() },
                egui::FontId::proportional(9.5),
                crate::skins::text(),
            );
        }
        if response.on_hover_text(tr("Friends")).clicked() {
            self.navigate(Page::Friends);
        }
    }

    fn friend_line(&self, friend: &Friend) -> (String, Color32) {
        match (&friend.listening, friend.online) {
            (Some(l), true) => (format!("♫ {} · {}", l.title, l.artist), GREEN),
            (None, true) => (tr("Online").into(), crate::skins::muted()),
            _ => (last_seen(friend.last_seen), crate::skins::muted().gamma_multiply(0.7)),
        }
    }

    /// One row of people: picture, name and a second line. Returns the row and where it was clicked.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn person_row(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        person: &Person,
        online: Option<bool>,
        line: (String, Color32),
        active: bool,
        height: f32,
        badge: u32,
    ) -> (egui::Rect, egui::Response) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::click());
        let hover = ui.ctx().animate_bool_with_time(response.id.with(("row", key)), response.hovered(), self.motion());
        let fill = if active {
            crate::skins::overlay(22)
        } else {
            crate::skins::overlay((hover * 16.) as u8)
        };
        ui.painter().rect_filled(rect, 8., fill);
        shop_ui::paint_plate(ui, rect, &person.equipped);
        let size = height - 16.;
        let art = egui::Rect::from_min_size(rect.left_top() + egui::vec2(8., 8.), egui::vec2(size, size));
        paint_person(ui, art, &person.display_name, self.social.avatar_uri(person), online, crate::skins::shade(0x1D));
        shop_ui::paint_decoration(ui, art, &person.equipped);
        let text_left = art.right() + 10.;
        let width = (rect.right() - text_left - if badge > 0 { 34. } else { 8. }).max(20.);
        let mut text = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("person-text", key))
                .max_rect(egui::Rect::from_min_size(egui::pos2(text_left, rect.top()), egui::vec2(width, height)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        text.set_clip_rect(rect.intersect(text.clip_rect()));
        text.spacing_mut().item_spacing.y = 0.;
        text.add_space((height - 34.) / 2.);
        put_name(&mut text, &person.id, &person.display_name, 14., true);
        text.add(egui::Label::new(RichText::new(line.0).small().color(line.1)).truncate().selectable(false));
        if badge > 0 {
            let at = egui::pos2(rect.right() - 18., rect.center().y);
            ui.painter().circle_filled(at, 9., RED);
            ui.painter().text(
                at,
                egui::Align2::CENTER_CENTER,
                if badge > 99 { "99+".to_owned() } else { badge.to_string() },
                egui::FontId::proportional(10.5),
                crate::skins::text(),
            );
        }
        (rect, response)
    }

    fn open_friend(&mut self, id: &str) {
        self.open_chat = Some(id.to_owned());
        self.social.open_chat(id);
        self.navigate(Page::Friends);
    }

    /// Left panel while Friends is open: the friend list as conversations, and your own status below.
    pub(super) fn friends_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("navigation")
            .exact_width(Self::LIBRARY_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Self::chrome(ctx))
                    .inner_margin(egui::Margin { left: 8, right: 4, top: 0, bottom: 4 }),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().panel_fill = crate::skins::shade(0);
                Self::panel_card(ui, 10, |ui| {
                    if let Some(group) = self.open_group.as_ref().and_then(|id| self.groups.group(id)).cloned() {
                        self.group_sidebar(ui, &group);
                        return;
                    }
                    ui.spacing_mut().item_spacing.y = 2.;
                    let requests = self.social.requests() as u32;
                    let home = Person { display_name: tr("Friends").into(), ..Person::default() };
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.), egui::Sense::click());
                    let selected = self.open_chat.is_none();
                    let hover = ui.ctx().animate_bool_with_time(response.id.with("home"), response.hovered(), self.motion());
                    ui.painter().rect_filled(
                        rect,
                        8.,
                        crate::skins::overlay(if selected { 22 } else { (hover * 16.) as u8 }),
                    );
                    ui.painter().text(
                        rect.left_center() + egui::vec2(14., 0.),
                        egui::Align2::LEFT_CENTER,
                        home.display_name,
                        egui::FontId::proportional(16.),
                        ui.visuals().text_color(),
                    );
                    if requests > 0 {
                        let at = egui::pos2(rect.right() - 18., rect.center().y);
                        ui.painter().circle_filled(at, 9., RED);
                        ui.painter().text(at, egui::Align2::CENTER_CENTER, requests.to_string(), egui::FontId::proportional(10.5), crate::skins::text());
                    }
                    if response.clicked() {
                        self.open_chat = None;
                    }
                    ui.add_space(8.);
                    self.groups_section(ui);
                    ui.label(RichText::new(tr("DIRECT MESSAGES")).small().bold().color(crate::skins::muted()));
                    ui.add_space(2.);
                    let mut friends = self.social.friends.clone();
                    friends.sort_by_key(|f| (!f.online, f.listening.is_none(), f.person.display_name.to_lowercase()));
                    let room = (ui.available_height() - 70.).max(60.);
                    egui::ScrollArea::vertical().id_salt("dm-list").max_height(room).auto_shrink([false, false]).show(ui, |ui| {
                        for friend in &friends {
                            let id = friend.person.id.clone();
                            let unread = self.social.unread.get(&id).copied().unwrap_or(0);
                            let line = self.friend_line(friend);
                            let active = self.open_chat.as_deref() == Some(id.as_str());
                            let (_, response) = self.person_row(ui, &id, &friend.person, Some(friend.online), line, active, 52., unread);
                            if response.clicked() {
                                self.open_friend(&id);
                            }
                        }
                    });
                    ui.add_space(4.);
                    self.own_status(ui);
                });
            });
    }

    /// Your own picture and status, pinned to the bottom of the Friends sidebar.
    fn own_status(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.), egui::Sense::click());
        ui.painter().rect_filled(rect, 10., crate::skins::overlay(if response.hovered() { 24 } else { 14 }));
        shop_ui::paint_plate(ui, rect, &self.roy_account.equipped());
        let art = egui::Rect::from_min_size(rect.left_top() + egui::vec2(8., 9.), egui::vec2(36., 36.));
        roy_account_ui::paint_avatar(ui, &self.roy_account, art);
        shop_ui::paint_decoration(ui, art, &self.roy_account.equipped());
        let hidden = self.social.invisible;
        let at = art.right_bottom() - egui::vec2(5., 5.);
        ui.painter().circle_filled(at, 7.5, crate::skins::shade(0x2A));
        ui.painter().circle_filled(at, 5., if hidden { OFFLINE } else { GREEN });
        let mut text = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("own-status-text")
                .max_rect(egui::Rect::from_min_max(egui::pos2(art.right() + 10., rect.top()), rect.right_bottom() - egui::vec2(8., 0.)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        text.spacing_mut().item_spacing.y = 0.;
        text.add_space(9.);
        put_name(&mut text, &self.roy_account.user_id().unwrap_or_default(), self.roy_account.name(), 14., true);
        text.add(egui::Label::new(RichText::new(if hidden { tr("Invisible") } else { tr("Online") }).small().color(crate::skins::muted())).selectable(false));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Your status")));
        let framed = self.roy_account.user_id().and_then(|id| name_style::of(ui.ctx(), &id)).is_some_and(|s| !s.frame.is_empty());
        // No alternatives: a tall popover (an art frame) would otherwise flip to the right of the card when it does not fit above.
        let popup = egui::Popup::menu(&response).align(egui::RectAlign::TOP_START).align_alternatives(&[]);
        // A worn art frame is the whole popover: no grey box behind it.
        let popup = if framed { popup.frame(egui::Frame::NONE) } else { popup };
        popup.show(|ui| self.own_profile_popover(ui));
    }

    /// Discord-style profile that opens from your status card: cover, name, bio, what you are playing,
    /// then Edit profile and your status.
    /// The artists played most in the last 250 plays, most played first.
    pub(super) fn top_artists_from(library: &riff_core::model::Library, take: usize) -> Vec<(String, u32)> {
        let mut activity = HashMap::<&str, u32>::new();
        for event in library.history.iter().rev().take(250) {
            if let Some(track) = library.tracks.get(&event.track_id)
                && !track.artist.trim().is_empty()
            {
                *activity.entry(&track.artist).or_default() += 1;
            }
        }
        let mut artists: Vec<_> = activity.into_iter().collect();
        artists.sort_by(|(a, left), (b, right)| right.cmp(left).then(a.cmp(b)));
        artists.into_iter().take(take).map(|(a, n)| (a.to_owned(), n)).collect()
    }

    /// The artists someone plays most, as a card: their picture, name and how many plays.
    pub(super) fn top_artists_card(&mut self, ui: &mut egui::Ui, artists: &[(String, u32)]) {
        if artists.is_empty() {
            return;
        }
        for (artist, _) in artists {
            let key = artist.split(',').next().unwrap_or(artist).trim().to_owned();
            if !key.is_empty() && self.artist_pics_asked.insert(key.clone()) {
                self.artist_pic_queue.push(key);
            }
        }
        ui.add_space(12.);
        egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(10).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("TOP ARTISTS")).small().bold().color(crate::skins::muted()));
            ui.add_space(6.);
            for (artist, count) in artists.iter().take(5) {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(32., 32.), egui::Sense::hover());
                    let key = artist.split(',').next().unwrap_or(artist).trim();
                    ui.painter().circle_filled(rect.center(), 16., roy_account_ui::tint_for(artist));
                    match self.artist_pics.get(key).filter(|cover| !cover.is_empty()) {
                        Some(cover) => Self::paint_cover(ui, rect, cover, 16.),
                        None => {
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, roy_account_ui::initials(artist), egui::FontId::proportional(12.), crate::skins::overlay(220));
                        }
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        ui.add(egui::Label::new(RichText::new(artist.as_str()).bold()).truncate());
                        ui.label(RichText::new(format!("{count} {}", if *count == 1 { "play" } else { "plays" })).small().color(crate::skins::muted()));
                    });
                });
                ui.add_space(2.);
            }
        });
    }

    fn own_profile_popover(&mut self, ui: &mut egui::Ui) {
        let art = self.roy_account.user_id().and_then(|id| name_style::of(ui.ctx(), &id)).map(|s| s.frame).filter(|f| !f.is_empty());
        let Some(art) = art else { return self.own_profile_inner(ui) };
        let Some(room) = frame_art::margins(&art, frame_art::outer_for(&art, 190.)) else { return self.own_profile_inner(ui) };
        // The popover has no box of its own here (see the caller): only the art, with the card in its window.
        let card = egui::Frame::menu(ui.style()).inner_margin(0).stroke(egui::Stroke::NONE).shadow(egui::Shadow::NONE).corner_radius(10);
        let shown = egui::Frame::new().inner_margin(room).show(ui, |ui| {
            card.show(ui, |ui| self.own_profile_inner(ui));
        });
        frame_art::paint(ui, shown.response.rect, &art);
    }

    fn own_profile_inner(&mut self, ui: &mut egui::Ui) {
        // As wide as the Direct Messages column it opens from.
        ui.set_width(190.);
        ui.spacing_mut().item_spacing.y = 4.;
        let (banner, _) = ui.allocate_exact_size(egui::vec2(190., 64.), egui::Sense::hover());
        let top = egui::CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
        let tint = roy_account_ui::tint_for(self.roy_account.name());
        ui.painter().rect_filled(
            banner,
            top,
            Color32::from_rgb(
                (tint.r() as f32 * 1.35) as u8,
                (tint.g() as f32 * 1.35) as u8,
                (tint.b() as f32 * 1.35) as u8,
            ),
        );
        if let Some(uri) = self.roy_account.banner_uri() {
            Self::paint_cover(ui, banner, &uri, top);
        }
        let ring = ui.visuals().window_fill;
        let art = egui::Rect::from_min_size(banner.left_bottom() + egui::vec2(12., -28.), egui::vec2(60., 60.));
        ui.painter().circle_filled(art.center(), 33., ring);
        roy_account_ui::paint_avatar(ui, &self.roy_account, art);
        shop_ui::paint_decoration(ui, art, &self.roy_account.equipped());
        let hidden = self.social.invisible;
        let dot = art.right_bottom() - egui::vec2(8., 8.);
        ui.painter().circle_filled(dot, 9., ring);
        ui.painter().circle_filled(dot, 6.5, if hidden { OFFLINE } else { GREEN });
        ui.add_space(36.);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 0)).show(ui, |ui| {
            ui.set_width(170.);
            put_name(ui, &self.roy_account.user_id().unwrap_or_default(), self.roy_account.name(), 18., true);
            ui.add(egui::Label::new(RichText::new(format!("@{}", self.roy_account.username())).color(crate::skins::muted())).truncate());
            let bio = self.roy_account.bio().to_owned();
            if !bio.is_empty() {
                ui.add_space(4.);
                ui.add(egui::Label::new(RichText::new(bio)).wrap());
            }
            let playing = self.player["track_id"].as_str().and_then(|id| self.library.tracks.get(id)).cloned();
            if let Some(track) = playing {
                ui.add_space(8.);
                let position = self.player["position"].as_f64().unwrap_or(0.);
                let listening = Listening {
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    cover: track.cover.clone(),
                    duration: self.player["duration"].as_f64().filter(|d| *d > 0.).unwrap_or(track.duration),
                    position,
                    playing: self.player["paused"] == false,
                    at: 0,
                };
                egui::Frame::new()
                    .fill(crate::skins::overlay(10))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(tr("LISTENING TO")).small().bold().color(crate::skins::muted()));
                        ui.add_space(6.);
                        self.listen_card(ui, &listening, position);
                    });
            }
            let mine = Self::top_artists_from(&self.library, 3);
            self.top_artists_card(ui, &mine);
            ui.add_space(8.);
            egui::Frame::new()
                .fill(crate::skins::overlay(10))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(4, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.;
                    let row = |ui: &mut egui::Ui, text: &str| {
                        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.), egui::Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(rect, 8., crate::skins::overlay(14));
                        }
                        ui.painter().text(
                            rect.left_center() + egui::vec2(10., 0.),
                            egui::Align2::LEFT_CENTER,
                            text,
                            egui::FontId::proportional(14.),
                            ui.visuals().text_color(),
                        );
                        response
                    };
                    if row(ui, tr("Edit profile")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.roy_account.start_editing();
                        ui.close();
                    }
                    // One tap switches between Online and Invisible.
                    let status = row(ui, &format!("      {}", if hidden { tr("Invisible") } else { tr("Online") }));
                    let centre = status.rect.left_center() + egui::vec2(19., 0.);
                    ui.painter().circle_filled(centre, 5.5, if hidden { OFFLINE } else { GREEN });
                    if status
                        .on_hover_text(tr("Tap to switch between Online and Invisible"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.social.set_invisible(!hidden);
                    }
                });
            ui.add_space(8.);
        });
        let card = egui::Rect::from_min_max(banner.min, egui::pos2(banner.right(), ui.min_rect().bottom()));
        let worn = self.roy_account.equipped();
        shop_ui::paint_effect(ui, card, &worn);
        if self.roy_account.user_id().and_then(|id| name_style::of(ui.ctx(), &id)).is_none_or(|s| s.frame.is_empty()) {
            shop_ui::paint_frame(ui, card, &worn, 8.);
        }
    }

    /// Right panel while Friends is open: who is listening now, or the profile of the open chat.
    pub(super) fn friends_side_panel(&mut self, ctx: &egui::Context) {
        self.side_visible = true;
        egui::SidePanel::right("now-panel")
            .exact_width(300.)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Self::chrome(ctx))
                    .inner_margin(egui::Margin { left: 4, right: 8, top: 0, bottom: 4 }),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().panel_fill = crate::skins::shade(0);
                Self::panel_card(ui, 0, |ui| {
                    let chosen = self.open_chat.as_deref().and_then(|id| self.social.friend(id)).cloned();
                    let group = self.open_group.as_ref().and_then(|id| self.groups.group(id)).cloned();
                    egui::ScrollArea::vertical().id_salt("friends-side").auto_shrink([false, false]).show(ui, |ui| {
                        if let Some(group) = group {
                            self.group_members_panel(ui, &group);
                        } else if let Some(friend) = chosen {
                            self.profile_card(ui, &friend);
                        } else {
                            ui.add_space(16.);
                            ui.horizontal(|ui| {
                                ui.add_space(16.);
                                ui.label(RichText::new(tr("Active now")).size(20.).bold());
                            });
                            ui.add_space(8.);
                            let active: Vec<Friend> = self.social.friends.iter().filter(|f| f.online && f.listening.is_some()).cloned().collect();
                            if active.is_empty() {
                                ui.add_space(8.);
                                ui.horizontal(|ui| {
                                    ui.add_space(16.);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tr("Nobody is listening right now. When a friend plays something, it shows up here."))
                                                .color(crate::skins::muted()),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                            for friend in active {
                                egui::Frame::new()
                                    .fill(crate::skins::overlay(10))
                                    .corner_radius(10)
                                    .inner_margin(egui::Margin::same(12))
                                    .outer_margin(egui::Margin::symmetric(12, 4))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let (rect, _) = ui.allocate_exact_size(egui::vec2(28., 28.), egui::Sense::hover());
                                            paint_person(ui, rect, &friend.person.display_name, self.social.avatar_uri(&friend.person), Some(true), crate::skins::shade(0x25));
                                            put_name(ui, &friend.person.id, &friend.person.display_name, 14., true);
                                        });
                                        ui.add_space(6.);
                                        if let Some(listening) = &friend.listening {
                                            self.listen_card(ui, listening, self.social.position_of(listening));
                                        }
                                    })
                                    .response
                                    .interact(egui::Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                    .then(|| self.open_friend(&friend.person.id));
                            }
                        }
                    });
                });
            });
    }

    /// The song a friend is playing: cover, title, artist and a moving progress line.
    fn listen_card(&self, ui: &mut egui::Ui, listening: &Listening, position: f64) {
        ui.horizontal(|ui| {
            self.artwork(ui, listening.cover.as_deref(), 52., 1.);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.add(egui::Label::new(RichText::new(&listening.title).bold()).truncate().selectable(false));
                ui.add(egui::Label::new(RichText::new(&listening.artist).small().color(crate::skins::muted())).truncate().selectable(false));
                ui.label(
                    RichText::new(if listening.playing { tr("Listening on Roy Music") } else { tr("Paused") })
                        .small()
                        .color(if listening.playing { GREEN } else { crate::skins::muted() }),
                );
            });
        });
        if listening.duration > 0. {
            ui.add_space(6.);
            let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.), egui::Sense::hover());
            ui.painter().rect_filled(bar, 2., crate::skins::overlay(28));
            let done = (position / listening.duration).clamp(0., 1.) as f32;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * done, 4.)),
                2.,
                ui.visuals().selection.bg_fill,
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new(time(position)).monospace().size(11.).color(crate::skins::muted()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(time(listening.duration)).monospace().size(11.).color(crate::skins::muted()));
                });
            });
            if listening.playing {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        }
    }

    /// Discord-style profile: coloured banner, round picture over it, name, bio and what they are playing.
    fn profile_card(&mut self, ui: &mut egui::Ui, friend: &Friend) {
        let Some(art) = name_style::of(ui.ctx(), &friend.person.id).map(|s| s.frame).filter(|f| !f.is_empty()) else { return self.profile_card_inner(ui, friend) };
        let Some(margin) = frame_art::margins(&art, ui.available_width()) else { return self.profile_card_inner(ui, friend) };
        let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| self.profile_card_inner(ui, friend));
        frame_art::paint(ui, shown.response.rect, &art);
    }

    fn profile_card_inner(&mut self, ui: &mut egui::Ui, friend: &Friend) {
        let person = &friend.person;
        let width = ui.available_width();
        let (banner, _) = ui.allocate_exact_size(egui::vec2(width, 96.), egui::Sense::hover());
        let tint = roy_account_ui::tint_for(&person.display_name);
        let top = egui::CornerRadius { nw: PANEL_RADIUS, ne: PANEL_RADIUS, sw: 0, se: 0 };
        ui.painter().rect_filled(
            banner,
            top,
            Color32::from_rgb(
                (tint.r() as f32 * 1.35) as u8,
                (tint.g() as f32 * 1.35) as u8,
                (tint.b() as f32 * 1.35) as u8,
            ),
        );
        if let Some(uri) = self.social.banner_uri(person) {
            Self::paint_cover(ui, banner, &uri, top);
        }
        let art = egui::Rect::from_min_size(banner.left_bottom() + egui::vec2(16., -36.), egui::vec2(76., 76.));
        ui.painter().circle_filled(art.center(), 42., ui.visuals().panel_fill);
        paint_person(ui, art, &person.display_name, self.social.avatar_uri(person), Some(friend.online), ui.visuals().panel_fill);
        shop_ui::paint_decoration(ui, art, &person.equipped);
        ui.add_space(46.);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            put_name(ui, &person.id, &person.display_name, 20., true);
            ui.label(RichText::new(format!("@{}", person.username)).color(crate::skins::muted()));
            ui.add_space(2.);
            let (line, color) = self.friend_line(friend);
            if friend.listening.is_none() {
                ui.label(RichText::new(line).small().color(color));
            }
            if !person.bio.is_empty() {
                ui.add_space(8.);
                ui.add(egui::Label::new(RichText::new(&person.bio)).wrap());
            }
            self.social.want_person(&person.id);
            if let Some(info) = self.social.people.get(&person.id).cloned() {
                let mutual: Vec<String> = info["mutual"].as_array().map(|list| list.iter().filter_map(|p| p["display_name"].as_str().map(str::to_owned)).collect()).unwrap_or_default();
                if !mutual.is_empty() {
                    ui.add_space(8.);
                    let shown = mutual.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                    let more = if mutual.len() > 3 { format!(" +{}", mutual.len() - 3) } else { String::new() };
                    ui.label(RichText::new(trf("{} mutual friend{}", &[&mutual.len(), &(if mutual.len() == 1 { "" } else { "s" })])).small().bold());
                    ui.label(RichText::new(format!("{shown}{more}")).small().color(crate::skins::muted()));
                }
                let date = |key: &str| info[key].as_i64().and_then(|s| Local.timestamp_opt(s, 0).single()).map(|d| d.format(tr("%d %b %Y")).to_string());
                let facts: Vec<(&str, String)> = [(tr("FRIENDS SINCE"), date("friends_since")), (tr("MEMBER SINCE"), date("joined"))].into_iter().filter_map(|(k, v)| v.map(|v| (k, v))).collect();
                if !facts.is_empty() {
                    ui.add_space(12.);
                    egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(10).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.columns(facts.len(), |cols| {
                            for (col, (key, value)) in cols.iter_mut().zip(&facts) {
                                col.label(RichText::new(*key).small().bold().color(crate::skins::muted()));
                                col.label(RichText::new(value).strong());
                            }
                        });
                    });
                }
            }
            let artists = top_artists::of(ui.ctx(), &person.id);
            self.top_artists_card(ui, &artists);
            ui.add_space(12.);
            egui::Frame::new()
                .fill(crate::skins::overlay(10))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tr("LISTENING TO")).small().bold().color(crate::skins::muted()));
                    ui.add_space(6.);
                    match &friend.listening {
                        Some(listening) => {
                            self.listen_card(ui, listening, self.social.position_of(listening));
                            ui.add_space(8.);
                            if ui.button(tr("Play this song")).clicked() {
                                self.listen_ask = Some((listening.title.clone(), listening.artist.clone()));
                            }
                        }
                        None => {
                            ui.label(RichText::new(tr("Not playing anything right now.")).color(crate::skins::muted()));
                        }
                    }
                });
            ui.add_space(12.);
            let accent = ui.visuals().selection.bg_fill;
            let on_accent = ui.visuals().selection.stroke.color;
            ui.horizontal(|ui| {
                let blend = egui::Button::new(RichText::new(tr("Blend our music")).bold().color(on_accent)).fill(accent).corner_radius(18).min_size(egui::vec2(140., 34.));
                if ui.add(blend).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.social.fetch_taste(&person.id, &person.display_name);
                    self.friends_notice = Some((trf("Blending with {}…", &[&person.display_name]), false, Instant::now()));
                }
            ui.menu_button(tr("More"), |ui| {
                super::menu_style(ui);
                if ui.button(tr("Remove friend")).clicked() {
                    let sure = rfd::MessageDialog::new()
                        .set_title(tr("Remove friend?"))
                        .set_description(trf("{} will be removed from your friends and your chat with them is deleted.", &[&person.display_name]))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        == rfd::MessageDialogResult::Yes;
                    if sure {
                        self.social.remove(&person.id);
                        self.open_chat = None;
                    }
                    ui.close();
                }
            });
            });
            ui.add_space(16.);
        });
        // What they wear on the whole card: an effect drifting over it, then the frame around it.
        let card = egui::Rect::from_min_max(banner.min, egui::pos2(banner.right(), ui.min_rect().bottom()));
        shop_ui::paint_effect(ui, card, &person.equipped);
        if name_style::of(ui.ctx(), &person.id).is_none_or(|s| s.frame.is_empty()) {
            shop_ui::paint_frame(ui, card, &person.equipped, 8.);
        }
    }

    /// The main area of the Friends space: the lists, or the open conversation.
    pub(super) fn friends_page(&mut self, ui: &mut egui::Ui) {
        ui.visuals_mut().panel_fill = crate::skins::shade(0);
        if !self.social.signed_in() {
            ui.add_space(40.);
            ui.label(RichText::new(tr("Sign in with your Roynit ID to add friends and chat.")).size(18.).color(crate::skins::muted()));
            return;
        }
        self.group_dialogs(ui.ctx());
        if let Some(group) = self.open_group.as_ref().and_then(|id| self.groups.group(id)).cloned() {
            self.group_page(ui, &group);
            return;
        }
        if let Some(id) = self.open_chat.clone()
            && let Some(friend) = self.social.friend(&id).cloned()
        {
            self.chat_view(ui, &friend);
            return;
        }
        self.friends_header(ui);
        if let Some((text, error, _)) = self.friends_notice.clone() {
            ui.add_space(6.);
            ui.label(RichText::new(text).color(if error { Color32::from_rgb(255, 170, 178) } else { GREEN }));
        }
        ui.add_space(8.);
        match self.friends_tab {
            FriendsTab::Online | FriendsTab::All => self.friend_list(ui),
            FriendsTab::Pending => self.pending_list(ui),
            FriendsTab::Add => self.add_friend(ui),
        }
    }

    fn friends_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.;
            ui.label(RichText::new(tr("Friends")).size(26.).bold());
            let pending = self.social.requests();
            for (tab, label) in [
                (FriendsTab::Online, tr("Online").to_owned()),
                (FriendsTab::All, tr("All").to_owned()),
                (FriendsTab::Pending, if pending > 0 { trf("Pending ({})", &[&pending]) } else { tr("Pending").to_owned() }),
            ] {
                if Self::tab(ui, &label, self.friends_tab == tab, 16.).clicked() {
                    self.friends_tab = tab;
                }
            }
            let accent = ui.visuals().selection.bg_fill;
            let on_accent = ui.visuals().selection.stroke.color;
            let adding = self.friends_tab == FriendsTab::Add;
            let button = egui::Button::new(RichText::new(tr("Add friend")).bold().color(if adding { accent } else { on_accent }))
                .fill(if adding { accent.gamma_multiply(0.2) } else { accent })
                .corner_radius(8);
            if ui.add(button).clicked() {
                self.friends_tab = FriendsTab::Add;
            }
        });
    }

    fn friend_list(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(egui::Stroke::new(1.0_f32, crate::skins::overlay(16)))
            .corner_radius(22)
            .inner_margin(egui::Margin::symmetric(14, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(420.));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🔍").color(crate::skins::muted()));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.friend_filter)
                            .frame(false)
                            .hint_text(tr("Search friends"))
                            .desired_width(f32::INFINITY),
                    );
                });
            });
        ui.add_space(8.);
        let needle = self.friend_filter.trim().to_lowercase();
        let only_online = self.friends_tab == FriendsTab::Online;
        let mut friends: Vec<Friend> = self
            .social
            .friends
            .iter()
            .filter(|f| (!only_online || f.online) && (needle.is_empty() || format!("{} {}", f.person.display_name, f.person.username).to_lowercase().contains(&needle)))
            .cloned()
            .collect();
        friends.sort_by_key(|f| (!f.online, f.listening.is_none(), f.person.display_name.to_lowercase()));
        if friends.is_empty() {
            ui.add_space(30.);
            let message = if !self.social.loaded {
                tr("Loading your friends…")
            } else if self.social.friends.is_empty() {
                tr("No friends yet. Add someone with their Roynit username.")
            } else if only_online {
                tr("Nobody is online right now.")
            } else {
                tr("No friends match your search.")
            };
            ui.label(RichText::new(message).size(16.).color(crate::skins::muted()));
            if self.social.loaded && self.social.friends.is_empty() {
                ui.add_space(6.);
                let outline = egui::Button::new(RichText::new(tr("Add a friend")).bold())
                    .fill(Color32::TRANSPARENT)
                    .stroke(egui::Stroke::new(1.0_f32, crate::skins::shade(0x7C)))
                    .corner_radius(18)
                    .min_size(egui::vec2(130., 36.));
                if ui.add(outline).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.friends_tab = FriendsTab::Add;
                }
            }
            ui.add_space(18.);
            self.suggestions_block(ui);
            return;
        }
        let word = if only_online { tr("Online") } else { tr("All friends") };
        ui.label(RichText::new(format!("{word} — {}", friends.len())).small().bold().color(crate::skins::muted()));
        ui.add_space(4.);
        egui::ScrollArea::vertical().id_salt("friend-rows").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for friend in &friends {
                let id = friend.person.id.clone();
                let line = self.friend_line(friend);
                let (rect, response) = self.person_row(ui, &id, &friend.person, Some(friend.online), line, false, 60., 0);
                let mut actions = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("friend-actions", &id))
                        .max_rect(rect.shrink2(egui::vec2(10., 0.)))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                actions.menu_button(RichText::new("•••").color(crate::skins::muted()), |ui| {
                    super::menu_style(ui);
                    if ui.button(tr("Message")).clicked() {
                        self.open_friend(&id);
                        ui.close();
                    }
                    if ui.button(tr("Blend our music")).clicked() {
                        self.social.fetch_taste(&id, &friend.person.display_name);
                        self.friends_notice = Some((trf("Blending with {}…", &[&friend.person.display_name]), false, Instant::now()));
                        ui.close();
                    }
                    if ui.button(tr("Remove friend")).clicked() {
                        let sure = rfd::MessageDialog::new()
                            .set_title(tr("Remove friend?"))
                            .set_description(trf("{} will be removed and your chat with them is deleted.", &[&friend.person.display_name]))
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show()
                            == rfd::MessageDialogResult::Yes;
                        if sure {
                            self.social.remove(&id);
                        }
                        ui.close();
                    }
                });
                if actions.button(tr("Message")).clicked() || response.clicked() {
                    self.open_friend(&id);
                }
            }
            ui.add_space(14.);
            self.suggestions_block(ui);
        });
    }

    fn pending_list(&mut self, ui: &mut egui::Ui) {
        let (incoming, outgoing, blends) = (self.social.incoming.clone(), self.social.outgoing.clone(), self.social.blend_requests.clone());
        if incoming.is_empty() && outgoing.is_empty() && blends.is_empty() {
            ui.add_space(30.);
            ui.label(RichText::new(tr("No pending requests.")).size(16.).color(crate::skins::muted()));
            return;
        }
        egui::ScrollArea::vertical().id_salt("pending-rows").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for (title, people, mine) in [(tr("Incoming"), &incoming, false), (tr("Sent"), &outgoing, true), (tr("Want to Blend with your music"), &blends, false)] {
                let blend = title == tr("Want to Blend with your music");
                if people.is_empty() {
                    continue;
                }
                ui.label(RichText::new(format!("{title} — {}", people.len())).small().bold().color(crate::skins::muted()));
                for person in people {
                    let line = (format!("@{}", person.username), crate::skins::muted());
                    let (rect, _) = self.person_row(ui, &person.id, person, None, line, false, 60., 0);
                    let mut actions = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("pending-actions", &person.id))
                            .max_rect(rect.shrink2(egui::vec2(10., 0.)))
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    );
                    if actions.button(if mine { tr("Cancel") } else if blend { tr("Not now") } else { tr("Decline") }).clicked() {
                        if blend { self.social.answer_blend(&person.id, false) } else { self.social.answer(&person.id, false) }
                    }
                    if !mine && actions.button(RichText::new(if blend { tr("Allow") } else { tr("Accept") }).bold()).clicked() {
                        if blend { self.social.answer_blend(&person.id, true) } else { self.social.answer(&person.id, true) }
                    }
                }
                ui.add_space(10.);
            }
        });
    }

    /// "People you may know": friends of your friends, with how many you share and a one-click Add.
    fn suggestions_block(&mut self, ui: &mut egui::Ui) {
        let people: Vec<Person> = self.social.suggestions.clone();
        if people.is_empty() {
            return;
        }
        ui.label(RichText::new(trf("People you may know — {}", &[&people.len()])).small().bold().color(crate::skins::muted()));
        ui.add_space(4.);
        ui.spacing_mut().item_spacing.y = 2.;
        for person in &people {
            let mutual = if person.mutual == 1 { tr("1 mutual friend").to_owned() } else { trf("{} mutual friends", &[&person.mutual]) };
            let line = (format!("@{}  •  {mutual}", person.username), crate::skins::muted());
            let (rect, _) = self.person_row(ui, &format!("suggest-{}", person.id), person, None, line, false, 60., 0);
            let mut actions = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("suggest-actions", &person.id))
                    .max_rect(rect.shrink2(egui::vec2(10., 0.)))
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            let accent = actions.visuals().selection.bg_fill;
            let on_accent = actions.visuals().selection.stroke.color;
            let add = egui::Button::new(RichText::new(tr("Add")).bold().color(on_accent)).fill(accent).corner_radius(16).min_size(egui::vec2(70., 30.));
            if actions.add(add).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.social.add_friend(&person.username);
                self.social.suggestions.retain(|p| p.id != person.id);
            }
        }
        ui.add_space(10.);
    }

    fn add_friend(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Add friend")).size(20.).bold());
        ui.add_space(10.);
        let mut submit = false;
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(egui::Stroke::new(1.0_f32, crate::skins::overlay(20)))
            .corner_radius(26)
            .inner_margin(egui::Margin { left: 18, right: 6, top: 6, bottom: 6 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(560.));
                ui.horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.friend_input)
                            .frame(false)
                            .hint_text(tr("Enter a username"))
                            .char_limit(25)
                            .margin(egui::vec2(0., 10.))
                            .desired_width(ui.available_width() - 160.),
                    );
                    submit |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let accent = ui.visuals().selection.bg_fill;
                        let on_accent = ui.visuals().selection.stroke.color;
                        let ready = !self.friend_input.trim().is_empty();
                        // Grey and quiet until there is a name to send, then the accent colour.
                        let (fill, ink) = if ready {
                            (accent, on_accent)
                        } else {
                            (crate::skins::overlay(18), crate::skins::muted())
                        };
                        let button = egui::Button::new(RichText::new(tr("Send request")).bold().color(ink))
                            .fill(fill)
                            .corner_radius(20)
                            .min_size(egui::vec2(130., 38.));
                        let response = ui.add(button);
                        submit |= ready && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                    });
                });
            });
        if submit && !self.friend_input.trim().is_empty() {
            let name = std::mem::take(&mut self.friend_input);
            self.social.add_friend(name.trim());
        }
        ui.add_space(14.);
        let me = self.roy_account.username();
        if !me.is_empty() {
            ui.label(RichText::new(trf("Your username is @{}. Share it so friends can find you.", &[&me])).color(crate::skins::muted()));
        }
        ui.add_space(18.);
        self.suggestions_block(ui);
    }

    fn chat_view(&mut self, ui: &mut egui::Ui, friend: &Friend) {
        const QUICK: [&str; 6] = ["❤", "😆", "😮", "😢", "😡", "👍"];
        let id = friend.person.id.clone();
        if self.recording.as_ref().is_some_and(|(chat, _)| *chat != id) {
            self.recording = None;
        }
        // Pictures dragged onto the window are sent to this friend.
        let dropped = ui.ctx().input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        for file in dropped {
            if let Some(path) = file.path.filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.to_lowercase().as_str()))) {
                self.social.send_media(&id, Outgoing::Photo(path), None);
            }
        }
        ui.horizontal(|ui| {
            if Self::icon_button(ui, "←", tr("Back to friends"), false).clicked() {
                self.open_chat = None;
            }
            let (rect, _) = ui.allocate_exact_size(egui::vec2(36., 36.), egui::Sense::hover());
            paint_person(ui, rect, &friend.person.display_name, self.social.avatar_uri(&friend.person), Some(friend.online), ui.visuals().panel_fill);
            shop_ui::paint_decoration(ui, rect, &friend.person.equipped);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                put_name(ui, &friend.person.id, &friend.person.display_name, 18., true);
                let (line, color) = self.friend_line(friend);
                ui.label(RichText::new(line).small().color(color));
            });
        });
        ui.add_space(6.);
        ui.separator();
        let replying = self.social.chats.get(&id).and_then(|c| c.replying.clone());
        let input_height = 78. + if replying.is_some() { 46. } else { 0. };
        let room = (ui.available_height() - input_height).max(80.);
        let width = ui.available_width();
        let accent = ui.visuals().selection.bg_fill;
        let messages = self.social.chats.get(&id).map(|c| c.messages.clone()).unwrap_or_default();
        let reactions = self.social.chats.get(&id).map(|c| c.reactions.clone()).unwrap_or_default();
        let name = friend.person.display_name.clone();
        egui::ScrollArea::vertical()
            .id_salt(("chat", &id))
            .max_height(room)
            .min_scrolled_height(room)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                if messages.is_empty() {
                    ui.add_space(24.);
                    ui.label(RichText::new(trf("This is the start of your chat with {}.", &[&friend.person.display_name])).color(crate::skins::muted()));
                }
                let mut day = String::new();
                let is_photo = |m: &super::friends::Message| m.media.as_ref().is_some_and(|x| x.kind == "image" && !x.expired);
                // Photos sent together (same person, within two minutes) share one block.
                let mut groups: Vec<Vec<usize>> = Vec::new();
                for (i, m) in messages.iter().enumerate() {
                    match groups.last_mut() {
                        Some(g) if is_photo(m) && is_photo(&messages[g[g.len() - 1]]) && messages[g[g.len() - 1]].mine == m.mine && m.at - messages[g[g.len() - 1]].at <= 120 => g.push(i),
                        _ => groups.push(vec![i]),
                    }
                }
                for (gi, group) in groups.iter().enumerate() {
                    let i = group[group.len() - 1];
                    let message = &messages[i];
                    let label = day_label(messages[group[0]].at);
                    if label != day {
                        ui.add_space(8.);
                        ui.vertical_centered(|ui| ui.label(RichText::new(&label).small().bold().color(crate::skins::muted())));
                        ui.add_space(4.);
                        day = label;
                    }
                    let next = groups.get(gi + 1).map(|g| &messages[g[0]]);
                    let last_of_run = next.is_none_or(|n| n.mine != message.mine || n.at - message.at > 300);
                    // A message that is only an emoji is shown big, with no bubble.
                    let emoji_only = !message.body.is_empty() && message.body.chars().count() <= 8 && message.body.chars().all(|c| !c.is_alphanumeric() && !c.is_whitespace());
                    // The emoji font has no selector for "draw it as a picture", so that would show as an empty box.
                    let plain = |text: &str| text.replace('\u{fe0f}', "");
                    let marks: Vec<(String, bool)> = reactions.get(&message.id).map(|l| l.iter().map(|(e, m)| (plain(e), *m)).collect()).unwrap_or_default();
                    let mine_now = marks.iter().find(|(_, mine)| *mine).map(|(e, _)| e.clone());
                    let row = if message.mine { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
                    ui.with_layout(row, |ui| {
                        if !message.mine {
                            let (slot, _) = ui.allocate_exact_size(egui::vec2(28., 28.), egui::Sense::hover());
                            if last_of_run {
                                paint_person(ui, slot, &friend.person.display_name, self.social.avatar_uri(&friend.person), None, ui.visuals().panel_fill);
                            }
                        }
                        let column = if message.mine { egui::Layout::top_down(egui::Align::Max) } else { egui::Layout::top_down(egui::Align::Min) };
                        ui.with_layout(column, |ui| {
                            let mut on_click: Option<Click> = None;
                            ui.spacing_mut().item_spacing.y = 2.;
                            if let Some(quote) = &message.reply {
                                let who = if message.mine { tr("You") } else { name.as_str() };
                                let target = match (quote.mine, message.mine) {
                                    (true, true) => "yourself".to_owned(),
                                    (true, false) => "you".to_owned(),
                                    (false, true) => name.clone(),
                                    (false, false) => "themselves".to_owned(),
                                };
                                ui.label(RichText::new(trf("↩ {} replied to {}", &[&who, &target])).small().color(crate::skins::muted()));
                                egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(12).inner_margin(egui::Margin::symmetric(10, 5)).show(ui, |ui| {
                                    ui.set_max_width((width * 0.6).max(140.));
                                    ui.add(egui::Label::new(RichText::new(plain(&quote.body)).small().color(crate::skins::muted())).truncate());
                                });
                            }
                            let photo = is_photo(message);
                            let frame = if emoji_only || photo {
                                egui::Frame::new().inner_margin(egui::Margin::symmetric(2, 0))
                            } else {
                                egui::Frame::new()
                                    .fill(if message.mine { accent.gamma_multiply(0.38) } else { crate::skins::overlay(18) })
                                    .corner_radius(14)
                                    .inner_margin(egui::Margin::symmetric(12, 7))
                            };
                            let mut bubble = frame
                                .show(ui, |ui| {
                                    ui.set_max_width((width * 0.7).max(160.));
                                    if group.len() > 1 {
                                        let medias: Vec<&super::friends::Media> = group.iter().filter_map(|k| messages[*k].media.as_ref()).collect();
                                        media_ui::collage(ui, &medias);
                                        on_click = Some(Click::Photos(PhotoView::of(&medias, None)));
                                    } else {
                                    match &message.media {
                                        Some(media) if media.expired => {
                                            let what = if media.kind == "image" { tr("Photo") } else { tr("Voice message") };
                                            ui.label(RichText::new(trf("{} expired", &[&what])).color(crate::skins::muted()));
                                        }
                                        Some(media) if media.kind == "image" => {
                                            media_ui::single(ui, media);
                                            if !media.pending {
                                                on_click = Some(Click::Photos(PhotoView::of(&[media], Some(0))));
                                            }
                                        }
                                        Some(media) => {
                                            media_ui::voice_bubble(ui, media, message.id);
                                            if !media.pending {
                                                on_click = Some(Click::Voice(media.url.clone()));
                                            }
                                        }
                                        None => {
                                            let text = RichText::new(plain(&message.body));
                                            ui.add(egui::Label::new(if emoji_only { text.size(34.) } else { text }).wrap().selectable(false));
                                        }
                                    }
                                    }
                                })
                                .response
                                .interact(egui::Sense::click())
                                .on_hover_text(tr("Right-click to react or reply"));
                            if on_click.is_some() {
                                bubble = bubble.on_hover_cursor(egui::CursorIcon::PointingHand);
                            }
                            if bubble.clicked() {
                                match on_click.take() {
                                    Some(Click::Photos(view)) => self.photo_view = Some(view),
                                    Some(Click::Voice(url)) => self.social.play_voice(&url),
                                    None => {}
                                }
                            }
                            bubble.context_menu(|ui| {
                                ui.horizontal(|ui| {
                                    for e in QUICK {
                                        let chosen = mine_now.as_deref() == Some(e);
                                        let button = egui::Button::new(RichText::new(e).size(22.)).frame(chosen).min_size(egui::vec2(34., 34.));
                                        if ui.add(button).clicked() {
                                            self.social.react(&id, message.id, if chosen { None } else { Some(e) });
                                            ui.close();
                                        }
                                    }
                                });
                                ui.separator();
                                if ui.button(tr("↩  Reply")).clicked() {
                                    if let Some(chat) = self.social.chats.get_mut(&id) {
                                        chat.replying = Some(message.clone());
                                    }
                                    ui.close();
                                }
                                if ui.button(tr("Copy")).clicked() {
                                    ui.ctx().copy_text(message.body.clone());
                                    ui.close();
                                }
                            });
                            if !marks.is_empty() {
                                let mut shown: Vec<&str> = marks.iter().map(|(e, _)| e.as_str()).collect();
                                shown.dedup();
                                let text = format!("{}{}", shown.join(""), if marks.len() > 1 { format!(" {}", marks.len()) } else { String::new() });
                                egui::Frame::new().fill(crate::skins::overlay(14)).corner_radius(10).inner_margin(egui::Margin::symmetric(6, 1)).show(ui, |ui| {
                                    ui.label(RichText::new(text).size(13.));
                                });
                            }
                            if last_of_run {
                                ui.label(RichText::new(clock(message.at)).size(10.5).color(crate::skins::muted().gamma_multiply(0.8)));
                                ui.add_space(4.);
                            }
                        });
                    });
                }
            });
        if let Some(target) = &replying {
            ui.add_space(4.);
            egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(10).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        let who = if target.mine { "yourself".to_owned() } else { friend.person.display_name.clone() };
                        ui.label(RichText::new(trf("Replying to {}", &[&who])).small().bold());
                        ui.add(egui::Label::new(RichText::new(&target.body).small().color(crate::skins::muted())).truncate());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new("✕").frame(false)).clicked() {
                            if let Some(chat) = self.social.chats.get_mut(&id) {
                                chat.replying = None;
                            }
                        }
                    });
                });
            });
        }
        let mut send = false;
        let mut pick_photo = false;
        let mut start_record = false;
        let mut recorded = Recorded::Going;
        let recording_here = self.recording.as_ref().is_some_and(|(chat, _)| *chat == id);
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if recording_here {
                recorded = self.recording_bar(ui, accent);
                return;
            }
            pick_photo = media_ui::icon_button(ui, 38., tr("Send photos"), media_ui::photo_glyph).clicked();
            start_record = media_ui::icon_button(ui, 38., tr("Record a voice message"), media_ui::mic_glyph).clicked();
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .stroke(egui::Stroke::new(1.0_f32, crate::skins::overlay(20)))
                .corner_radius(22)
                .inner_margin(egui::Margin::symmetric(16, 6))
                .show(ui, |ui| {
                    // Room for the Send button beside this box: the frame's own padding and border are outside this width.
                    ui.set_width(ui.available_width() - 104.);
                    ui.horizontal(|ui| {
                        let draft = &mut self.social.chats.entry(id.clone()).or_default().draft;
                        let field = ui.add(
                            egui::TextEdit::singleline(draft)
                                .id(egui::Id::new(("chat-input", &id)))
                                .frame(false)
                                .char_limit(1000)
                                .hint_text(trf("Message {}", &[&friend.person.display_name]))
                                .desired_width(ui.available_width() - 36.),
                        );
                        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            send = true;
                            field.request_focus();
                        }
                        egui::containers::menu::MenuButton::new(RichText::new("☺").size(20.).color(crate::skins::muted()))
                            .config(egui::containers::menu::MenuConfig::default().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
                            .ui(ui, |ui| {
                                super::menu_style(ui);
                                ui.set_width(320.);
                                egui::ScrollArea::vertical().max_height(340.).show(ui, |ui| {
                                for (title, set) in EMOJI {
                                    ui.label(RichText::new(tr(title)).small().bold().color(crate::skins::muted()));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(2., 2.);
                                        for e in set.split_whitespace() {
                                            if ui.add(egui::Button::new(RichText::new(e).size(21.)).frame(false).min_size(egui::vec2(30., 30.))).clicked() {
                                                draft.push_str(e);
                                            }
                                        }
                                    });
                                    ui.add_space(4.);
                                }
                                });
                            });
                    });
                });
            let has_text = self.social.chats.get(&id).is_some_and(|c| !c.draft.trim().is_empty());
            let on_accent = ui.visuals().selection.stroke.color;
            if has_text {
                let button = egui::Button::new(RichText::new(tr("Send")).bold().color(on_accent)).fill(accent).corner_radius(18);
                send |= ui.add(button).clicked();
            } else {
                const PICKS: [&str; 10] = ["👍", "😆", "😮", "😢", "😡", "🔥", "🙏", "🎵", "💪", "👏"];
                let quick = friend.quick.clone().unwrap_or_else(|| "👍".to_owned());
                let shown = quick.replace('\u{fe0f}', "");
                let button = ui
                    .add(egui::Button::new(RichText::new(shown).size(22.)).frame(false).min_size(egui::vec2(44., 36.)))
                    .on_hover_text(tr("Send your quick icon (right-click to change it for both of you)"));
                if button.clicked() {
                    self.social.chats.entry(id.clone()).or_default().draft = quick;
                    send = true;
                }
                button.context_menu(|ui| {
                    ui.label(RichText::new(tr("Quick icon for both of you")).small().color(crate::skins::muted()));
                    ui.horizontal(|ui| {
                        for e in PICKS {
                            if ui.add(egui::Button::new(RichText::new(e).size(22.)).frame(false).min_size(egui::vec2(34., 34.))).clicked() {
                                self.social.set_quick(&id, e);
                                ui.close();
                            }
                        }
                    });
                });
            }
        });
        if send {
            self.social.send(&id);
        }
        if pick_photo
            && let Some(paths) = rfd::FileDialog::new().add_filter("Pictures", &["jpg", "jpeg", "png", "webp"]).pick_files()
        {
            let reply = self.social.chats.get_mut(&id).and_then(|c| c.replying.take()).map(|m| m.id);
            for (n, path) in paths.into_iter().enumerate() {
                self.social.send_media(&id, Outgoing::Photo(path), if n == 0 { reply } else { None });
            }
        }
        if start_record {
            match super::voice::Recorder::start() {
                Ok(recorder) => self.recording = Some((id.clone(), recorder)),
                Err(error) => self.social.notice = Some((error, true)),
            }
        }
        match recorded {
            Recorded::Going => {}
            Recorded::Cancel => self.recording = None,
            Recorded::Send => {
                if let Some((_, recorder)) = self.recording.take() {
                    let reply = self.social.chats.get_mut(&id).and_then(|c| c.replying.take()).map(|m| m.id);
                    self.social.send_media(&id, Outgoing::Voice(recorder.finish()), reply);
                }
            }
        }
        self.photo_viewer(ui.ctx());
    }
}

/// What a tap on a message does.
enum Click {
    Photos(PhotoView),
    Voice(String),
}

/// Emoji for the picker. The app's emoji font is a few years old, so these stay within what it can draw.
const EMOJI: &[(&str, &str)] = &[
    ("Faces", "😀 😁 😂 😃 😄 😅 😆 😇 😈 😉 😊 😋 😌 😍 😎 😏 😐 😑 😒 😓 😔 😕 😖 😗 😘 😙 😚 😛 😜 😝 😞 😟 😠 😡 😢 😣 😤 😥 😦 😧 😨 😩 😪 😫 😬 😭 😮 😯 😰 😱 😲 😳 😴 😵 😶 😷"),
    ("Hands and hearts", "👍 👎 👊 ✊ ✌ 👌 👈 👉 👆 👇 ☝ ✋ 👋 👏 👐 🙌 🙏 💪 👀 ❤ 💔 💕 💖 💗 💘 💙 💚 💛 💜 💝 💞 💟 💓"),
    ("Animals and food", "🐶 🐱 🐭 🐹 🐰 🐻 🐼 🐨 🐯 🐮 🐷 🐸 🐵 🐔 🐧 🐦 🐢 🐍 🐙 🐠 🐬 🐳 🍎 🍊 🍋 🍌 🍉 🍇 🍓 🍒 🍑 🍍 🍅 🍔 🍕 🍟 🍰 🍩 🍪 ☕ 🍺"),
    ("Music and fun", "🎵 🎶 🎤 🎧 🎸 🎹 🎺 🎻 🎷 🎬 🎮 🎯 ⚽ 🏀 🎉 🎊 🎁 🔥 ✨ ⭐ 🌟 💯 💥 💫 🌙 ☀ ⚡ 🌈"),
];
