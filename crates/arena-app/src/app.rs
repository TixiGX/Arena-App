use arena_api::{ArenaApiClient, OFFICIAL_KEYS_URL, OFFICIAL_LEADERBOARD_URL};
use arena_domain::{
    AppSettings, ChatMessage, ChatSession, Language, ModelInfo, Role, ThemeMode, UserDataExport,
};
use arena_i18n::{load_strings, Strings};
use arena_storage::{delete_api_key, load_api_key, save_api_key, LocalStore};
use egui::{Color32, RichText};
use std::sync::mpsc::{self, Receiver, Sender};
use tokio::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Chat,
    Leaderboard,
    History,
    Settings,
}

enum BgEvent {
    ModelsLoaded(Result<Vec<ModelInfo>, String>),
    ChatReply(Result<String, String>),
}

pub struct ArenaClientApp {
    rt: Runtime,
    tx: Sender<BgEvent>,
    rx: Receiver<BgEvent>,
    api: Option<ArenaApiClient>,
    store: Option<LocalStore>,

    settings: AppSettings,
    strings: Strings,
    tab: Tab,

    api_key_input: String,
    has_saved_key: bool,
    models: Vec<ModelInfo>,
    selected_model: String,
    favorites: Vec<String>,
    sessions: Vec<ChatSession>,
    active_session_idx: Option<usize>,

    prompt_input: String,
    is_loading: bool,
    status_message: Option<String>,
    export_preview: Option<String>,
}

impl ArenaClientApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let rt = Runtime::new().expect("tokio runtime");
        let (tx, rx) = mpsc::channel();
        let store = LocalStore::default_os().ok();
        let loaded = store
            .as_ref()
            .and_then(|s| s.load_all().ok())
            .unwrap_or_default();

        let has_saved_key = load_api_key().ok().flatten().is_some();
        let strings = load_strings(loaded.settings.language);
        let api = ArenaApiClient::new_official().ok();

        let app = Self {
            rt,
            tx,
            rx,
            api,
            store,
            settings: loaded.settings,
            strings,
            tab: Tab::Chat,
            api_key_input: String::new(),
            has_saved_key,
            models: vec![ModelInfo {
                id: "coding-router-preview".to_string(),
                owned_by: Some("arena".to_string()),
            }],
            selected_model: "coding-router-preview".to_string(),
            favorites: loaded.favorites,
            sessions: loaded.sessions,
            active_session_idx: None,
            prompt_input: String::new(),
            is_loading: false,
            status_message: None,
            export_preview: None,
        };

        app.apply_visuals(&cc.egui_ctx);
        app
    }

    fn apply_visuals(&self, ctx: &egui::Context) {
        let mut visuals = match self.settings.theme {
            ThemeMode::Light => egui::Visuals::light(),
            ThemeMode::Dark => egui::Visuals::dark(),
            ThemeMode::System => egui::Visuals::dark(),
        };
        if self.settings.high_contrast {
            visuals.widgets.noninteractive.fg_stroke.color = Color32::WHITE;
        }
        ctx.set_visuals(visuals);
        ctx.set_pixels_per_point(self.settings.text_scale.clamp(0.85, 1.75));
        if self.settings.reduced_motion {
            ctx.style_mut(|s| s.animation_time = 0.0);
        }
    }

    fn persist(&self) {
        if let Some(store) = &self.store {
            let _ = store.save_all(&self.settings, &self.favorites, &self.sessions);
        }
    }

    fn poll_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.is_loading = false;
            match ev {
                BgEvent::ModelsLoaded(Ok(list)) => {
                    if !list.is_empty() {
                        self.selected_model = list[0].id.clone();
                        self.models = list;
                    }
                    self.status_message = None;
                }
                BgEvent::ModelsLoaded(Err(err)) | BgEvent::ChatReply(Err(err)) => {
                    self.status_message = Some(err);
                }
                BgEvent::ChatReply(Ok(reply)) => {
                    if let Some(idx) = self.active_session_idx {
                        if let Some(sess) = self.sessions.get_mut(idx) {
                            sess.messages.push(ChatMessage::new(Role::Assistant, reply));
                        }
                    }
                    self.persist();
                    self.status_message = None;
                }
            }
        }
    }

    fn trigger_refresh_models(&mut self) {
        let Some(api) = self.api.clone() else {
            return;
        };
        let Ok(Some(key)) = load_api_key() else {
            self.status_message = Some(self.strings.offline_warning.clone());
            return;
        };
        self.is_loading = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = api.list_models(&key).await.map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ModelsLoaded(res));
        });
    }

    fn trigger_send_prompt(&mut self) {
        if !self.settings.data_sharing_notice_accepted {
            return;
        }
        let Some(api) = self.api.clone() else {
            return;
        };
        let Ok(Some(key)) = load_api_key() else {
            self.status_message = Some(self.strings.offline_warning.clone());
            return;
        };

        let prompt = self.prompt_input.trim().to_string();
        if prompt.is_empty() {
            return;
        }

        if self.active_session_idx.is_none() {
            let title = prompt.chars().take(36).collect::<String>();
            self.sessions
                .push(ChatSession::new(title, self.selected_model.clone()));
            self.active_session_idx = Some(self.sessions.len() - 1);
        }
        if let Some(idx) = self.active_session_idx {
            self.sessions[idx]
                .messages
                .push(ChatMessage::new(Role::User, prompt.clone()));
        }
        self.prompt_input.clear();
        self.persist();

        self.is_loading = true;
        let model = self.selected_model.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = api
                .chat_completion(&key, &model, &prompt)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ChatReply(res));
        });
    }
}

impl eframe::App for ArenaClientApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        egui::TopBottomPanel::top("top_nav").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(&self.strings.app_title);
                ui.separator();
                ui.selectable_value(&mut self.tab, Tab::Chat, &self.strings.nav_chat);
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Leaderboard,
                    &self.strings.nav_leaderboard,
                );
                ui.selectable_value(&mut self.tab, Tab::History, &self.strings.nav_history);
                ui.selectable_value(&mut self.tab, Tab::Settings, &self.strings.nav_settings);
            });
            ui.label(RichText::new(&self.strings.disclaimer).small().weak());
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(msg) = &self.status_message {
                ui.colored_label(Color32::LIGHT_RED, msg);
                ui.separator();
            }
            if self.is_loading {
                ui.spinner();
            }

            match self.tab {
                Tab::Chat => self.render_chat(ui),
                Tab::Leaderboard => self.render_leaderboard(ui),
                Tab::History => self.render_history(ui),
                Tab::Settings => self.render_settings(ui, ctx),
            }
        });
    }
}

impl ArenaClientApp {
    fn render_chat(&mut self, ui: &mut egui::Ui) {
        if !self.has_saved_key {
            ui.colored_label(Color32::YELLOW, &self.strings.offline_warning);
        }

        if !self.settings.data_sharing_notice_accepted {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.strong(&self.strings.privacy_notice_title);
                ui.label(&self.strings.privacy_notice_body);
                if ui.button(&self.strings.privacy_notice_accept).clicked() {
                    self.settings.data_sharing_notice_accepted = true;
                    self.persist();
                }
            });
            ui.separator();
        }

        ui.horizontal(|ui| {
            egui::ComboBox::from_label("Model")
                .selected_text(&self.selected_model)
                .show_ui(ui, |ui| {
                    for m in &self.models {
                        ui.selectable_value(&mut self.selected_model, m.id.clone(), &m.id);
                    }
                });
            if ui.button(&self.strings.refresh_models).clicked() {
                self.trigger_refresh_models();
            }
        });

        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                if let Some(idx) = self.active_session_idx {
                    if let Some(sess) = self.sessions.get(idx) {
                        for msg in &sess.messages {
                            let prefix = match msg.role {
                                Role::User => "Tu: ",
                                Role::Assistant => "Modello: ",
                                Role::System => "Sistema: ",
                            };
                            ui.label(format!("{prefix}{}", msg.content));
                            ui.add_space(6.0);
                        }
                    }
                }
            });

        ui.separator();
        ui.add(
            egui::TextEdit::multiline(&mut self.prompt_input)
                .hint_text(&self.strings.prompt_placeholder)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(
                self.settings.data_sharing_notice_accepted && !self.is_loading,
                egui::Button::new(&self.strings.send),
            )
            .clicked()
        {
            self.trigger_send_prompt();
        }
    }

    fn render_leaderboard(&self, ui: &mut egui::Ui) {
        ui.label(&self.strings.leaderboard_info);
        ui.add_space(10.0);
        if ui.button(&self.strings.open_leaderboard).clicked() {
            let _ = open::that(OFFICIAL_LEADERBOARD_URL);
        }
        if ui.button(&self.strings.open_keys_portal).clicked() {
            let _ = open::that(OFFICIAL_KEYS_URL);
        }
    }

    fn render_history(&mut self, ui: &mut egui::Ui) {
        if self.sessions.is_empty() {
            ui.label(&self.strings.empty_history);
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (idx, sess) in self.sessions.iter().enumerate() {
                if ui
                    .button(format!("{} ({})", sess.title, sess.model_id))
                    .clicked()
                {
                    self.active_session_idx = Some(idx);
                    self.tab = Tab::Chat;
                }
            }
        });
    }

    fn render_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(&self.strings.api_key_label);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true));
            if ui.button(&self.strings.save_key).clicked() && !self.api_key_input.trim().is_empty()
            {
                if save_api_key(&self.api_key_input).is_ok() {
                    self.has_saved_key = true;
                    self.api_key_input.clear();
                }
            }
            if ui.button(&self.strings.delete_key).clicked() && delete_api_key().is_ok() {
                self.has_saved_key = false;
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(&self.strings.settings_language);
            if ui
                .selectable_value(&mut self.settings.language, Language::It, "Italiano")
                .clicked()
                || ui
                    .selectable_value(&mut self.settings.language, Language::En, "English")
                    .clicked()
            {
                self.strings = load_strings(self.settings.language);
                self.persist();
            }
        });

        ui.horizontal(|ui| {
            ui.label(&self.strings.settings_theme);
            if ui
                .selectable_value(&mut self.settings.theme, ThemeMode::Light, "Light")
                .clicked()
                || ui
                    .selectable_value(&mut self.settings.theme, ThemeMode::Dark, "Dark")
                    .clicked()
            {
                self.apply_visuals(ctx);
                self.persist();
            }
        });

        if ui
            .add(
                egui::Slider::new(&mut self.settings.text_scale, 0.85..=1.75)
                    .text(&self.strings.settings_text_scale),
            )
            .changed()
        {
            self.apply_visuals(ctx);
            self.persist();
        }

        if ui
            .checkbox(
                &mut self.settings.reduced_motion,
                &self.strings.settings_reduced_motion,
            )
            .changed()
        {
            self.apply_visuals(ctx);
            self.persist();
        }

        if ui
            .checkbox(
                &mut self.settings.high_contrast,
                &self.strings.settings_high_contrast,
            )
            .changed()
        {
            self.apply_visuals(ctx);
            self.persist();
        }

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(&self.strings.export_data).clicked() {
                let export = UserDataExport::new(
                    self.settings.clone(),
                    self.favorites.clone(),
                    self.sessions.clone(),
                );
                self.export_preview = export.to_json_pretty().ok();
            }
            if ui.button(&self.strings.wipe_data).clicked() {
                if let Some(store) = &self.store {
                    let _ = store.wipe_all();
                }
                self.sessions.clear();
                self.favorites.clear();
                self.active_session_idx = None;
                self.has_saved_key = false;
            }
        });

        if let Some(preview) = &self.export_preview {
            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                ui.monospace(preview);
            });
        }
    }
}
