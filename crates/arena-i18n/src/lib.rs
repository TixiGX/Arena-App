use arena_domain::Language;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Strings {
    pub app_title: String,
    pub disclaimer: String,
    pub nav_chat: String,
    pub nav_leaderboard: String,
    pub nav_history: String,
    pub nav_settings: String,
    pub api_key_label: String,
    pub save_key: String,
    pub delete_key: String,
    pub refresh_models: String,
    pub send: String,
    pub prompt_placeholder: String,
    pub privacy_notice_title: String,
    pub privacy_notice_body: String,
    pub privacy_notice_accept: String,
    pub leaderboard_info: String,
    pub open_leaderboard: String,
    pub open_keys_portal: String,
    pub settings_language: String,
    pub settings_theme: String,
    pub settings_text_scale: String,
    pub settings_reduced_motion: String,
    pub settings_high_contrast: String,
    pub export_data: String,
    pub wipe_data: String,
    pub empty_history: String,
    pub offline_warning: String,
}

pub fn load_strings(lang: Language) -> Strings {
    let raw = match lang {
        Language::It => include_str!("../locales/it.json"),
        Language::En => include_str!("../locales/en.json"),
    };
    serde_json::from_str(raw).expect("valid embedded locale json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_both_locales() {
        let it = load_strings(Language::It);
        let en = load_strings(Language::En);
        assert!(!it.disclaimer.is_empty());
        assert!(!en.disclaimer.is_empty());
    }
}
