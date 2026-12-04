//! Color picker: the application's RGB picker with a preview bar, presets,
//! channel sliders and a hex field, following its "Custom color" dialog,
//! and a live picker with reset and save actions.
//!
//! The gallery supplies the English strings; the component holds none. This
//! picker is an application-requested addition in the style of the
//! pre-release Stepper: no Figma kit, md3.io or m3e reference specifies a
//! color picker.
use super::prelude::*;
use std::rc::Rc;

/// English picker strings.
fn color_labels() -> ColorPickerLabels {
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

/// The demo presets, like the application's palette.
const DEMO_PALETTE: [u32; 9] = [
    0xFF8E918F, 0xFF2196F3, 0xFF4CAF50, 0xFFFF0000, 0xFF9C27B0, 0xFF009688, 0xFFFF9800, 0xFF3F51B5,
    0xFFE91E63,
];

const PRESETS: [(u32, &str); 3] = [
    (0xFFFF0000, "Brand red"),
    (0xFF0000FF, "Evening blue"),
    (0xFF00FF00, "Mint"),
];

/// The specimens' width, in design px: the strips fill the picker's width,
/// so each specimen needs a definite one. Boards wrap narrower windows onto
/// stacked groups.
const PICKER_WIDTH: f32 = 320.;

pub struct Page {
    specimens: [Entity<ColorPickerState>; 3],
    disabled: [Entity<ColorPickerState>; 3],
    live: Entity<ColorPickerState>,
    result: Option<SharedString>,
    _observers: Vec<Subscription>,
}

impl GalleryPage for Page {
    const INFO: PageInfo = PageInfo {
        id: "color-picker",
        title: "Color picker",
        description: "Color pickers let users choose a color from presets, channel sliders or a hex value, with a preview of the picked color.",
        guideline: Some("https://m3.material.io/styles/color/overview"),
    };

    fn new(_: PageCx, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut specimen =
            |argb: u32| cx.new(|cx| ColorPickerState::new(color_labels(), &[], argb, window, cx));
        let specimens = [
            specimen(PRESETS[0].0),
            specimen(PRESETS[1].0),
            specimen(PRESETS[2].0),
        ];
        let disabled = [
            specimen(PRESETS[0].0),
            specimen(PRESETS[1].0),
            specimen(PRESETS[2].0),
        ];
        let live = cx
            .new(|cx| ColorPickerState::new(color_labels(), &DEMO_PALETTE, 0xFFFF0000, window, cx));
        let observers = [live.clone()]
            .into_iter()
            .map(|state| cx.observe(&state, |_, _, cx| cx.notify()))
            .collect();
        Self {
            specimens,
            disabled,
            live,
            result: None,
            _observers: observers,
        }
    }

    fn row_count(&self, _: &Window) -> usize {
        2
    }

    fn interactive(&self, row: usize) -> bool {
        row == 1
    }

    fn render_row(&mut self, row: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if row == 0 {
            return board("color-specimens")
                .caption("Red, green and blue")
                .columns(2)
                .column_labels(["Enabled", "Disabled"])
                .row_labels(PRESETS.map(|(_, name)| name))
                .cells(
                    self.specimens
                        .iter()
                        .zip(self.disabled.iter())
                        .enumerate()
                        .flat_map(|(i, (enabled, disabled))| {
                            [
                                div()
                                    .w(rem(PICKER_WIDTH))
                                    .child(
                                        ColorPicker::new(("color-enabled", i), enabled)
                                            .preview_state(InteractionPreview::Enabled),
                                    )
                                    .into_any_element(),
                                div()
                                    .w(rem(PICKER_WIDTH))
                                    .child(
                                        ColorPicker::new(("color-disabled", i), disabled)
                                            .disabled(true)
                                            .preview_state(InteractionPreview::Disabled),
                                    )
                                    .into_any_element(),
                            ]
                        }),
                )
                .into_any_element();
        }
        let reset = cx.listener(|this: &mut Self, _: &ClickEvent, window, cx| {
            this.live.update(cx, |state, cx| {
                state.reset(window, cx);
            });
        });
        let save = cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
            this.result = Some(ColorPickerState::hex(this.live.read(cx).argb()).into());
            cx.notify();
        });
        let result = self
            .result
            .clone()
            .unwrap_or_else(|| "Nothing saved yet".into());
        spec::demo(
            "live-color",
            "Custom color",
            spec::demo_row()
                .items_start()
                .child(
                    div()
                        .w(rem(PICKER_WIDTH))
                        .child(ColorPicker::new("live-color-picker", &self.live)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(16.))
                        .child(
                            div()
                                .flex()
                                .gap(rem(8.))
                                .child(
                                    material_button("color-reset", ButtonVariant::Text)
                                        .child("Reset")
                                        .on_click(reset),
                                )
                                .child(
                                    material_button("color-save", ButtonVariant::Tonal)
                                        .child("Save")
                                        .on_click(save),
                                ),
                        )
                        .child(
                            accessible_text("color-result", result)
                                .map(|text| spec::type_role(text, TypeRole::BodyLarge))
                                .text_color(color(ColorRole::ON_SURFACE_VARIANT)),
                        ),
                ),
        )
        .into_any_element()
    }
}
