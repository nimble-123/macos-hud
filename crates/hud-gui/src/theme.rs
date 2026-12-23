//! Colours of the window (`docs/DESIGN.md` §8).

use gpui::{Hsla, rgb, rgba};
use hud_application::settings::ThemePreference;

use crate::status::Status;

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    /// Dark; also the fallback.
    #[default]
    Dark,
    /// Light.
    Light,
}

impl Appearance {
    /// An explicit preference wins; `auto` follows macOS.
    pub(crate) fn resolve(preference: ThemePreference, system: Self) -> Self {
        match preference {
            ThemePreference::Auto => system,
            ThemePreference::Dark => Self::Dark,
            ThemePreference::Light => Self::Light,
        }
    }
}

/// Which calendar is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Activity {
    Ai,
    Git,
}

/// Raw colours; [`Palette`] holds them ready for GPUI.
struct Tokens {
    panel: u32,
    side: u32,
    raised: u32,
    line: u32,
    rule: u32,
    ink: u32,
    muted: u32,
    soft: u32,
    focus: u32,
    on_focus: u32,
    tint: u32,
    ok: u32,
    advisory: u32,
    caution: u32,
    warning: u32,
    /// With alpha.
    scrim: u32,
    /// Day without activity.
    empty_day: u32,
}

const DARK: Tokens = Tokens {
    panel: 0x16_1B22,
    side: 0x11_151B,
    raised: 0x1E_252E,
    line: 0x2B_333D,
    rule: 0x3A_424D,
    ink: 0xE6_E8E3,
    muted: 0xAE_B5BD,
    soft: 0x8F_98A3,
    focus: 0xE8_70C6,
    on_focus: 0x16_1B22,
    tint: 0x34_273A,
    ok: 0x5C_C98A,
    advisory: 0x4C_C0D6,
    caution: 0xE8_B23A,
    warning: 0xF0_675B,
    scrim: 0x080A_0D9E,
    empty_day: 0x2B_333D,
};

const LIGHT: Tokens = Tokens {
    panel: 0xF2_F3F1,
    side: 0xEA_ECE9,
    raised: 0xFB_FBFA,
    line: 0xD8_DBD6,
    rule: 0xC4_C8C2,
    ink: 0x1C_2128,
    muted: 0x47_505C,
    soft: 0x56_606B,
    focus: 0xB0_2A8A,
    on_focus: 0xFF_FFFF,
    tint: 0xEB_DBE6,
    ok: 0x24_774A,
    advisory: 0x13_738A,
    caution: 0x8F_6200,
    warning: 0xB4_2F25,
    scrim: 0x1C21_2861,
    empty_day: 0xC4_C8C2,
};

/// Colours for one appearance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Palette {
    pub(crate) panel: Hsla,
    pub(crate) side: Hsla,
    pub(crate) raised: Hsla,
    pub(crate) line: Hsla,
    pub(crate) rule: Hsla,
    pub(crate) ink: Hsla,
    pub(crate) muted: Hsla,
    pub(crate) soft: Hsla,
    pub(crate) focus: Hsla,
    pub(crate) on_focus: Hsla,
    pub(crate) tint: Hsla,
    pub(crate) scrim: Hsla,
    ok: Hsla,
    advisory: Hsla,
    caution: Hsla,
    warning: Hsla,
    ai_heat: [Hsla; 5],
    git_heat: [Hsla; 5],
}

impl Palette {
    pub(crate) fn new(appearance: Appearance) -> Self {
        let tokens = match appearance {
            Appearance::Dark => &DARK,
            Appearance::Light => &LIGHT,
        };
        let color = |value: u32| Hsla::from(rgb(value));
        Self {
            panel: color(tokens.panel),
            side: color(tokens.side),
            raised: color(tokens.raised),
            line: color(tokens.line),
            rule: color(tokens.rule),
            ink: color(tokens.ink),
            muted: color(tokens.muted),
            soft: color(tokens.soft),
            focus: color(tokens.focus),
            on_focus: color(tokens.on_focus),
            tint: color(tokens.tint),
            scrim: rgba(tokens.scrim).into(),
            ok: color(tokens.ok),
            advisory: color(tokens.advisory),
            caution: color(tokens.caution),
            warning: color(tokens.warning),
            ai_heat: heat(tokens, tokens.advisory),
            git_heat: heat(tokens, tokens.ok),
        }
    }

    pub(crate) fn status(&self, status: Status) -> Hsla {
        match status {
            Status::Ok => self.ok,
            Status::Advisory => self.advisory,
            Status::Caution => self.caution,
            Status::Warning => self.warning,
            Status::Neutral => self.muted,
        }
    }

    /// Colour of a calendar day; levels above 4 count as 4.
    pub(crate) fn heat(&self, activity: Activity, level: u8) -> Hsla {
        let ramp = match activity {
            Activity::Ai => &self.ai_heat,
            Activity::Git => &self.git_heat,
        };
        ramp[usize::from(level.min(4))]
    }
}

/// Four steps from the rule colour to `full`, after the colour of an empty day.
fn heat(tokens: &Tokens, full: u32) -> [Hsla; 5] {
    [0, 35, 60, 80, 100].map(|percent| {
        let value = if percent == 0 {
            tokens.empty_day
        } else {
            mix(tokens.rule, full, percent)
        };
        rgb(value).into()
    })
}

/// `percent` of `to` mixed into `from`, per channel.
fn mix(from: u32, to: u32, percent: u32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |mixed, shift| {
        let channel = |color: u32| color >> shift & 0xFF;
        let value = (channel(from) * (100 - percent) + channel(to) * percent + 50) / 100;
        mixed | value << shift
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relative luminance after WCAG 2.
    fn luminance(color: u32) -> f64 {
        let channel = |shift: u32| {
            let value = f64::from(color >> shift & 0xFF) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_colour_is_readable_on_every_surface() {
        for tokens in [&DARK, &LIGHT] {
            let texts = [
                tokens.ink,
                tokens.muted,
                tokens.soft,
                tokens.focus,
                tokens.ok,
                tokens.advisory,
                tokens.caution,
                tokens.warning,
            ];
            for text in texts {
                for surface in [tokens.panel, tokens.side, tokens.raised] {
                    let ratio = contrast(text, surface);
                    assert!(ratio >= 4.5, "{text:06X} on {surface:06X}: {ratio:.2}");
                }
            }
            assert!(contrast(tokens.on_focus, tokens.focus) >= 4.5);
        }
    }

    #[test]
    fn mix_keeps_the_ends() {
        assert_eq!(mix(0x10_2030, 0xA0_B0C0, 0), 0x10_2030);
        assert_eq!(mix(0x10_2030, 0xA0_B0C0, 100), 0xA0_B0C0);
    }
}
