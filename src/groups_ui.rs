//! Groups in the Friends space, like Discord servers: the group's channels in the sidebar, a channel's chat or a voice
//! channel's listening room in the middle, and the members on the right.
//!
//! In a voice channel this PC plays what the room plays, in step with everyone: it keeps your own song and queue aside
//! while you are in, and puts them back (where you were) when you leave.
use super::chat_media_ui::{self as media_ui, Recorded};
use super::friends::{Message, Outgoing, Person};
use super::rooms::{Channel, Group, RoomTrack};
use super::*;
use chrono::{Local, TimeZone};

/// What was playing before joining a voice channel, to go back to afterwards.
pub(super) struct SavedPlayback {
    track: Option<String>,
    position: f64,
    paused: bool,
    queue: Vec<String>,
    index: Option<usize>,
    autoplay: Option<Value>,
}

/// Keeps this PC's player in step with the room without flooding the engine with commands.
#[derive(Default)]
pub(super) struct RoomSync {
    requested: Option<(String, Instant)>,
    adjusted: Option<Instant>,
    ended: Option<String>,
    fill: Vec<RoomTrack>,
    fill_for: Option<String>,
    played: std::collections::HashSet<String>,
    /// After leaving: pause the restored song once it has loaded, if it was paused before.
    pause_when: Option<String>,
}

#[derive(Default)]
pub(super) struct GroupForm {
    pub open: bool,
    pub name: String,
}

pub(super) fn room_track(track: &Track) -> Option<RoomTrack> {
    let video = url::Url::parse(&track.source).ok().and_then(|u| {
        let host = u.host_str()?.to_lowercase();
        if host == "youtu.be" {
            return u.path_segments()?.next().map(str::to_owned);
        }
        (host == "youtube.com" || host.ends_with(".youtube.com")).then(|| u.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.into_owned()))?
    })?;
    Some(RoomTrack {
        id: track.id.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        cover: track.cover.clone().filter(|c| c.starts_with("https://")),
        duration: track.duration,
        source: format!("https://music.youtube.com/watch?v={video}"),
        platform: "ytmusic".into(),
    })
}

fn library_track(track: &RoomTrack) -> Track {
    Track {
        id: track.id.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: String::new(),
        duration: track.duration,
        source: track.source.clone(),
        platform: "ytmusic".into(),
        cover: track.cover.clone(),
        local_path: None,
        cache_path: None,
    }
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

const GREEN: Color32 = Color32::from_rgb(0x3B, 0xA5, 0x5C);

impl App {
    /// The key the chat code uses for a channel.
    fn channel_key(channel: &str) -> String {
        format!("ch:{channel}")
    }

    /// Called once a frame from the Friends tick: groups, and the player kept in step with a voice channel.
    pub(super) fn groups_tick(&mut self, ctx: &egui::Context) {
        if self.groups.ctx.is_none() {
            self.groups.ctx = Some(ctx.clone());
        }
        if self.groups.room.is_some() {
            // Keep following the room's clock while in a voice channel, even when nothing else moves on screen.
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.groups.device.is_empty() {
            // One id per install, kept in the library settings, so the server can tell this PC from the phone.
            let saved = self.library.settings.get("device_id").and_then(Value::as_str).map(str::to_owned);
            let id = saved.unwrap_or_else(|| {
                let id = format!("pc-{}", uuid::Uuid::new_v4().simple());
                self.send("preferences", "settings.set", json!({"device_id":id}));
                id
            });
            self.groups.device = id;
        }
        let (endpoint, token) = self.roy_account.session();
        self.groups.follow(endpoint, token);
        self.groups.tick(self.page == Page::Friends);
        if let Some(id) = self.groups.created.take() {
            self.open_group = Some(id);
            self.open_channel = None;
        }
        if let Some((text, error)) = self.groups.notice.take() {
            self.friends_notice = Some((tr_dyn(&text), error, Instant::now()));
        }
        if let Some(id) = &self.open_group
            && self.groups.loaded
            && self.groups.group(id).is_none()
        {
            self.open_group = None;
            self.open_channel = None;
        }
        self.room_sync();
    }

    // ---- the player, in step with the room ----

    fn room_join(&mut self, group: &str, channel: &str) {
        self.room_added.clear();
        if self.room_saved.is_none() {
            self.room_saved = Some(SavedPlayback {
                track: self.player["track_id"].as_str().map(str::to_owned),
                position: self.player["position"].as_f64().unwrap_or(0.),
                paused: self.player["paused"] != false,
                queue: self.library.queue.tracks.clone(),
                index: self.library.queue.index,
                autoplay: self.library.settings.get("autoplay").cloned(),
            });
            // The room decides what plays next; the player's own autoplay must not jump in at the end of a song.
            self.send("preferences", "settings.set", json!({"autoplay":false}));
        }
        self.room_sync_state = RoomSync::default();
        self.groups.join(group, channel);
        self.open_group = Some(group.to_owned());
        self.open_channel = Some(channel.to_owned());
    }

    fn room_leave(&mut self) {
        self.groups.leave();
        self.room_restore();
    }

    /// Back to what was playing before the voice channel, where it was.
    fn room_restore(&mut self) {
        let Some(saved) = self.room_saved.take() else { return };
        self.send("preferences", "settings.set", json!({"autoplay":saved.autoplay.unwrap_or(json!(true))}));
        // The queue goes back exactly as it was (empty included), so no song from the room stays behind in it.
        let index = saved.index.unwrap_or(0).min(saved.queue.len().saturating_sub(1));
        self.send("queue", "queue.set", json!({"tracks":saved.queue,"index":index,"play":false}));
        match saved.track {
            Some(id) => {
                self.send("play", "player.request", json!({"id":id,"position":saved.position}));
                if saved.paused {
                    self.room_sync_state.pause_when = Some(id);
                }
            }
            None => self.send("player", "player.stop", json!({})),
        }
    }

    fn room_sync(&mut self) {
        if let Some(id) = self.room_sync_state.pause_when.clone()
            && self.player["track_id"].as_str() == Some(id.as_str())
            && self.player["playing"] == true
        {
            self.room_sync_state.pause_when = None;
            self.send("player", "player.pause", json!({}));
        }
        let Some(room) = &self.groups.room else {
            // Left, or taken over by another device: put the listener's own music back.
            if self.room_saved.is_some() {
                self.room_restore();
            }
            return;
        };
        let Some(state) = room.state.clone() else { return };
        let me = self.roy_account.user_id().unwrap_or_default();
        let host = state.host.as_deref() == Some(me.as_str());
        let position = room.position();
        let paused = state.paused_at_ms.is_some();
        let local = self.player["track_id"].as_str().map(str::to_owned);
        let local_paused = self.player["paused"] != false;
        let local_position = self.player["position"].as_f64().unwrap_or(0.);
        let Some(track) = state.track.clone() else {
            if !local_paused {
                self.send("player", "player.pause", json!({}));
            }
            return;
        };
        if local.as_deref() != Some(track.id.as_str()) {
            let fresh = self.room_sync_state.requested.as_ref().is_none_or(|(id, at)| id != &track.id || at.elapsed() > Duration::from_secs(10));
            if fresh {
                self.room_sync_state.requested = Some((track.id.clone(), Instant::now()));
                self.room_sync_state.played.insert(track.id.clone());
                let song = library_track(&track);
                self.send("add", "library.add", json!({"track":song}));
                self.send("queue", "queue.set", json!({"tracks":[song.id],"index":0,"play":false}));
                self.send("play", "player.request", json!({"id":track.id,"position":position}));
            }
        } else {
            let steady = self.room_sync_state.adjusted.is_none_or(|at| at.elapsed() > Duration::from_secs(4)) && self.player["buffering"] != true;
            if paused && !local_paused {
                self.send("player", "player.pause", json!({}));
                self.room_sync_state.adjusted = Some(Instant::now());
            } else if !paused && local_paused && steady {
                self.send("player", "player.resume", json!({}));
                self.room_sync_state.adjusted = Some(Instant::now());
            } else if !paused && steady && (local_position - position).abs() > 2.5 {
                self.send("player", "player.seek", json!({"seconds":position}));
                self.room_sync_state.adjusted = Some(Instant::now());
            }
        }
        if !host {
            return;
        }
        // The host's app keeps the music going: songs in the same style once the queue runs out, and the next song at the end.
        // The length of the audio actually playing, when known, beats the catalogue's figure (they can differ by seconds).
        let playing_length = self.player["duration"].as_f64().filter(|d| *d > 0. && local.as_deref() == Some(track.id.as_str()));
        let duration = playing_length.unwrap_or(track.duration);
        if state.queue.is_empty() && duration > 0. && duration - position < 40. && self.room_sync_state.fill_for.as_deref() != Some(track.id.as_str()) {
            self.room_sync_state.fill_for = Some(track.id.clone());
            self.job("room-fill", "autoplay.fill", json!({"track":library_track(&track)}));
        }
        let finished = !paused && duration > 0. && position >= duration - 0.8;
        let stopped_at_end = local.as_deref() == Some(track.id.as_str()) && self.player["finished"] == true;
        // With nothing queued, give the suggestions a few seconds to arrive rather than letting the room fall silent.
        let fill_ready = !state.queue.is_empty() || !self.room_sync_state.fill.is_empty() || position >= duration + 8.;
        if (finished || stopped_at_end) && fill_ready && self.room_sync_state.ended.as_deref() != Some(track.id.as_str()) {
            self.room_sync_state.ended = Some(track.id.clone());
            let fill = std::mem::take(&mut self.room_sync_state.fill);
            self.groups.control("next", &fill, json!({"current":track.id}));
        }
    }

    /// Songs in the same style arrived for the room: keep a few the room has not played yet.
    pub(super) fn room_fill_arrived(&mut self, data: &Value) {
        let tracks: Vec<Track> = serde_json::from_value(data["tracks"].clone()).unwrap_or_default();
        let played = &self.room_sync_state.played;
        self.room_sync_state.fill = tracks.iter().filter(|t| !played.contains(&t.id)).filter_map(room_track).take(5).collect();
    }

    // ---- the sidebar ----

    /// The "GROUPS" part of the Friends sidebar: your groups, and a button to start one.
    pub(super) fn groups_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("GROUPS")).small().bold().color(crate::skins::muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("+").size(16.).color(crate::skins::muted())).frame(false)).on_hover_text(tr("Create a group")).clicked() {
                    self.group_form = GroupForm { open: true, name: String::new() };
                }
            });
        });
        let groups = self.groups.list.clone();
        if groups.is_empty() && self.groups.loaded {
            ui.label(RichText::new(tr("Make a group to chat and listen together.")).small().color(crate::skins::muted()));
        }
        for group in &groups {
            let in_voice = self.groups.room.as_ref().is_some_and(|r| r.group == group.id);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.), egui::Sense::click());
            let hover = ui.ctx().animate_bool_with_time(response.id.with("g"), response.hovered(), self.motion());
            ui.painter().rect_filled(rect, 8., crate::skins::overlay((hover * 16.) as u8));
            let tile = egui::Rect::from_min_size(rect.left_top() + egui::vec2(8., 6.), egui::vec2(28., 28.));
            ui.painter().rect_filled(tile, 9., crate::skins::accent().gamma_multiply(0.85));
            let letter: String = group.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            ui.painter().text(tile.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(14.), crate::skins::on_accent());
            ui.painter().text(tile.right_center() + egui::vec2(10., 0.), egui::Align2::LEFT_CENTER, &group.name, egui::FontId::proportional(14.5), crate::skins::text());
            if in_voice {
                ui.painter().circle_filled(egui::pos2(rect.right() - 14., rect.center().y), 4., GREEN);
            }
            if response.clicked() {
                self.open_group = Some(group.id.clone());
                self.open_chat = None;
                if self.open_channel.as_ref().is_none_or(|c| group.channels.iter().all(|x| &x.id != c)) {
                    self.open_channel = group.channels.iter().find(|c| c.kind == "text").map(|c| c.id.clone());
                }
            }
        }
        ui.add_space(6.);
    }

    /// The sidebar while a group is open: its channels, and who is in each voice channel.
    pub(super) fn group_sidebar(&mut self, ui: &mut egui::Ui, group: &Group) {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.horizontal(|ui| {
            if Self::icon_button(ui, "←", tr("Back to friends"), false).clicked() {
                self.open_group = None;
                self.open_channel = None;
            }
            ui.add(egui::Label::new(RichText::new(&group.name).size(17.).bold()).truncate());
        });
        ui.add_space(4.);
        let room = (ui.available_height() - if self.groups.room.is_some() { 130. } else { 70. }).max(80.);
        egui::ScrollArea::vertical().id_salt("group-channels").max_height(room).auto_shrink([false, false]).show(ui, |ui| {
            for (title, kind) in [(tr("TEXT CHANNELS"), "text"), (tr("VOICE CHANNELS"), "voice")] {
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).small().bold().color(crate::skins::muted()));
                    if group.mine {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("+").color(crate::skins::muted())).frame(false)).on_hover_text(tr("New channel")).clicked() {
                                self.channel_form = Some((group.id.clone(), kind.to_owned(), String::new()));
                            }
                        });
                    }
                });
                for channel in group.channels.iter().filter(|c| c.kind == kind) {
                    self.channel_row(ui, group, channel);
                }
            }
        });
        if let Some(room) = &self.groups.room {
            // Like Discord's "Voice Connected" box: where you are, and the button to leave.
            let channel = self.groups.group(&room.group).and_then(|g| g.channels.iter().find(|c| c.id == room.channel)).map(|c| c.name.clone()).unwrap_or_default();
            let mut leave = false;
            egui::Frame::new().fill(crate::skins::overlay(14)).corner_radius(10).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        ui.label(RichText::new(tr("Voice connected")).small().bold().color(GREEN));
                        ui.add(egui::Label::new(RichText::new(format!("🔊 {channel}")).small().color(crate::skins::muted())).truncate());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        leave = ui.add(egui::Button::new(RichText::new(tr("Leave")).small()).corner_radius(14)).on_hover_text(tr("Leave the voice channel")).clicked();
                    });
                });
            });
            if leave {
                self.room_leave();
            }
        }
    }

    fn channel_row(&mut self, ui: &mut egui::Ui, group: &Group, channel: &Channel) {
        let active = self.open_channel.as_deref() == Some(channel.id.as_str());
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.), egui::Sense::click());
        let hover = ui.ctx().animate_bool_with_time(response.id.with("c"), response.hovered(), self.motion());
        ui.painter().rect_filled(rect, 6., crate::skins::overlay(if active { 22 } else { (hover * 14.) as u8 }));
        let icon = if channel.kind == "voice" { "🔊" } else { "#" };
        ui.painter().text(rect.left_center() + egui::vec2(10., 0.), egui::Align2::LEFT_CENTER, icon, egui::FontId::proportional(15.), crate::skins::muted());
        let seen = self.channel_seen.get(&channel.id).copied().unwrap_or(0);
        let fresh = channel.kind == "text" && channel.last > seen && !active;
        ui.painter().text(rect.left_center() + egui::vec2(32., 0.), egui::Align2::LEFT_CENTER, &channel.name, egui::FontId::proportional(14.5), if active || fresh { crate::skins::text() } else { crate::skins::muted() });
        if fresh {
            ui.painter().circle_filled(egui::pos2(rect.left() + 3., rect.center().y), 3.5, crate::skins::text());
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            self.open_channel = Some(channel.id.clone());
            self.social.open_chat(&Self::channel_key(&channel.id));
        }
        // A double click on a voice channel joins it, like Discord.
        if channel.kind == "voice" && response.double_clicked() {
            self.room_join(&group.id, &channel.id);
        }
        if group.mine {
            response.context_menu(|ui| {
                super::menu_style(ui);
                if ui.button(tr("Delete channel")).clicked() {
                    self.groups.delete_channel(&channel.id);
                    ui.close();
                }
            });
        }
        if let Some(inside) = &channel.voice {
            for person in inside {
                let Some(member) = group.members.iter().find(|m| m.person.id == person.id) else { continue };
                let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.), egui::Sense::hover());
                let art = egui::Rect::from_min_size(row.left_top() + egui::vec2(30., 3.), egui::vec2(20., 20.));
                super::friends_ui::paint_avatar_small(ui, art, &member.person, self.social.avatar_uri(&member.person));
                let label = if person.host { format!("{}  ♛", member.person.display_name) } else { member.person.display_name.clone() };
                ui.painter().text(art.right_center() + egui::vec2(8., 0.), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.), crate::skins::muted());
            }
        }
    }

    // ---- the middle ----

    pub(super) fn group_page(&mut self, ui: &mut egui::Ui, group: &Group) {
        if let Some((text, error, _)) = self.friends_notice.clone() {
            ui.label(RichText::new(text).color(if error { Color32::from_rgb(255, 170, 178) } else { GREEN }));
            ui.add_space(4.);
        }
        let channel = self.open_channel.as_ref().and_then(|id| group.channels.iter().find(|c| &c.id == id)).cloned();
        match channel {
            Some(channel) if channel.kind == "voice" => self.voice_view(ui, group, &channel),
            Some(channel) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("# {}", channel.name)).size(20.).bold());
                });
                ui.separator();
                self.channel_seen.insert(channel.id.clone(), channel.last);
                self.channel_chat(ui, &channel, ui.available_height());
            }
            None => {
                ui.add_space(30.);
                ui.label(RichText::new(trf("Welcome to {}", &[&group.name])).size(26.).bold());
                ui.label(RichText::new(tr("Pick a channel on the left. Double-click a voice channel to join it and listen together.")).color(crate::skins::muted()));
            }
        }
    }

    /// A channel's chat, Discord style: everyone on the left, with their picture and name over each run of messages.
    fn channel_chat(&mut self, ui: &mut egui::Ui, channel: &Channel, height: f32) {
        let key = Self::channel_key(&channel.id);
        if self.recording.as_ref().is_some_and(|(chat, _)| *chat != key) {
            self.recording = None;
        }
        let dropped = ui.ctx().input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        for file in dropped {
            if let Some(path) = file.path.filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.to_lowercase().as_str()))) {
                self.social.send_media(&key, Outgoing::Photo(path), None);
            }
        }
        let messages: Vec<Message> = self.social.chats.get(&key).map(|c| c.messages.clone()).unwrap_or_default();
        let me = self.roy_account.user_id().unwrap_or_default();
        egui::ScrollArea::vertical().id_salt(("channel-chat", &channel.id)).max_height((height - 70.).max(80.)).min_scrolled_height((height - 70.).max(80.)).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            if messages.is_empty() {
                ui.add_space(20.);
                ui.label(RichText::new(trf("This is the start of #{}.", &[&channel.name])).color(crate::skins::muted()));
            }
            let mut previous: Option<&Message> = None;
            for message in &messages {
                let sender = message.sender.clone().unwrap_or_else(|| Person { id: me.clone(), display_name: self.roy_account.display_name().to_owned(), ..Person::default() });
                let head = previous.is_none_or(|p| p.sender.as_ref().map(|s| &s.id) != Some(&sender.id) && !(p.mine && message.mine) || message.at - p.at > 300);
                ui.horizontal_top(|ui| {
                    let (slot, _) = ui.allocate_exact_size(egui::vec2(38., if head { 38. } else { 2. }), egui::Sense::hover());
                    if head {
                        super::friends_ui::paint_avatar_small(ui, slot, &sender, self.social.avatar_uri(&sender));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        if head {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&sender.display_name).bold());
                                let when = Local.timestamp_opt(message.at, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                                ui.label(RichText::new(when).small().color(crate::skins::muted()));
                            });
                        }
                        match &message.media {
                            Some(media) if media.expired => {
                                ui.label(RichText::new(if media.kind == "image" { tr("Photo expired") } else { tr("Voice message expired") }).color(crate::skins::muted()));
                            }
                            Some(media) if media.kind == "image" => {
                                let response = ui.scope(|ui| media_ui::single(ui, media)).response.interact(egui::Sense::click());
                                if response.clicked() && !media.pending {
                                    self.photo_view = Some(media_ui::PhotoView::of(&[media], Some(0)));
                                }
                            }
                            Some(media) => {
                                let response = egui::Frame::new().fill(crate::skins::overlay(18)).corner_radius(18).inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| media_ui::voice_bubble(ui, media, message.id)).response.interact(egui::Sense::click());
                                if response.clicked() && !media.pending {
                                    self.social.play_voice(&media.url);
                                }
                            }
                            None => {
                                let text = RichText::new(message.body.replace('\u{fe0f}', ""));
                                ui.add(egui::Label::new(if message.id < 0 { text.color(crate::skins::muted()) } else { text }).wrap());
                            }
                        }
                    });
                });
                if head {
                    ui.add_space(2.);
                }
                previous = Some(message);
            }
        });
        // The message box: photos, a voice message, or text.
        let mut send = false;
        let mut pick = false;
        let mut start = false;
        let mut recorded = Recorded::Going;
        let recording_here = self.recording.as_ref().is_some_and(|(chat, _)| *chat == key);
        let accent = ui.visuals().selection.bg_fill;
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if recording_here {
                recorded = self.recording_bar(ui, accent);
                return;
            }
            pick = media_ui::icon_button(ui, 38., tr("Send photos"), media_ui::photo_glyph).clicked();
            start = media_ui::icon_button(ui, 38., tr("Record a voice message"), media_ui::mic_glyph).clicked();
            egui::Frame::new().fill(ui.visuals().extreme_bg_color).corner_radius(22).inner_margin(egui::Margin::symmetric(16, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width() - 70.);
                let draft = &mut self.social.chats.entry(key.clone()).or_default().draft;
                let field = ui.add(egui::TextEdit::singleline(draft).id(egui::Id::new(("channel-input", &key))).frame(false).char_limit(1000)
                    .hint_text(trf("Message #{}", &[&channel.name])).desired_width(ui.available_width()));
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    send = true;
                    field.request_focus();
                }
            });
            let ready = self.social.chats.get(&key).is_some_and(|c| !c.draft.trim().is_empty());
            if ui.add_enabled(ready, egui::Button::new(RichText::new(tr("Send")).bold().color(ui.visuals().selection.stroke.color)).fill(accent).corner_radius(18)).clicked() {
                send = true;
            }
        });
        if send {
            self.social.send(&key);
        }
        if pick && let Some(paths) = rfd::FileDialog::new().add_filter("Pictures", &["jpg", "jpeg", "png", "webp"]).pick_files() {
            for path in paths {
                self.social.send_media(&key, Outgoing::Photo(path), None);
            }
        }
        if start {
            match super::voice::Recorder::start() {
                Ok(recorder) => self.recording = Some((key.clone(), recorder)),
                Err(error) => self.social.notice = Some((error, true)),
            }
        }
        match recorded {
            Recorded::Going => {}
            Recorded::Cancel => self.recording = None,
            Recorded::Send => {
                if let Some((_, recorder)) = self.recording.take() {
                    self.social.send_media(&key, Outgoing::Voice(recorder.finish()), None);
                }
            }
        }
        self.photo_viewer(ui.ctx());
    }

    /// A voice channel: the room's song, its queue and requests, a way to add music, and the channel's chat beside it.
    fn voice_view(&mut self, ui: &mut egui::Ui, group: &Group, channel: &Channel) {
        let joined = self.groups.room.as_ref().is_some_and(|r| r.channel == channel.id);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("🔊 {}", channel.name)).size(20.).bold());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let accent = ui.visuals().selection.bg_fill;
                if joined {
                    if ui.add(egui::Button::new(RichText::new(tr("Leave")).bold()).corner_radius(18).min_size(egui::vec2(90., 34.))).clicked() {
                        self.room_leave();
                    }
                } else if ui.add(egui::Button::new(RichText::new(tr("Join and listen")).bold().color(ui.visuals().selection.stroke.color)).fill(accent).corner_radius(18).min_size(egui::vec2(140., 34.))).clicked() {
                    self.room_join(&group.id, &channel.id);
                }
            });
        });
        ui.separator();
        let height = ui.available_height();
        let width = ui.available_width();
        let chat_width = if width > 900. { (width * 0.38).clamp(300., 420.) } else { 0. };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(width - chat_width - if chat_width > 0. { 12. } else { 0. }, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt(("room", &channel.id)).auto_shrink([false, false]).show(ui, |ui| {
                    if joined {
                        self.room_panel(ui);
                    } else {
                        ui.add_space(20.);
                        let inside = channel.voice.clone().unwrap_or_default();
                        if inside.is_empty() {
                            ui.label(RichText::new(tr("Nobody is listening here yet. Join to start the music: the first one in picks the songs.")).color(crate::skins::muted()));
                        } else {
                            ui.label(RichText::new(trf("{} listening now. Join to hear the same music in step.", &[&inside.len()])).color(crate::skins::muted()));
                        }
                    }
                });
            });
            if chat_width > 0. {
                ui.allocate_ui_with_layout(egui::vec2(chat_width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::Frame::new().fill(crate::skins::overlay(8)).corner_radius(12).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.label(RichText::new(tr("Chat")).bold());
                        self.channel_seen.insert(channel.id.clone(), channel.last);
                        self.channel_chat(ui, channel, height - 50.);
                    });
                });
            }
        });
    }

    fn room_panel(&mut self, ui: &mut egui::Ui) {
        let Some(room) = &self.groups.room else { return };
        let Some(state) = room.state.clone() else {
            ui.add_space(20.);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Joining…"));
            });
            return;
        };
        let me = self.roy_account.user_id().unwrap_or_default();
        let host = state.host.as_deref() == Some(me.as_str());
        let position = room.position();
        let host_name = state.members.iter().find(|m| Some(&m.person.id) == state.host.as_ref()).map(|m| m.person.display_name.clone())
            .or_else(|| state.host.is_some().then(|| tr("The host").to_owned())).unwrap_or_default();
        ui.add_space(8.);
        // Who hosts, and what happens if the host has stepped out.
        let line = if let Some(left) = state.host_left_at {
            let next = state.members.iter().find(|m| Some(&m.person.id) != state.host.as_ref()).map(|m| m.person.display_name.clone()).unwrap_or_else(|| tr("the next person").into());
            let wait = (left + state.grace - state.now_ms / 1000).max(0);
            trf("{} left, so the music is paused. If they are not back in {}, {} becomes the host.", &[&host_name, &(clock(wait as f64)), &next])
        } else if host {
            tr("You are the host: you pick the music for everyone here.").to_owned()
        } else {
            trf("{} is the host and picks the music. You can ask for songs.", &[&host_name])
        };
        ui.label(RichText::new(line).color(crate::skins::muted()));
        ui.add_space(10.);
        // The song playing in the room.
        egui::Frame::new().fill(crate::skins::overlay(12)).corner_radius(16).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match &state.track {
                Some(track) => {
                    ui.horizontal(|ui| {
                        let cover = track.cover.clone().unwrap_or_default();
                        if cover.is_empty() {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(96., 96.), egui::Sense::hover());
                            ui.painter().rect_filled(r, 12., crate::skins::overlay(20));
                        } else {
                            ui.add(egui::Image::new(cover).fit_to_exact_size(egui::vec2(96., 96.)).corner_radius(12));
                        }
                        ui.vertical(|ui| {
                            ui.add(egui::Label::new(RichText::new(&track.title).size(20.).bold()).truncate());
                            ui.add(egui::Label::new(RichText::new(&track.artist).color(crate::skins::muted())).truncate());
                            ui.add_space(8.);
                            let duration = if track.duration > 0. { track.duration } else { self.player["duration"].as_f64().unwrap_or(0.) };
                            let (bar, response) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(420.), 6.), egui::Sense::click());
                            ui.painter().rect_filled(bar, 3., crate::skins::overlay(40));
                            let done = if duration > 0. { (position / duration).clamp(0., 1.) as f32 } else { 0. };
                            ui.painter().rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * done, bar.height())), 3., crate::skins::text());
                            if host && response.clicked() && duration > 0. && let Some(at) = response.interact_pointer_pos() {
                                let to = ((at.x - bar.left()) / bar.width()).clamp(0., 1.) as f64 * duration;
                                self.groups.control("seek", &[], json!({"position_ms":(to * 1000.) as i64}));
                            }
                            ui.label(RichText::new(format!("{} / {}", clock(position), clock(duration))).small().color(crate::skins::muted()));
                            if host {
                                ui.horizontal(|ui| {
                                    let paused = state.paused_at_ms.is_some();
                                    if ui.button(if paused { tr("▶  Play") } else { tr("⏸  Pause") }).clicked() {
                                        self.groups.control(if paused { "resume" } else { "pause" }, &[], json!({}));
                                    }
                                    if ui.button(tr("⏭  Next")).clicked() {
                                        let fill = std::mem::take(&mut self.room_sync_state.fill);
                                        self.groups.control("next", &fill, json!({"current":track.id}));
                                    }
                                });
                            }
                        });
                    });
                }
                None => {
                    ui.label(RichText::new(if host { tr("Nothing is playing. Pick a song or a playlist below.") } else { tr("Nothing is playing yet.") }).color(crate::skins::muted()));
                }
            }
        });
        ui.add_space(12.);
        // Requests: the host accepts or turns them down; others see theirs waiting.
        if !state.requests.is_empty() {
            ui.label(RichText::new(if host { tr("Song requests") } else { tr("Your requests, waiting for the host") }).bold());
            for request in &state.requests {
                // The artist line says who asked.
                let mut shown = request.track.clone();
                shown.artist = trf("{}  ·  asked by {}", &[&shown.artist, &request.from.display_name]);
                let id = request.id;
                self.room_song(ui, &shown, None, |app, ui| {
                    if host {
                        if ui.add(Self::room_pill(tr("Decline"), false)).clicked() {
                            app.groups.answer(id, false);
                        }
                        if ui.add(Self::room_pill(tr("Accept"), true)).on_hover_text(tr("Add it to the queue")).clicked() {
                            app.groups.answer(id, true);
                        }
                    } else {
                        ui.label(RichText::new(tr("Waiting")).color(crate::skins::muted()));
                    }
                });
            }
            ui.add_space(10.);
        }
        // Up next.
        ui.label(RichText::new(trf("Up next · {}", &[&state.queue.len()])).bold());
        if state.queue.is_empty() {
            ui.label(RichText::new(tr("When the queue runs out, songs in the same style keep playing.")).small().color(crate::skins::muted()));
        }
        for (index, track) in state.queue.iter().enumerate().take(30) {
            self.room_song(ui, track, Some(index + 1), |app, ui| {
                if host && ui.add(Self::room_pill(tr("Remove"), false)).clicked() {
                    app.groups.control("remove", &[], json!({"index":index}));
                }
            });
        }
        if state.queue.len() > 30 {
            ui.label(RichText::new(trf("and {} more", &[&(state.queue.len() - 30)])).small().color(crate::skins::muted()));
        }
        ui.add_space(12.);
        self.room_add_music(ui, host);
        ui.add_space(12.);
        ui.label(RichText::new(trf("In the room · {}", &[&state.members.len()])).bold());
        for member in &state.members {
            ui.horizontal(|ui| {
                let (slot, _) = ui.allocate_exact_size(egui::vec2(26., 26.), egui::Sense::hover());
                super::friends_ui::paint_avatar_small(ui, slot, &member.person, self.social.avatar_uri(&member.person));
                ui.label(&member.person.display_name);
                if member.host {
                    ui.label(RichText::new(tr("♛ host")).small().color(GREEN));
                }
            });
        }
    }

    /// Search for songs or pick a playlist: the host plays them, everyone else asks for them.
    fn room_add_music(&mut self, ui: &mut egui::Ui, host: bool) {
        egui::Frame::new().fill(crate::skins::overlay(8)).corner_radius(16).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(if host { tr("Add music") } else { tr("Ask the host for a song") }).size(17.).bold());
            ui.label(RichText::new(if host { tr("Play a song now or line it up next. Everyone in the room hears it.") } else { tr("The host gets your request and can add it to the queue.") }).small().color(crate::skins::muted()));
            ui.add_space(10.);
            // A rounded search bar with its button inside.
            let mut go = false;
            egui::Frame::new().fill(crate::skins::overlay(16)).corner_radius(22).inner_margin(egui::Margin { left: 16, right: 6, top: 6, bottom: 6 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.room_query)
                            .hint_text(tr("Search for a song or an artist"))
                            .frame(false)
                            .font(egui::TextStyle::Body)
                            .desired_width((ui.available_width() - 104.).max(120.))
                            .margin(egui::Margin::symmetric(0, 6)),
                    );
                    go = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.room_searching {
                            ui.spinner();
                        } else if ui.add(Self::room_pill(tr("Search"), true)).clicked() {
                            go = true;
                        }
                    });
                });
            });
            if go && !self.room_query.trim().is_empty() {
                self.room_results.clear();
                self.room_searching = true;
                self.job("room-search", "music.search", json!({"query":self.room_query.trim(),"filter":"songs"}));
            }
            let results: Vec<RoomTrack> = self.room_results.iter().filter_map(room_track).take(10).collect();
            if !results.is_empty() {
                ui.add_space(8.);
                for song in &results {
                    let done = self.room_added.contains(&song.id);
                    self.room_song(ui, song, None, |app, ui| {
                        if done {
                            ui.label(RichText::new(if host { tr("Added") } else { tr("Asked") }).color(GREEN).strong());
                        } else if host {
                            if ui.add(Self::room_pill(tr("Queue"), false)).on_hover_text(tr("Play after the songs already queued")).clicked() {
                                app.groups.control("enqueue", std::slice::from_ref(song), json!({}));
                                app.room_added.insert(song.id.clone());
                            }
                            if ui.add(Self::room_pill(tr("Play"), true)).on_hover_text(tr("Play it now for everyone")).clicked() {
                                app.groups.control("play", std::slice::from_ref(song), json!({}));
                                app.room_added.insert(song.id.clone());
                            }
                        } else if ui.add(Self::room_pill(tr("Ask to play"), true)).clicked() {
                            app.groups.request_song(song);
                            app.room_added.insert(song.id.clone());
                        }
                    });
                }
            }
            if host {
                self.room_playlists(ui);
            }
        });
    }

    /// Your liked songs and playlists as cards, to play to the room or line up after what is queued.
    fn room_playlists(&mut self, ui: &mut egui::Ui) {
        let mut lists: Vec<(String, Vec<RoomTrack>)> = Vec::new();
        let mut add = |name: String, ids: &[String]| {
            let songs: Vec<RoomTrack> = ids.iter().filter_map(|id| self.library.tracks.get(id)).filter_map(room_track).take(200).collect();
            if !songs.is_empty() {
                lists.push((name, songs));
            }
        };
        add(tr("Liked songs").into(), &self.library.favorites);
        for playlist in self.library.ordered_playlists() {
            add(playlist.name.clone(), &playlist.tracks);
        }
        if lists.is_empty() {
            return;
        }
        ui.add_space(14.);
        ui.label(RichText::new(tr("From your library")).strong());
        ui.add_space(6.);
        egui::ScrollArea::horizontal().id_salt("room-playlists").show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.;
                for (name, songs) in &lists {
                    ui.allocate_ui_with_layout(egui::vec2(140., 0.), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(140.);
                        let (tile, _) = ui.allocate_exact_size(egui::vec2(140., 140.), egui::Sense::hover());
                        match songs.iter().find_map(|s| s.cover.clone()) {
                            Some(cover) if name != tr("Liked songs") => {
                                egui::Image::new(cover).corner_radius(12).paint_at(ui, tile);
                            }
                            _ => {
                                ui.painter().rect_filled(tile, 12., crate::skins::accent());
                                ui.painter().text(tile.center(), egui::Align2::CENTER_CENTER, tr("Liked"), egui::FontId::proportional(20.), crate::skins::shade(0));
                            }
                        }
                        ui.add_space(4.);
                        ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                        ui.label(RichText::new(trf("{} song{}", &[&songs.len(), &(if songs.len() == 1 { "" } else { "s" })])).small().color(crate::skins::muted()));
                        ui.horizontal(|ui| {
                            if ui.add(Self::room_pill(tr("Play"), true)).on_hover_text(tr("Play from the top for everyone")).clicked() {
                                self.groups.control("play", songs, json!({}));
                            }
                            if ui.add(Self::room_pill(tr("Queue"), false)).on_hover_text(tr("Line it up after the queue")).clicked() {
                                self.groups.control("enqueue", songs, json!({}));
                            }
                        });
                    });
                }
            });
        });
    }

    /// A rounded button: filled with the accent for the main action, quiet otherwise.
    fn room_pill(label: &str, primary: bool) -> egui::Button<'static> {
        let text = RichText::new(label.to_owned()).strong();
        let button = if primary {
            egui::Button::new(text.color(crate::skins::shade(0))).fill(crate::skins::accent())
        } else {
            egui::Button::new(text).fill(crate::skins::overlay(22))
        };
        button.corner_radius(16).min_size(egui::vec2(64., 30.))
    }

    /// One song in the room: its number, cover, title and artist, lit up under the pointer, with buttons at the end.
    fn room_song(&mut self, ui: &mut egui::Ui, song: &RoomTrack, number: Option<usize>, buttons: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let id = ui.id().with(("room-song", &song.id, number));
        let lit = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let shown = egui::Frame::new().fill(if lit { crate::skins::overlay(12) } else { Color32::TRANSPARENT }).corner_radius(10).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(n) = number {
                    ui.add_sized([20., 44.], egui::Label::new(RichText::new(n.to_string()).color(crate::skins::muted())));
                }
                let (tile, _) = ui.allocate_exact_size(egui::vec2(44., 44.), egui::Sense::hover());
                match &song.cover {
                    Some(cover) => egui::Image::new(cover.clone()).corner_radius(8).paint_at(ui, tile),
                    None => {
                        ui.painter().rect_filled(tile, 8., crate::skins::overlay(20));
                    }
                }
                ui.add_space(4.);
                let text_width = (ui.available_width() - 200.).max(80.);
                ui.allocate_ui_with_layout(egui::vec2(text_width, 44.), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(text_width);
                    ui.add_space(3.);
                    ui.add(egui::Label::new(RichText::new(&song.title).strong()).truncate());
                    ui.add(egui::Label::new(RichText::new(&song.artist).small().color(crate::skins::muted())).truncate());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| buttons(self, ui));
            });
        });
        let now = ui.rect_contains_pointer(shown.response.rect);
        if now != lit {
            ui.ctx().data_mut(|d| d.insert_temp(id, now));
            ui.ctx().request_repaint();
        }
    }

    // ---- the right panel ----

    pub(super) fn group_members_panel(&mut self, ui: &mut egui::Ui, group: &Group) {
        ui.add_space(14.);
        ui.horizontal(|ui| {
            ui.add_space(14.);
            ui.label(RichText::new(trf("Members · {}", &[&group.members.len()])).size(17.).bold());
        });
        ui.add_space(6.);
        let me = self.roy_account.user_id().unwrap_or_default();
        let members = group.members.clone();
        for member in &members {
            let friend = self.social.friend(&member.person.id).cloned();
            let online = friend.as_ref().map(|f| f.online).or((member.person.id == me).then_some(true));
            let line = if member.person.id == group.owner { (tr("Owner").to_owned(), GREEN) } else { (String::new(), crate::skins::muted()) };
            let (_, response) = self.person_row(ui, &format!("gm-{}", member.person.id), &member.person, online, line, false, 46., 0);
            if group.mine && member.person.id != me {
                response.context_menu(|ui| {
                    super::menu_style(ui);
                    if ui.button(tr("Remove from group")).clicked() {
                        self.groups.remove_member(&group.id, &member.person.id);
                        ui.close();
                    }
                });
            }
        }
        ui.add_space(10.);
        // Friends not in the group yet, to add.
        let outside: Vec<_> = self.social.friends.iter().filter(|f| members.iter().all(|m| m.person.id != f.person.id)).cloned().collect();
        if !outside.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(14.);
                ui.label(RichText::new(tr("ADD FRIENDS")).small().bold().color(crate::skins::muted()));
            });
            for friend in outside {
                ui.horizontal(|ui| {
                    ui.add_space(14.);
                    ui.add(egui::Label::new(&friend.person.display_name).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(10.);
                        if ui.small_button(tr("Add")).clicked() {
                            self.groups.add_member(&group.id, &friend.person.id);
                        }
                    });
                });
            }
        }
        ui.add_space(14.);
        ui.horizontal(|ui| {
            ui.add_space(14.);
            let label = if group.mine && group.members.len() <= 1 { tr("Delete group") } else { tr("Leave group") };
            if ui.add(egui::Button::new(RichText::new(label).color(Color32::from_rgb(255, 170, 178))).frame(false)).clicked() {
                if self.groups.room.as_ref().is_some_and(|r| r.group == group.id) {
                    self.room_leave();
                }
                if label == tr("Delete group") {
                    self.groups.delete(&group.id);
                } else {
                    self.groups.remove_member(&group.id, &me);
                }
                self.open_group = None;
                self.open_channel = None;
            }
        });
    }

    /// The small "new group" and "new channel" dialogs.
    pub(super) fn group_dialogs(&mut self, ctx: &egui::Context) {
        if self.group_form.open {
            let mut open = true;
            let mut create = false;
            egui::Window::new(tr("Create a group")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0., 0.)).open(&mut open).show(ctx, |ui| {
                ui.label(tr("Chat and listen together with friends. You can add people after it is made."));
                let field = ui.add(egui::TextEdit::singleline(&mut self.group_form.name).hint_text(tr("Group name")).desired_width(300.));
                field.request_focus();
                create = (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.button(tr("Create")).clicked();
            });
            if create && !self.group_form.name.trim().is_empty() {
                let name = self.group_form.name.trim().to_owned();
                self.groups.create(&name);
                self.group_form.open = false;
            } else if !open {
                self.group_form.open = false;
            }
        }
        if let Some((group, kind, mut name)) = self.channel_form.take() {
            let mut open = true;
            let mut create = false;
            egui::Window::new(if kind == "voice" { tr("New voice channel") } else { tr("New text channel") }).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0., 0.)).open(&mut open).show(ctx, |ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut name).hint_text(tr("Channel name")).desired_width(280.));
                field.request_focus();
                create = (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.button(tr("Create")).clicked();
            });
            if create && !name.trim().is_empty() {
                self.groups.add_channel(&group, &kind, name.trim());
            } else if open {
                self.channel_form = Some((group, kind, name));
            }
        }
    }
}
