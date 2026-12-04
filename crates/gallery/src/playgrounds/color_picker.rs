//! Color picker playground: the extension's configuration (preset color,
//! hex text, disabled) on the real `ColorPicker`.
//!
//! Editing a strip, a swatch or the hex field writes the hex control back;
//! editing the hex control rebuilds the picker state. The gallery supplies
//! the English strings; the component holds none.
use super::super::shell::fit_preview;
use super::prelude::*;
use std::rc::Rc;

/// The demo presets, like the application's palette.
const DEMO_PALETTE: [u32; 9] = [
    0xFF8E918F, 0xFF2196F3, 0xFF4CAF50, 0xFFFF0000, 0xFF9C27B0, 0xFF009688, 0xFFFF9800, 0xFF3F51B5,
    0xFFE91E63,
];

pub static PLAYGROUND: Playground = Playground {
    scenarios: &[
        Scenario {
            name: "Brand red",
            values: &[
                ("preset", Set::Option("Brand red")),
                ("color", Set::Text("#FF0000")),
            ],
        },
        Scenario {
            name: "Evening blue",
            values: &[
                ("preset", Set::Option("Evening blue")),
                ("color", Set::Text("#0000FF")),
            ],
        },
        Scenario {
            name: "Mint",
            values: &[
                ("preset", Set::Option("Mint")),
                ("color", Set::Text("#00FF00")),
            ],
        },
    ],
    sections: &[
        Section {
            title: "Appearance",
            controls: &[Control::Switch {
                id: "disabled",
                label: "Disabled",
                default: false,
            }],
        },
        Section {
            title: "Content",
            controls: &[
                Control::Select {
                    id: "preset",
                    label: "Color picker",
                    options: &["Default", "Brand red", "Evening blue", "Mint"],
                    default: 0,
                },
                Control::Text {
                    id: "color",
                    label: "Color",
                    default: "#6750A4",
                },
            ],
        },
    ],
    preview,
    code,
};

/// English picker strings.
fn labels() -> ColorPickerLabels {
    let s = SharedString::new_static;
    ColorPickerLabels {
        red: s("R"),
        green: s("G"),
        blue: s("B"),
        selected: s("Selected color"),
        palette: s("Color palette"),
        hexadecimal: s("Hexadecimal (#RRGGBB)"),
        number: Rc::new(|n| n.to_string().into()),
    }
}

/// A `#RRGGBB` text as opaque ARGB.
fn parse_hex(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16)
        .ok()
        .map(|rgb| 0xFF00_0000 | rgb)
}

fn format_hex(argb: u32) -> SharedString {
    ColorPickerState::hex(argb).into()
}

/// The picker's width, in design px: the strips fill it, as the slider
/// playground's track does.
const PICKER_WIDTH: f32 = 360.;

fn preview(
    config: &Config,
    preview: &mut Preview,
    window: &mut Window,
    cx: &mut Context<PlaygroundState>,
) -> AnyElement {
    let wanted = parse_hex(&config.text("color")).unwrap_or(0xFF6750A4);
    let disabled = config.bool("disabled");
    let holder = preview.local(
        "picker",
        window,
        cx,
        |_, _| None::<Entity<ColorPickerState>>,
    );
    let current = holder.read(cx).clone();
    let rebuild = preview.changed("color-build", (wanted, disabled)) || current.is_none();
    let state = if rebuild {
        let state = cx.new(|cx| ColorPickerState::new(labels(), &DEMO_PALETTE, wanted, window, cx));
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        holder.update(cx, |holder, _| *holder = Some(state.clone()));
        // Strip, swatch and hex edits write the hex control back, through
        // the borrowed preview state: the setter would re-enter it while
        // it updates.
        cx.subscribe_in(
            &state,
            window,
            move |state: &mut PlaygroundState, _, event: &ColorPickerEvent, window, cx| {
                let ColorPickerEvent::Change(argb) = *event;
                state.set_value("color", Value::Text(format_hex(argb)), window, cx);
            },
        )
        .detach();
        state
    } else {
        let state = current.expect("built above");
        if preview.changed("color-value", wanted) && state.read(cx).argb() != wanted {
            state.update(cx, |state, cx| state.set_argb(wanted, window, cx));
        }
        state
    };
    // The strips fill the picker's width, so it needs a definite one: a
    // fixed design width that scales down on narrow windows.
    let picker = div()
        .debug_selector(|| "playground-color-picker".into())
        .w(rem(PICKER_WIDTH))
        .child(ColorPicker::new("playground-color-picker", &state).disabled(disabled))
        .into_any_element();
    fit_preview(PICKER_WIDTH, picker, window)
}

fn code(config: &Config) -> String {
    let argb = parse_hex(&config.text("color")).unwrap_or(0xFF6750A4);
    let labels = "ColorPickerLabels {\n    red: \"R\".into(),\n    green: \"G\".into(),\n    blue: \"B\".into(),\n    selected: \"Selected color\".into(),\n    palette: \"Color palette\".into(),\n    hexadecimal: \"Hexadecimal (#RRGGBB)\".into(),\n    ..color_picker_labels()\n}";
    let palette = "[\n    0xFF8E918F, 0xFF2196F3, 0xFF4CAF50,\n    0xFFFF0000, 0xFF9C27B0, 0xFF009688,\n    0xFFFF9800, 0xFF3F51B5, 0xFFE91E63,\n]";
    let state = chain(
        format!("ColorPickerState::new(labels, &{palette}, 0x{argb:08X}, window, cx)"),
        [],
    );
    let picker = chain(
        "ColorPicker::new(\"color-picker\", &self.picker)",
        [(config.bool("disabled")).then(|| "disabled(true)".into())],
    );
    format!(
        "// Once, in the view's constructor:\nlet picker = cx.new(|cx| {{\n    let labels = {};\n    {}\n}});\n\n// In render:\n{picker}",
        indent(labels),
        indent(&state)
    )
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn hex_parses_six_digits_and_formats_uppercase() {
        assert_eq!(parse_hex("#FF0000"), Some(0xFFFF0000));
        assert_eq!(parse_hex("#00ff00"), Some(0xFF00FF00));
        assert_eq!(parse_hex("0000FF"), Some(0xFF0000FF));
        assert_eq!(parse_hex("FFF"), None);
        assert_eq!(parse_hex("#FFF"), None);
        assert_eq!(format_hex(0xFFFF0000), "#FF0000");
    }

    #[gpui::test]
    fn every_scenario_renders_and_a_strip_writes_back(cx: &mut TestAppContext) {
        let (state, cx) = open(cx, &PLAYGROUND);
        every_scenario_renders(&state, cx, "playground-color-picker");
        cx.update(|window, cx| state.update(cx, |state, cx| state.reset(window, cx)));
        settle(cx);
        // Clicking the middle of the red strip halves it, and the hex
        // control follows.
        scenario(&state, cx, "Brand red");
        let strip = rect(cx, "color-strip-red");
        cx.simulate_click(strip.center(), Modifiers::none());
        settle(cx);
        let hex = config(&state, cx).text("color");
        assert!(hex.starts_with('#'), "{hex}");
        assert_ne!(hex, "#FF0000", "the strip edit writes the hex back");
    }

    #[test]
    fn the_code_follows_the_configuration() {
        let mut config = Config::defaults(&PLAYGROUND);
        let code = super::code(&config);
        assert!(code.contains("ColorPickerState::new("), "{code}");
        assert!(code.contains("ColorPicker::new("), "{code}");
        assert!(code.contains("red: \"R\".into()"), "{code}");
        assert!(!code.contains(".disabled(true)"));
        config.set("disabled", Value::Bool(true));
        assert!(super::code(&config).contains(".disabled(true)"));
    }
}
