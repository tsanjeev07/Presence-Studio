use crate::storage::PresenceData;
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct RpcManager {
    client: Option<DiscordIpcClient>,
    current_app_id: String,
    pub connected: bool,
    pub paused: bool,
}

impl RpcManager {
    pub fn new() -> Self {
        Self {
            client: None,
            current_app_id: String::new(),
            connected: false,
            paused: false,
        }
    }

    pub fn connect(&mut self, app_id: &str) -> Result<(), String> {
        let app_id = app_id.trim();
        if app_id.is_empty() {
            return Err("Discord Application ID is required.".into());
        }

        if self.connected && self.current_app_id == app_id {
            return Ok(());
        }

        self.disconnect();

        let mut client = DiscordIpcClient::new(app_id);
        client
            .connect()
            .map_err(|e| format!("Could not connect to Discord desktop app: {e}"))?;

        self.client = Some(client);
        self.current_app_id = app_id.to_string();
        self.connected = true;
        Ok(())
    }

    fn build_activity(data: &PresenceData) -> activity::Activity<'_> {
        let kind = match data.activity_type.as_str() {
            "listening" => activity::ActivityType::Listening,
            "watching" => activity::ActivityType::Watching,
            "competing" => activity::ActivityType::Competing,
            _ => activity::ActivityType::Playing,
        };

        let mut act = activity::Activity::new().activity_type(kind);

        if !data.details.trim().is_empty() {
            act = act.details(data.details.trim());
        }
        if !data.state.trim().is_empty() {
            act = act.state(data.state.trim());
        }

        // Party / Squad Size (e.g. 2 of 4)
        if let (Some(size), Some(max)) = (data.party_size, data.party_max) {
            if size > 0 && max >= size {
                act = act.party(
                    activity::Party::new()
                        .id("presence-studio-party")
                        .size([size, max]),
                );
            }
        }

        // Timestamps
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;

        match data.timer_mode.as_str() {
            "elapsed" => {
                act = act.timestamps(activity::Timestamps::new().start(now));
            }
            "countdown" => {
                let end = now + (data.countdown_minutes.max(1) as i64 * 60);
                act = act.timestamps(activity::Timestamps::new().end(end));
            }
            _ => {}
        }

        // Images (accepts asset keys OR direct external image/GIF URLs)
        let mut assets = activity::Assets::new();
        let mut has_assets = false;

        if !data.large_image.trim().is_empty() {
            assets = assets.large_image(data.large_image.trim());
            has_assets = true;
            if !data.large_text.trim().is_empty() {
                assets = assets.large_text(data.large_text.trim());
            }
        }
        if !data.small_image.trim().is_empty() {
            assets = assets.small_image(data.small_image.trim());
            has_assets = true;
            if !data.small_text.trim().is_empty() {
                assets = assets.small_text(data.small_text.trim());
            }
        }
        if has_assets {
            act = act.assets(assets);
        }

        // Buttons (Discord allows up to 2 clickable buttons)
        let mut buttons = Vec::new();
        for btn in [&data.button1, &data.button2] {
            let label = btn.label.trim();
            let url = btn.url.trim();
            if !label.is_empty() && (url.starts_with("http://") || url.starts_with("https://")) {
                buttons.push(activity::Button::new(label, url));
            }
        }
        if !buttons.is_empty() {
            act = act.buttons(buttons);
        }

        act
    }

    pub fn set_presence(&mut self, app_id: &str, data: &PresenceData) -> Result<(), String> {
        if self.paused {
            return Ok(());
        }

        self.connect(app_id)?;

        let payload = Self::build_activity(data);
        let send_res = self
            .client
            .as_mut()
            .ok_or("Discord IPC client missing")?
            .set_activity(payload);

        // If Discord restarted in the background, reconnect once and retry
        if send_res.is_err() {
            self.connected = false;
            self.connect(app_id)?;
            let retry_payload = Self::build_activity(data);
            self.client
                .as_mut()
                .ok_or("Discord IPC client missing")?
                .set_activity(retry_payload)
                .map_err(|e| format!("Failed to update Rich Presence: {e}"))?;
        }

        Ok(())
    }

    pub fn clear(&mut self) {
        if let Some(client) = self.client.as_mut() {
            let _ = client.clear_activity();
        }
    }

    pub fn disconnect(&mut self) {
        if let Some(mut client) = self.client.take() {
            let _ = client.close();
        }
        self.connected = false;
        self.current_app_id.clear();
    }
}
