//! Language, theme and the screen during a workout. They belong to the phone, so they are available before sign-in and stay after it.

use fitness_contracts::{Language, Settings, Theme};

use crate::{CoreError, MobileCore, files};

const FILE: &str = "settings.json";

impl MobileCore {
    /// A missing or damaged file means "as the phone".
    #[must_use]
    pub fn settings(&self) -> Settings {
        let text = files::read(&self.0.dir.join(FILE)).ok().flatten();
        text.and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or(Settings {
            language: Language::System,
            theme: Theme::System,
            keep_screen_on: false,
        })
    }

    pub fn update_settings(&self, settings: Settings) -> Result<Settings, CoreError> {
        let text = serde_json::to_vec(&settings).map_err(|_| CoreError::Corrupt("settings"))?;
        files::write_whole(&self.0.dir.join(FILE), &text)?;
        Ok(settings)
    }
}
