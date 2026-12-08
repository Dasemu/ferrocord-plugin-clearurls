//! ClearURLs for Ferrocord: strips tracking parameters from the links in
//! the messages you send. Pure (no network, no storage), declared with the
//! single `transform_outgoing` permission.

pub mod clean;
pub mod command;
pub mod rules;

use clean::Config;
use command::Lang;

/// Reads the settings (enabled, notify, rules). Missing values fall back to the
/// manifest defaults.
fn settings_from(
    get: impl Fn(&str) -> Option<ferrocord_plugin_sdk::abi::SettingValue>,
) -> (bool, bool, Config) {
    let text = |k: &str| {
        get(k)
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    let flag = |k: &str, d: bool| get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    (
        flag("enabled", true),
        flag("notify", true),
        Config::new(
            &text("extra_params"),
            &text("allowlist"),
            flag("clean_protected", false),
        ),
    )
}

use ferrocord_plugin_sdk::prelude::*;

#[derive(Default)]
pub struct ClearUrls {
    lang: Lang,
}

impl ClearUrls {
    fn settings() -> (bool, bool, Config) {
        settings_from(host::setting)
    }
}

impl Plugin for ClearUrls {
    fn load(&mut self, info: LoadInfo) {
        self.lang = Lang::from_locale(&info.locale);
    }

    fn transform_output(&mut self, input: TransformInput) -> TransformOutput {
        let (enabled, notify, cfg) = Self::settings();
        if !enabled {
            return TransformOutput::default();
        }
        match clean::clean_text_counted(&input.text, &cfg) {
            Some((text, n)) => TransformOutput {
                text: Some(text),
                notice: (notify && n > 0).then(|| command::notice(n, self.lang)),
            },
            None => TransformOutput::default(),
        }
    }

    fn command(&mut self, input: CommandInput) {
        if input.name != "clearurls" {
            return;
        }
        let (_, _, cfg) = Self::settings();
        let _ = host::toast(&command::reply(&input.args, &cfg, self.lang));
    }
}

register_plugin!(ClearUrls);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_uses_settings() {
        // On the host the recorder answers `get_setting` with nil: defaults.
        let mut p = ClearUrls::default();
        let out = p.transform_output(TransformInput {
            channel_id: 1,
            text: "see https://example.com/a?utm_source=x&id=2".into(),
        });
        assert_eq!(out.text.as_deref(), Some("see https://example.com/a?id=2"));
        assert_eq!(out.notice.as_deref(), Some("1 link cleaned"));
    }

    #[test]
    fn notice_counts_links_and_follows_locale() {
        let text = "a https://e.com/?utm_x=1 b https://e.com/ok c https://e.com/?fbclid=2";
        let mut p = ClearUrls::default();
        let out = p.transform_output(TransformInput {
            channel_id: 1,
            text: text.into(),
        });
        assert_eq!(out.notice.as_deref(), Some("2 links cleaned"));
        p.load(LoadInfo {
            locale: "es".into(),
            ..Default::default()
        });
        let out = p.transform_output(TransformInput {
            channel_id: 1,
            text: text.into(),
        });
        assert_eq!(out.notice.as_deref(), Some("2 enlaces limpiados"));
        // Nothing cleaned: no text and no notice.
        let out = p.transform_output(TransformInput {
            channel_id: 1,
            text: "https://e.com/ok".into(),
        });
        assert_eq!(out, TransformOutput::default());
    }

    #[test]
    fn locale_parsing() {
        assert_eq!(Lang::from_locale("es"), Lang::Es);
        assert_eq!(Lang::from_locale("es-ES"), Lang::Es);
        assert_eq!(Lang::from_locale("en"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }

    #[test]
    fn settings_defaults_and_values() {
        let none = |_: &str| None;
        let (en, _, cfg) = settings_from(none);
        assert!(en);
        assert!(settings_from(none).1, "notify defaults to on");
        assert_eq!(cfg, Config::default());
        let get = |k: &str| match k {
            "enabled" => Some(SettingValue::Bool(false)),
            "extra_params" => Some(SettingValue::Str("Ref, camp_*".into())),
            "allowlist" => Some(SettingValue::Str("Example.com".into())),
            "clean_protected" => Some(SettingValue::Bool(true)),
            "notify" => Some(SettingValue::Bool(false)),
            _ => None,
        };
        assert!(!settings_from(get).1);
        let (en, _, cfg) = settings_from(get);
        assert!(!en);
        assert_eq!(cfg.extra, ["ref", "camp_*"]);
        assert_eq!(cfg.allow, ["example.com"]);
        assert!(cfg.clean_protected);
    }

    #[test]
    fn command_toasts_the_result() {
        let mut p = ClearUrls::default();
        p.command(CommandInput {
            name: "clearurls".into(),
            args: "test https://youtu.be/abc?si=1".into(),
            ..Default::default()
        });
        p.load(LoadInfo {
            locale: "es".into(),
            ..Default::default()
        });
        p.command(CommandInput {
            name: "clearurls".into(),
            args: "test https://youtu.be/abc?si=1".into(),
            ..Default::default()
        });
        let calls = host::testing::take_calls();
        assert!(calls.iter().any(|(_, body)| {
            String::from_utf8_lossy(body).contains("Limpio: https://youtu.be/abc")
        }));
        assert!(calls.iter().any(|(op, body)| {
            *op == ferrocord_plugin_sdk::abi::op::TOAST
                && String::from_utf8_lossy(body).contains("https://youtu.be/abc")
        }));
    }
}
