//! Color picker playground: the extension's configuration (preset color,
//! hex text, disabled) on the real `ColorPicker`.
//!
//! Editing a strip writes the hex control back; editing the hex rebuilds
//! the picker state. The gallery supplies the English strings; the
//! component holds none.
use super::super::shell::fit_preview;
use super::prelude::*;

/// The picker's width, in design px: the strips fill it, as the slider
/// playground's track does.
const PICKER_WIDTH: f32 = 360.;
use std::rc::Rc;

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
        hue: s("Hue"),
        chroma: s("Chroma"),
        tone: s("Tone"),
        selected: s("Selected color"),
        number: Rc::new(|n| n.to_string().into()),
    }
}

/// A `#RRGGBB` text as opaque ARGB.
fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.trim().strip_prefix('#')?;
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
        let state = cx.new(|cx| ColorPickerState::new(labels(), wanted, window, cx));
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        holder.update(cx, |holder, _| *holder = Some(state.clone()));
        // Strip edits write the hex control back, through the borrowed
        // preview state: the setter would re-enter it while it updates.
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
    // The strips fill the picker's width, so it needs a definite one:
    // a fixed design width that scales down on narrow windows.
    let picker = div()
        .debug_selector(|| "playground-color-picker".into())
        .w(rem(PICKER_WIDTH))
        .child(ColorPicker::new("playground-color-picker", &state).disabled(disabled))
        .into_any_element();
    fit_preview(PICKER_WIDTH, picker, window)
}

fn code(config: &Config) -> String {
    let argb = parse_hex(&config.text("color")).unwrap_or(0xFF6750A4);
    let labels = "ColorPickerLabels {\n    hue: \"Hue\".into(),\n    chroma: \"Chroma\".into(),\n    tone: \"Tone\".into(),\n    selected: \"Selected color\".into(),\n    ..color_picker_labels()\n}";
    let state = chain(
        format!("ColorPickerState::new(labels, 0x{argb:08X}, window, cx)"),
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
        assert_eq!(parse_hex("0000FF"), None);
        assert_eq!(parse_hex("#FFF"), None);
        assert_eq!(format_hex(0xFFFF0000), "#FF0000");
    }

    #[gpui::test]
    fn every_scenario_renders_and_a_strip_writes_back(cx: &mut TestAppContext) {
        let (state, cx) = open(cx, &PLAYGROUND);
        every_scenario_renders(&state, cx, "playground-color-picker");
        cx.update(|window, cx| state.update(cx, |state, cx| state.reset(window, cx)));
        settle(cx);
        // Clicking the middle of the hue strip recolors the picker away
        // from red, and the hex control follows.
        scenario(&state, cx, "Brand red");
        let picker = rect(cx, "playground-color-picker");
        // The header (a 56dp swatch) plus one gap, then the middle of the
        // 48dp hue row: 88 of 224 design px down from the picker's top.
        // (The strips carry no test selector: the library builds without
        // cfg(test) under the gallery, so inner bounds stay internal.)
        let at = point(
            picker.center().x,
            picker.top() + picker.size.height * (88. / 224.),
        );
        cx.simulate_click(at, Modifiers::none());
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
        assert!(!code.contains(".disabled(true)"));
        config.set("disabled", Value::Bool(true));
        assert!(super::code(&config).contains(".disabled(true)"));
    }
}
