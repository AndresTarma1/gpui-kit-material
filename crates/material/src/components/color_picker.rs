//! An M3 Expressive-style color picker: a preview bar, an optional preset
//! palette, RGB channel sliders and a hex field, following the
//! application's "Custom color" dialog.
//!
//! Reference: none. No Figma kit, md3.io or m3e reference specifies a color
//! picker; this is an application-requested addition in the style of the
//! pre-release Stepper, kept honest here and in COVERAGE.md. Each channel
//! is a real [`MaterialSlider`](super::MaterialSlider) in XSmall with a
//! solid caller rail, so interaction, keyboard, focus, the value bubble
//! and accessibility are the slider's own.
use super::interaction::ButtonFocusRing;
use super::text::type_style;
use super::{InteractionPreview, MaterialSlider, SliderSize, TextField};
use crate::{
    color::ColorRole,
    theme::color,
    tokens::{
        shape::RADIUS_LARGE,
        state,
        typography::{TypeRole, rem},
    },
};
use gpui::{prelude::*, *};
use gpui_base::Button;
use gpui_base::input::{InputContent, InputEvent, InputState};
use gpui_base::slider::{SliderEvent, SliderState, SliderValue};
use std::rc::Rc;

type Format = Rc<dyn Fn(u32) -> SharedString>;

/// Channel bounds in the sliders' units: one byte per channel.
const CHANNEL_MAX: f32 = 255.;
/// Row geometry, in design px. Rows stay 48dp tall for touch; each strip is
/// a real XSmall Material slider, whose 16dp rail is the strip.
const ROW_H: f32 = 48.;
/// The preview bar and the palette swatches, in design px.
const PREVIEW_H: f32 = 64.;
const SWATCH: f32 = 40.;

/// Every caller-supplied string of a color picker. The component holds none:
/// channel names, the palette section and the hex field come from the
/// caller, channel numbers through `number`; the hex readout is always
/// `#RRGGBB`.
#[derive(Clone)]
pub struct ColorPickerLabels {
    /// Accessible name of the red channel, e.g. "R".
    pub red: SharedString,
    /// Accessible name of the green channel, e.g. "G".
    pub green: SharedString,
    /// Accessible name of the blue channel, e.g. "B".
    pub blue: SharedString,
    /// Accessible name of the preview bar showing the picked color.
    pub selected: SharedString,
    /// The palette section's label, e.g. "Color palette".
    pub palette: SharedString,
    /// The hex field's label, e.g. "Hexadecimal (#RRGGBB)".
    pub hexadecimal: SharedString,
    /// A channel value ("255", "0").
    pub number: Format,
}

/// Which channel of the picker, for channel access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorChannel {
    Red,
    Green,
    Blue,
}

impl ColorChannel {
    fn index(self) -> usize {
        match self {
            ColorChannel::Red => 0,
            ColorChannel::Green => 1,
            ColorChannel::Blue => 2,
        }
    }
}

/// The red, green and blue bytes of an opaque ARGB color.
fn rgb_of(argb: u32) -> (u8, u8, u8) {
    (
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

/// Opaque ARGB from red, green and blue bytes.
fn argb_of((r, g, b): (u8, u8, u8)) -> u32 {
    0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// A 32-bit color as an opaque sRGB quad.
fn rgba_of(argb: u32) -> Rgba {
    let (r, g, b) = rgb_of(argb);
    Rgba {
        r: f32::from(r) / 255.,
        g: f32::from(g) / 255.,
        b: f32::from(b) / 255.,
        a: 1.,
    }
}

/// `value` as `#RRGGBB`.
fn hex_of(argb: u32) -> String {
    format!("#{:06X}", argb & 0x00FF_FFFF)
}

/// White or black text over the preview bar, by relative luminance.
fn preview_ink(argb: u32) -> Rgba {
    let byte = |shift: u32| ((argb >> shift) & 0xFF) as f32 / 255.;
    let luminance = 0.299 * byte(16) + 0.587 * byte(8) + 0.114 * byte(0);
    if luminance > 0.5 {
        Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 1.,
        }
    } else {
        Rgba {
            r: 1.,
            g: 1.,
            b: 1.,
            a: 1.,
        }
    }
}

/// A color picker's state: three channel slider states and a hex field (the
/// interaction sources of truth), the preset palette, and the last emitted
/// ARGB. Create it with `cx.new` and hand it to [`ColorPicker`].
pub struct ColorPickerState {
    labels: Rc<ColorPickerLabels>,
    initial: u32,
    current: u32,
    channels: [Entity<SliderState>; 3],
    hex: Entity<InputState>,
    palette: Vec<u32>,
    swatches: Vec<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

/// Emitted whenever the picked color actually changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPickerEvent {
    Change(u32),
}

impl EventEmitter<ColorPickerEvent> for ColorPickerState {}

impl ColorPickerState {
    /// A picker starting at `argb`, with caller-owned strings in `labels`
    /// and preset colors in `palette` (empty hides the palette section).
    pub fn new(
        labels: ColorPickerLabels,
        palette: &[u32],
        argb: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (r, g, b) = rgb_of(argb);
        let hex = cx.new(|cx| InputState::new(window, cx).default_value(hex_of(argb)));
        let mut channel = |value: u8| {
            cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(CHANNEL_MAX)
                    .step(1.)
                    .default_value(SliderValue::from(f32::from(value)))
            })
        };
        let mut state = Self {
            labels: Rc::new(labels),
            initial: argb,
            current: argb,
            channels: [channel(r), channel(g), channel(b)],
            hex,
            palette: palette.to_vec(),
            swatches: palette.iter().map(|_| cx.focus_handle()).collect(),
            _subscriptions: Vec::new(),
        };
        for channel in [&state.channels[0], &state.channels[1], &state.channels[2]] {
            let subscription = cx.subscribe_in(
                channel,
                window,
                |this, _, event: &SliderEvent, window, cx| {
                    if matches!(event, SliderEvent::Change(_) | SliderEvent::Release(_)) {
                        this.sync(window, cx);
                    }
                },
            );
            state._subscriptions.push(subscription);
        }
        let hex_field = state.hex.clone();
        let hex_subscription = cx.subscribe_in(
            &hex_field,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.hex.read(cx).value();
                    this.apply_hex(text.as_ref(), window, cx);
                }
            },
        );
        state._subscriptions.push(hex_subscription);
        state
    }

    /// Recompute the color from the channels, emitting only on change and
    /// keeping the hex field on the normalized value.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.computed(cx);
        if next != self.current {
            self.current = next;
            self.hex.update(cx, |field, cx| {
                field.set_value(InputContent::new(hex_of(next)), window, cx)
            });
            cx.emit(ColorPickerEvent::Change(next));
            cx.notify();
        }
    }

    fn computed(&self, cx: &App) -> u32 {
        let byte = |channel: &Entity<SliderState>| {
            channel.read(cx).value().start().clamp(0., CHANNEL_MAX) as u8
        };
        argb_of((
            byte(&self.channels[0]),
            byte(&self.channels[1]),
            byte(&self.channels[2]),
        ))
    }

    /// Choose `argb`, moving every channel and the hex field to match it.
    pub fn set_argb(&mut self, argb: u32, window: &mut Window, cx: &mut Context<Self>) {
        let (r, g, b) = rgb_of(argb);
        for (channel, byte) in self.channels.iter().zip([r, g, b]) {
            channel.update(cx, |s, cx| {
                s.set_value(SliderValue::from(f32::from(byte)), window, cx)
            });
        }
        self.sync(window, cx);
    }

    /// Apply typed hex: a valid `#RRGGBB` picks its color, anything else
    /// keeps the field as a draft.
    fn apply_hex(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(argb) = parse_hex(text) {
            self.set_argb(argb, window, cx);
        }
    }

    /// Back to the color the picker started with, emitting if it changed.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let initial = self.initial;
        self.set_argb(initial, window, cx);
    }

    /// The picked color as opaque ARGB.
    pub fn argb(&self) -> u32 {
        self.current
    }

    /// The picked color as red, green and blue bytes.
    pub fn rgb(&self) -> (u8, u8, u8) {
        rgb_of(self.current)
    }

    /// The picked color as `#RRGGBB`.
    pub fn hex(argb: u32) -> String {
        hex_of(argb)
    }

    /// A channel's slider state, for reading values in tests and galleries.
    pub fn channel(&self, channel: ColorChannel) -> &Entity<SliderState> {
        &self.channels[channel.index()]
    }

    /// The hex field's input state, for reading and driving it in tests.
    pub fn hex_input(&self) -> &Entity<InputState> {
        &self.hex
    }
}

/// A `#RRGGBB` text (with or without the hash, either case) as opaque ARGB.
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

/// One channel row: the caller's name and number around a real XSmall
/// Material slider whose solid rail is the channel at its current value.
/// The slider owns interaction, focus, keyboard, the value bubble and
/// accessibility; the rail only colors it.
#[allow(clippy::too_many_arguments)]
fn channel_row(
    name: &'static str,
    bar: &Entity<SliderState>,
    label: SharedString,
    value: SharedString,
    rail: Rgba,
    live: bool,
    disabled: bool,
    preview: Option<InteractionPreview>,
) -> AnyElement {
    let ink = if live {
        color(ColorRole::ON_SURFACE_VARIANT)
    } else {
        state::disabled(color(ColorRole::ON_SURFACE_VARIANT))
    };
    let value_ink = if live {
        color(ColorRole::ON_SURFACE)
    } else {
        state::disabled(color(ColorRole::ON_SURFACE))
    };
    div()
        .flex()
        .items_center()
        .h(rem(ROW_H))
        .gap(rem(12.))
        .child(
            div()
                .w(rem(24.))
                .flex_shrink_0()
                .text_color(ink)
                .map(|d| type_style(d, TypeRole::LabelLarge))
                .child(label.clone()),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .debug_selector(move || name.into())
                .child(
                    MaterialSlider::new(bar, label)
                        .size(SliderSize::XSmall)
                        .track_colors(rail, rail)
                        .disabled(disabled)
                        .when_some(preview, |slider, state| slider.preview_state(state)),
                ),
        )
        .child(
            div()
                .w(rem(48.))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .text_color(value_ink)
                .map(|d| type_style(d, TypeRole::LabelLarge))
                .child(value),
        )
        .into_any_element()
}

/// One preset swatch: a circle of the preset color with a primary ring when
/// it is the picked color. A real button, so pointer, Enter, Space, focus
/// and its name are the button's own.
#[allow(clippy::too_many_arguments)]
fn preset_swatch(
    index: usize,
    preset: u32,
    selected: bool,
    focus: FocusHandle,
    picker: &Entity<ColorPickerState>,
    live: bool,
    window: &mut Window,
) -> AnyElement {
    let id =
        ElementId::Name(format!("color-swatch-{}-{index}", picker.entity_id().as_u64()).into());
    let dot = div()
        .size(rem(SWATCH))
        .rounded_full()
        .bg(rgba_of(preset))
        .border(rem(if selected { 2. } else { 1. }))
        .border_color(if selected {
            color(ColorRole::PRIMARY)
        } else {
            color(ColorRole::OUTLINE_VARIANT)
        })
        .when(!live, |dot| dot.opacity(state::DISABLED_CONTENT));
    let mut button = Button::new(id)
        .when(cfg!(test), |button| {
            button.debug_selector(move || format!("color-swatch-{index}"))
        })
        .accessibility_label(ColorPickerState::hex(preset))
        .disabled(!live)
        .tab_stop(live)
        .child(dot);
    if live {
        let select = preset;
        button = button
            .track_focus(&focus)
            .cursor_pointer()
            .on_click(
                window.listener_for(picker, move |picker, _: &ClickEvent, window, cx| {
                    picker.set_argb(select, window, cx);
                }),
            );
    }
    ButtonFocusRing::resolved(button, live && focus.is_focused(window), rem(SWATCH / 2.))
        .into_any_element()
}

/// A color picker: a preview bar with its hex value, an optional preset
/// palette, red, green and blue channel sliders, and a hex field.
/// Controlled: the caller owns the [`ColorPickerState`]; edits emit
/// [`ColorPickerEvent::Change`].
#[derive(gpui::IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    state: Entity<ColorPickerState>,
    disabled: bool,
    preview: Option<InteractionPreview>,
}

impl ColorPicker {
    /// `state` supplies the color and the palette; the picker never holds
    /// one itself.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            disabled: false,
            preview: None,
        }
    }

    /// Draw disabled, without interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Render a fixed interaction state as a specimen.
    pub fn preview_state(mut self, state: InteractionPreview) -> Self {
        self.preview = Some(state);
        self
    }
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let s = self.state.read(cx);
        let labels = s.labels.clone();
        let argb = s.current;
        let live = self.preview.is_none() && !self.disabled;
        let hex = ColorPickerState::hex(argb);
        let (r, g, b) = rgb_of(argb);
        let values = [u32::from(r), u32::from(g), u32::from(b)];
        let names = [
            labels.red.clone(),
            labels.green.clone(),
            labels.blue.clone(),
        ];
        let kinds = [ColorChannel::Red, ColorChannel::Green, ColorChannel::Blue];
        let states = [
            s.channels[0].clone(),
            s.channels[1].clone(),
            s.channels[2].clone(),
        ];
        let rails = [
            Rgba {
                r: f32::from(r) / 255.,
                g: 0.,
                b: 0.,
                a: 1.,
            },
            Rgba {
                r: 0.,
                g: f32::from(g) / 255.,
                b: 0.,
                a: 1.,
            },
            Rgba {
                r: 0.,
                g: 0.,
                b: f32::from(b) / 255.,
                a: 1.,
            },
        ];
        let mut rows = Vec::with_capacity(3);
        for i in 0..3 {
            rows.push(channel_row(
                match kinds[i] {
                    ColorChannel::Red => "color-strip-red",
                    ColorChannel::Green => "color-strip-green",
                    ColorChannel::Blue => "color-strip-blue",
                },
                &states[i],
                names[i].clone(),
                (labels.number)(values[i]),
                rails[i],
                live,
                self.disabled,
                self.preview,
            ));
        }
        let preview = div()
            .id((self.id.clone(), "preview"))
            .w_full()
            .h(rem(PREVIEW_H))
            .rounded(rem(f32::from(RADIUS_LARGE)))
            .bg(rgba_of(argb))
            .role(Role::Image)
            .aria_label(labels.selected.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_color(preview_ink(argb))
                    .map(|d| type_style(d, TypeRole::TitleLarge))
                    .child(hex.clone()),
            )
            .when(!live, |bar| bar.opacity(state::DISABLED_CONTENT));
        let palette = (!s.palette.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(rem(8.))
                .child(
                    div()
                        .text_color(if live {
                            color(ColorRole::ON_SURFACE_VARIANT)
                        } else {
                            state::disabled(color(ColorRole::ON_SURFACE_VARIANT))
                        })
                        .map(|d| type_style(d, TypeRole::LabelLarge))
                        .child(labels.palette.clone()),
                )
                .child(div().flex().flex_wrap().gap(rem(12.)).children(
                    s.palette.iter().zip(s.swatches.iter()).enumerate().map(
                        |(i, (&preset, focus))| {
                            preset_swatch(
                                i,
                                preset,
                                preset == argb,
                                focus.clone(),
                                &self.state,
                                live,
                                window,
                            )
                        },
                    ),
                ))
        });
        let draft = s.hex.read(cx).value();
        let hex_invalid = parse_hex(draft.as_ref()).is_none() && !draft.trim().is_empty();
        let mut hex_field = TextField::new((self.id.clone(), "hex"), &s.hex)
            .outlined()
            .label(labels.hexadecimal.clone())
            .w_full()
            .error(hex_invalid)
            .disabled(!live);
        if let Some(state) = self.preview {
            hex_field = hex_field.preview_state(state);
        }
        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .gap(rem(16.))
            .child(preview)
            .children(palette)
            .children(rows)
            .child(hex_field)
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "color_picker_tests.rs"]
mod tests;
