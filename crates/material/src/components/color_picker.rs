//! An M3 Expressive-style color picker: HCT hue, chroma and tone strips with
//! a live swatch, built on GPUI Base sliders.
//!
//! Reference: none. No Figma kit, md3.io or m3e reference specifies a color
//! picker; this is an application-requested addition in the style of the
//! pre-release Stepper, kept honest here and in COVERAGE.md. The color math
//! is the ported material-color-utilities HCT in gpui-kit-material-color,
//! and interaction, keyboard and accessibility come from Base sliders, the
//! same way the Material slider builds on them.
use super::InteractionPreview;
use super::interaction::ButtonFocusRing;
use super::text::type_style;
use crate::{
    color::{ColorRole, dynamic::Hct},
    theme::color,
    tokens::{
        shape::RADIUS_MEDIUM,
        state,
        typography::{TypeRole, rem},
    },
};
use gpui::{prelude::*, *};
use gpui_base::slider::{
    Slider, SliderEvent, SliderIndicator, SliderState, SliderTrack, SliderValue,
};
use std::rc::Rc;

type Format = Rc<dyn Fn(u32) -> SharedString>;

/// Hue degrees, chroma and tone bounds, in the units the sliders use.
const HUE_MAX: f64 = 360.;
const CHROMA_MAX: f64 = 120.;
const TONE_MAX: f64 = 100.;
/// The hue strip's fixed chroma and tone: vivid mid colors so every hue reads.
const HUE_STRIP_CHROMA: f64 = 100.;
const HUE_STRIP_TONE: f64 = 70.;
/// Strip and thumb geometry, in design px. Rows stay 48dp tall for touch.
const ROW_H: f32 = 48.;
const STRIP_HEIGHT: f32 = 16.;
const THUMB: f32 = 24.;
const SWATCH: f32 = 56.;
/// Segment counts: one painted quad per step, rounded only at the ends.
const HUE_STOPS: usize = 96;
const CHROMA_STOPS: usize = 48;
const TONE_STOPS: usize = 40;

/// Every caller-supplied string of a color picker. The component holds none:
/// channel names and the swatch label come from the caller, channel numbers
/// through `number`; the hex readout is always `#RRGGBB`.
#[derive(Clone)]
pub struct ColorPickerLabels {
    /// Accessible name of the hue strip, e.g. "Hue".
    pub hue: SharedString,
    /// Accessible name of the chroma strip, e.g. "Chroma".
    pub chroma: SharedString,
    /// Accessible name of the tone strip, e.g. "Tone".
    pub tone: SharedString,
    /// Accessible name of the selected-color swatch.
    pub selected: SharedString,
    /// A channel value ("214", "48").
    pub number: Format,
}

/// Which strip of the picker, for channel and focus access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorChannel {
    Hue,
    Chroma,
    Tone,
}

impl ColorChannel {
    fn index(self) -> usize {
        match self {
            ColorChannel::Hue => 0,
            ColorChannel::Chroma => 1,
            ColorChannel::Tone => 2,
        }
    }
}

/// A 32-bit color as an opaque sRGB quad.
fn rgba_of(argb: u32) -> Rgba {
    Rgba {
        r: ((argb >> 16) & 0xFF) as f32 / 255.,
        g: ((argb >> 8) & 0xFF) as f32 / 255.,
        b: (argb & 0xFF) as f32 / 255.,
        a: 1.,
    }
}

/// Clamp and wrap raw HCT into the sliders' ranges.
fn sanitize(hue: f64, chroma: f64, tone: f64) -> (f64, f64, f64) {
    (
        hue.rem_euclid(360.),
        chroma.clamp(0., CHROMA_MAX),
        tone.clamp(0., TONE_MAX),
    )
}

/// A color picker's state: three Base slider states (the interaction source
/// of truth) plus the last emitted ARGB. Create it with `cx.new` and hand it
/// to [`ColorPicker`].
pub struct ColorPickerState {
    labels: Rc<ColorPickerLabels>,
    current: u32,
    channels: [Entity<SliderState>; 3],
    focus: [FocusHandle; 3],
    _subscriptions: Vec<Subscription>,
}

/// Emitted whenever the picked color actually changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPickerEvent {
    Change(u32),
}

impl EventEmitter<ColorPickerEvent> for ColorPickerState {}

impl ColorPickerState {
    /// A picker starting at `argb`, with caller-owned strings in `labels`.
    pub fn new(
        labels: ColorPickerLabels,
        argb: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let snapped = Self::argb_of(argb);
        let hct = Hct::from_argb(snapped);
        let mut channel = |min: f32, max: f32, value: f32| {
            cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(1.)
                    .default_value(SliderValue::from(value))
            })
        };
        let hue = channel(0., HUE_MAX as f32, hct.hue() as f32);
        let chroma = channel(0., CHROMA_MAX as f32, hct.chroma() as f32);
        let tone = channel(0., TONE_MAX as f32, hct.tone() as f32);
        let focus = [
            cx.focus_handle().tab_stop(true),
            cx.focus_handle().tab_stop(true),
            cx.focus_handle().tab_stop(true),
        ];
        let mut state = Self {
            labels: Rc::new(labels),
            current: snapped,
            channels: [hue, chroma, tone],
            focus,
            _subscriptions: Vec::new(),
        };
        for channel in [&state.channels[0], &state.channels[1], &state.channels[2]] {
            let subscription =
                cx.subscribe_in(channel, window, |this, _, event: &SliderEvent, _, cx| {
                    if matches!(event, SliderEvent::Change(_) | SliderEvent::Release(_)) {
                        this.sync(cx);
                    }
                });
            state._subscriptions.push(subscription);
        }
        state
    }

    /// Snap any ARGB through HCT and back. Every real color is in gamut, so
    /// this only normalizes the representation.
    fn argb_of(argb: u32) -> u32 {
        let hct = Hct::from_argb(argb);
        let (h, c, t) = sanitize(hct.hue(), hct.chroma(), hct.tone());
        Hct::from_hct(h, c, t).argb()
    }

    /// Recompute the color from the channels, emitting only on change.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let next = self.computed(cx);
        if next != self.current {
            self.current = next;
            cx.emit(ColorPickerEvent::Change(next));
            cx.notify();
        }
    }

    fn computed(&self, cx: &App) -> u32 {
        let h = f64::from(self.channels[0].read(cx).value().start());
        let c = f64::from(self.channels[1].read(cx).value().start());
        let t = f64::from(self.channels[2].read(cx).value().start());
        let (h, c, t) = sanitize(h, c, t);
        Hct::from_hct(h, c, t).argb()
    }

    /// Choose `argb`, moving every channel to match it.
    pub fn set_argb(&mut self, argb: u32, window: &mut Window, cx: &mut Context<Self>) {
        let hct = Hct::from_argb(argb);
        self.apply(hct.hue(), hct.chroma(), hct.tone(), window, cx);
    }

    /// Choose an HCT color: hue wraps around 360, chroma and tone clamp to
    /// their slider ranges.
    pub fn set_hct(
        &mut self,
        hue: f64,
        chroma: f64,
        tone: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply(hue, chroma, tone, window, cx);
    }

    fn apply(
        &mut self,
        hue: f64,
        chroma: f64,
        tone: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (h, c, t) = sanitize(hue, chroma, tone);
        self.channels[0].update(cx, |s, cx| {
            s.set_value(SliderValue::from(h as f32), window, cx)
        });
        self.channels[1].update(cx, |s, cx| {
            s.set_value(SliderValue::from(c as f32), window, cx)
        });
        self.channels[2].update(cx, |s, cx| {
            s.set_value(SliderValue::from(t as f32), window, cx)
        });
        self.sync(cx);
    }

    /// The picked color as opaque ARGB.
    pub fn argb(&self) -> u32 {
        self.current
    }

    /// The picked color as (hue, chroma, tone).
    pub fn hct(&self) -> (f64, f64, f64) {
        let hct = Hct::from_argb(self.current);
        (hct.hue(), hct.chroma(), hct.tone())
    }

    pub fn labels(&self) -> &ColorPickerLabels {
        &self.labels
    }

    /// A channel's slider state, for reading values in tests and galleries.
    pub fn channel(&self, channel: ColorChannel) -> &Entity<SliderState> {
        &self.channels[channel.index()]
    }

    /// A channel strip's tab stop, for programmatic focus.
    pub fn focus(&self, channel: ColorChannel) -> &FocusHandle {
        &self.focus[channel.index()]
    }

    /// `value` as `#RRGGBB`.
    pub fn hex(argb: u32) -> String {
        format!("#{:06X}", argb & 0x00FF_FFFF)
    }
}

/// A color picker: a swatch with its hex value over hue, chroma and tone
/// strips. Controlled: the caller owns the [`ColorPickerState`]; edits emit
/// [`ColorPickerEvent::Change`].
#[derive(gpui::IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    state: Entity<ColorPickerState>,
    disabled: bool,
    preview: Option<InteractionPreview>,
}

impl ColorPicker {
    /// `state` supplies the color; the picker never holds one itself.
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

fn strip_colors(kind: ColorChannel, h: f64, c: f64, t: f64, count: usize) -> Vec<Rgba> {
    (0..count)
        .map(|i| {
            let v = (i as f64 + 0.5) / count as f64;
            let argb = match kind {
                ColorChannel::Hue => Hct::from_hct(v * 360., HUE_STRIP_CHROMA, HUE_STRIP_TONE),
                ColorChannel::Chroma => Hct::from_hct(h, v * CHROMA_MAX, t),
                ColorChannel::Tone => Hct::from_hct(h, c, v * TONE_MAX),
            }
            .argb();
            rgba_of(argb)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn channel_row(
    name: &'static str,
    bar: &Entity<SliderState>,
    focus: FocusHandle,
    label: SharedString,
    value: SharedString,
    colors: Vec<Rgba>,
    fraction: f32,
    live: bool,
) -> AnyElement {
    let paint = move |bounds: Bounds<Pixels>, window: &mut Window| {
        let n = colors.len().max(1) as f32;
        let w = f32::from(bounds.size.width) / n;
        let h = f32::from(bounds.size.height);
        for (i, ink) in colors.iter().enumerate() {
            let x = f32::from(bounds.origin.x) + i as f32 * w;
            let dot = i == 0 || i + 1 == colors.len();
            let quad = fill(
                Bounds::new(
                    point(px(x), px(f32::from(bounds.origin.y))),
                    size(px(w + 0.5), px(h)),
                ),
                *ink,
            );
            window.paint_quad(if dot {
                quad.corner_radii(px(h / 2.))
            } else {
                quad
            });
        }
    };
    let thumb = div()
        .absolute()
        .top(rem((ROW_H - THUMB) / 2.))
        .left(relative(fraction.clamp(0., 1.)))
        .ml(rem(-THUMB / 2.))
        .size(rem(THUMB))
        .rounded_full()
        .bg(Rgba {
            r: 1.,
            g: 1.,
            b: 1.,
            a: 1.,
        })
        .border(rem(2.))
        .border_color(color(ColorRole::OUTLINE_VARIANT));
    let thumb = ButtonFocusRing::new(thumb, focus.clone(), live, rem(THUMB / 2.));
    // The indicator both places the thumb and reports the track geometry
    // back to the state, without which dragging and clicking map to zero.
    let indicator = SliderIndicator::new(bar)
        .absolute()
        .left_0()
        .right_0()
        .top_0()
        .bottom_0()
        .child(thumb);
    let track = SliderTrack::new(bar)
        .axis(Axis::Horizontal)
        .disabled(!live)
        .relative()
        .size_full()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| paint(bounds, window),
            )
            .absolute()
            .left_0()
            .right_0()
            .top(rem((ROW_H - STRIP_HEIGHT) / 2.))
            .h(rem(STRIP_HEIGHT)),
        )
        .child(indicator);
    let strip = div()
        .flex_1()
        .h_full()
        .when(cfg!(test), |strip| {
            strip.debug_selector(move || name.into())
        })
        .child(
            Slider::new(bar)
                .axis(Axis::Horizontal)
                .accessibility_label(label.clone())
                .track_focus(&focus)
                .disabled(!live)
                .size_full()
                .child(track),
        );
    div()
        .flex()
        .items_center()
        .h(rem(ROW_H))
        .gap(rem(12.))
        .child(
            div()
                .w(rem(64.))
                .flex_shrink_0()
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .map(|d| type_style(d, TypeRole::LabelLarge))
                .child(label),
        )
        .child(strip)
        .child(
            div()
                .w(rem(48.))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .text_color(color(ColorRole::ON_SURFACE))
                .map(|d| type_style(d, TypeRole::LabelLarge))
                .child(value),
        )
        .into_any_element()
}

impl RenderOnce for ColorPicker {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let s = self.state.read(cx);
        let labels = s.labels.clone();
        let argb = s.current;
        let live = self.preview.is_none() && !self.disabled;
        let hex = ColorPickerState::hex(argb);
        let h = f64::from(s.channels[0].read(cx).value().start());
        let c = f64::from(s.channels[1].read(cx).value().start());
        let t = f64::from(s.channels[2].read(cx).value().start());
        let states = [
            s.channels[0].clone(),
            s.channels[1].clone(),
            s.channels[2].clone(),
        ];
        let focuses = [s.focus[0].clone(), s.focus[1].clone(), s.focus[2].clone()];
        let maxes = [HUE_MAX as f32, CHROMA_MAX as f32, TONE_MAX as f32];
        let values = [h as u32, c as u32, t as u32];
        let names = [
            labels.hue.clone(),
            labels.chroma.clone(),
            labels.tone.clone(),
        ];
        let kinds = [ColorChannel::Hue, ColorChannel::Chroma, ColorChannel::Tone];
        let counts = [HUE_STOPS, CHROMA_STOPS, TONE_STOPS];
        let mut rows = Vec::with_capacity(3);
        for i in 0..3 {
            let colors = match kinds[i] {
                ColorChannel::Hue => strip_colors(kinds[i], 0., 0., 0., counts[i]),
                ColorChannel::Chroma => strip_colors(kinds[i], h, 0., t, counts[i]),
                ColorChannel::Tone => strip_colors(kinds[i], h, c, 0., counts[i]),
            };
            let fraction = values[i] as f32 / maxes[i];
            rows.push(channel_row(
                match kinds[i] {
                    ColorChannel::Hue => "color-strip-hue",
                    ColorChannel::Chroma => "color-strip-chroma",
                    ColorChannel::Tone => "color-strip-tone",
                },
                &states[i],
                focuses[i].clone().tab_stop(live),
                names[i].clone(),
                (labels.number)(values[i]),
                colors,
                fraction,
                live,
            ));
        }
        let swatch = div()
            .id((self.id.clone(), "swatch"))
            .size(rem(SWATCH))
            .flex_shrink_0()
            .rounded(rem(f32::from(RADIUS_MEDIUM)))
            .bg(rgba_of(argb))
            .role(Role::Image)
            .aria_label(labels.selected.clone());
        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .gap(rem(8.))
            .when(!live, |root| root.opacity(state::DISABLED_CONTENT))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(12.))
                    .child(swatch)
                    .child(
                        div()
                            .text_color(color(ColorRole::ON_SURFACE))
                            .map(|d| type_style(d, TypeRole::TitleLarge))
                            .child(hex),
                    ),
            )
            .children(rows)
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "color_picker_tests.rs"]
mod tests;
