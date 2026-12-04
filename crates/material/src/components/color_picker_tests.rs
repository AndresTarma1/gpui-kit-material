use super::*;
use core::prelude::v1::test;
use std::{cell::Cell, rc::Rc};

fn labels() -> ColorPickerLabels {
    let s = SharedString::new_static;
    ColorPickerLabels {
        hue: s("Hue"),
        chroma: s("Chroma"),
        tone: s("Tone"),
        selected: s("Selected color"),
        number: std::rc::Rc::new(|n| n.to_string().into()),
    }
}

fn red() -> u32 {
    0xFFFF0000
}

struct Harness(Entity<ColorPickerState>);

impl Render for Harness {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div().size_full().child(ColorPicker::new("picker", &self.0))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
}

fn state_value(
    state: &Entity<ColorPickerState>,
    channel: ColorChannel,
    cx: &mut VisualTestContext,
) -> f32 {
    let inner = state.read_with(cx, |s, _| s.channel(channel).clone());
    inner.read_with(cx, |s, _| s.value().start())
}

#[test]
fn new_matches_argb_red() {
    // Pure red round-trips through HCT as hue 27, full chroma, mid tone.
    let hct = Hct::from_argb(red());
    let (h, c, t) = (hct.hue(), hct.chroma(), hct.tone());
    assert!((h - 27.).abs() < 2., "red hue {h}");
    assert!(c > 100., "red chroma {c}");
    assert!((t - 53.).abs() < 2., "red tone {t}");
}

#[test]
fn set_hct_wraps_and_clamps() {
    let (h, c, t) = sanitize(370., 200., -10.);
    assert_eq!((h, c, t), (10., CHROMA_MAX, 0.));
    let (h, c, t) = sanitize(-30., 10., 105.);
    assert_eq!((h, c, t), (330., 10., TONE_MAX));
}

#[test]
fn hex_formats_rgb_uppercase() {
    assert_eq!(ColorPickerState::hex(0xFFFF0000), "#FF0000");
    assert_eq!(ColorPickerState::hex(0xFF00FF00), "#00FF00");
    assert_eq!(ColorPickerState::hex(0xFF0000FF), "#0000FF");
    assert_eq!(ColorPickerState::hex(0xFF123ABC), "#123ABC");
}

#[gpui::test]
fn picking_sets_channels_and_emits_once(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), red(), window, cx)))
    });
    let state = view.read_with(cx, |view, _| view.0.clone());
    assert_eq!(state.read_with(cx, |s, _| s.argb()), red());
    // A no-op set emits nothing.
    let changes = Rc::new(Cell::new(0));
    cx.update(|_, cx| {
        let changes = changes.clone();
        cx.subscribe(&state, move |_, _: &ColorPickerEvent, _| {
            changes.set(changes.get() + 1);
        })
        .detach();
    });
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_argb(red(), window, cx)));
    draw(cx);
    assert_eq!(changes.get(), 0, "setting the same color is silent");
    // Blue lands on the blue hue with a full chroma and a mid tone.
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_argb(0xFF0000FF, window, cx)));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.argb()), 0xFF0000FF);
    assert_eq!(changes.get(), 1, "one change per set");
    let h = state.read_with(cx, |s, _| s.hct().0);
    assert!((h - 282.).abs() < 2., "blue hue {h}");
}

#[gpui::test]
fn clicking_a_strip_moves_that_channel(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), 0xFFFF0000, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    // Clicking the middle of the hue strip selects a hue near 180.
    let strip = cx.debug_bounds("color-strip-hue").expect("hue strip");
    cx.simulate_click(
        gpui::point(strip.center().x, strip.center().y),
        Modifiers::default(),
    );
    draw(cx);
    let (h, _c, _t) = state.read_with(cx, |s, _| s.hct());
    assert!(
        (h - 180.).abs() < 12.,
        "middle of the strip is greenish, got {h}"
    );
}

#[gpui::test]
fn arrow_keys_step_the_focused_channel(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), 0xFFFF0000, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    // Clicking the tone strip focuses the slider and lands mid-strip;
    // arrows then step from there, like any Material slider.
    let strip = cx.debug_bounds("color-strip-tone").expect("tone strip");
    cx.simulate_click(strip.center(), Modifiers::default());
    draw(cx);
    let landed = state_value(&state, ColorChannel::Tone, cx);
    assert!(
        (landed - 50.).abs() <= 2.,
        "middle click lands mid-strip, got {landed}"
    );
    cx.simulate_keystrokes("up up");
    draw(cx);
    assert_eq!(state_value(&state, ColorChannel::Tone, cx), landed + 2.);
}
