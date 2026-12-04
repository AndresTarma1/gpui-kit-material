//! Color picker: the application's HCT hue, chroma and tone picker with
//! a live swatch, and a live picker.
//!
//! The gallery supplies the English strings; the component holds none. This
//! picker is an application-requested addition in the style of the
//! pre-release Stepper: no Figma kit, md3.io or m3e reference specifies a
//! color picker. The color math is the ported material-color-utilities HCT;
//! interaction, keyboard and accessibility come from Base sliders.
use super::prelude::*;
use std::rc::Rc;

/// English picker strings.
fn color_labels() -> ColorPickerLabels {
    let s = SharedString::new_static;
    ColorPickerLabels {
        hue: s("Hue"),
        chroma: s("Chroma"),
        tone: s("Tone"),
        selected: s("Selected color"),
        number: Rc::new(|n| n.to_string().into()),
    }
}

/// The specimens' width, in design px: the strips fill the picker's
/// width, so each specimen needs a definite one. Boards wrap narrower
/// windows onto stacked groups.
const PICKER_WIDTH: f32 = 320.;

const PRESETS: [(u32, &str); 3] = [
    (0xFFFF0000, "Brand red"),
    (0xFF0000FF, "Evening blue"),
    (0xFF00FF00, "Mint"),
];

pub struct Page {
    specimens: [Entity<ColorPickerState>; 3],
    disabled: [Entity<ColorPickerState>; 3],
    live: Entity<ColorPickerState>,
    _observers: Vec<Subscription>,
}

impl GalleryPage for Page {
    const INFO: PageInfo = PageInfo {
        id: "color-picker",
        title: "Color picker",
        description: "Color pickers let users choose a color by hue, chroma and tone, with a swatch of the selected color.",
        guideline: Some("https://m3.material.io/styles/color/overview"),
    };

    fn new(_: PageCx, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut specimen =
            |argb: u32| cx.new(|cx| ColorPickerState::new(color_labels(), argb, window, cx));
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
        let live = cx.new(|cx| ColorPickerState::new(color_labels(), 0xFF6750A4, window, cx));
        let observers = [live.clone()]
            .into_iter()
            .map(|state| cx.observe(&state, |_, _, cx| cx.notify()))
            .collect();
        Self {
            specimens,
            disabled,
            live,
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
                .caption("Hue, chroma and tone")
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
        let hex = ColorPickerState::hex(self.live.read(cx).argb());
        spec::demo(
            "live-color",
            "Live color picker",
            spec::demo_row()
                .items_start()
                .child(
                    div()
                        .w(rem(PICKER_WIDTH))
                        .child(ColorPicker::new("live-color-picker", &self.live)),
                )
                .child(
                    accessible_text("color-result", hex)
                        .map(|text| spec::type_role(text, TypeRole::BodyLarge))
                        .text_color(color(ColorRole::ON_SURFACE_VARIANT)),
                ),
        )
        .into_any_element()
    }
}
