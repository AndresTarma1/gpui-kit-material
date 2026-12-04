use super::*;
use core::prelude::v1::test;
use std::{cell::Cell, rc::Rc};

fn labels() -> ColorPickerLabels {
    let s = SharedString::new_static;
    ColorPickerLabels {
        red: s("R"),
        green: s("G"),
        blue: s("B"),
        selected: s("Selected color"),
        palette: s("Color palette"),
        hexadecimal: s("Hexadecimal (#RRGGBB)"),
        number: std::rc::Rc::new(|n| n.to_string().into()),
    }
}

const RED: u32 = 0xFFFF0000;
const BLUE: u32 = 0xFF0000FF;
const PALETTE: [u32; 2] = [RED, BLUE];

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
fn channels_match_the_initial_argb() {
    assert_eq!(ColorPickerState::hex(RED), "#FF0000");
    assert_eq!(ColorPickerState::hex(0xFF00FF00), "#00FF00");
    assert_eq!(ColorPickerState::hex(0xFF123ABC), "#123ABC");
}

#[test]
fn hex_parses_with_or_without_a_hash_in_either_case() {
    assert_eq!(parse_hex("#FF0000"), Some(RED));
    assert_eq!(parse_hex("#00ff00"), Some(0xFF00FF00));
    assert_eq!(parse_hex("0000FF"), Some(BLUE));
    assert_eq!(parse_hex("#FFF"), None);
    assert_eq!(parse_hex(""), None);
    assert_eq!(parse_hex("#GGGGGG"), None);
    assert_eq!(parse_hex("  #FF0000  "), Some(RED));
}

#[gpui::test]
fn setting_channels_moves_together_and_emits_once(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), &PALETTE, RED, window, cx)))
    });
    let state = view.read_with(cx, |view, _| view.0.clone());
    assert_eq!(state.read_with(cx, |s, _| s.argb()), RED);
    assert_eq!(state.read_with(cx, |s, _| s.rgb()), (255, 0, 0));
    // A no-op set emits nothing.
    let changes = Rc::new(Cell::new(0));
    cx.update(|_, cx| {
        let changes = changes.clone();
        cx.subscribe(&state, move |_, _: &ColorPickerEvent, _| {
            changes.set(changes.get() + 1);
        })
        .detach();
    });
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_argb(RED, window, cx)));
    draw(cx);
    assert_eq!(changes.get(), 0, "setting the same color is silent");
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_argb(BLUE, window, cx)));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.argb()), BLUE);
    assert_eq!(state.read_with(cx, |s, _| s.rgb()), (0, 0, 255));
    assert_eq!(changes.get(), 1, "one change per set");
}

#[gpui::test]
fn clicking_a_strip_moves_that_channel(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), &PALETTE, RED, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    // Clicking the middle of the red strip halves the red channel.
    let strip = cx.debug_bounds("color-strip-red").expect("red strip");
    cx.simulate_click(strip.center(), Modifiers::default());
    draw(cx);
    let r = state_value(&state, ColorChannel::Red, cx);
    assert!((r - 128.).abs() <= 2., "middle click halves red, got {r}");
    assert_ne!(state.read_with(cx, |s, _| s.argb()), RED);
}

#[gpui::test]
fn arrow_keys_step_the_focused_channel(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), &PALETTE, RED, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    // Clicking the red strip focuses it and lands mid-strip; arrows then
    // step from there, like any Material slider.
    let strip = cx.debug_bounds("color-strip-red").expect("red strip");
    cx.simulate_click(strip.center(), Modifiers::default());
    draw(cx);
    let landed = state_value(&state, ColorChannel::Red, cx);
    assert!(
        (landed - 128.).abs() <= 2.,
        "middle click lands mid-strip, got {landed}"
    );
    cx.simulate_keystrokes("up up");
    draw(cx);
    assert_eq!(state_value(&state, ColorChannel::Red, cx), landed + 2.);
}

#[gpui::test]
fn picking_a_preset_selects_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), &PALETTE, RED, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let changes = Rc::new(Cell::new(0));
    cx.update(|_, cx| {
        let changes = changes.clone();
        cx.subscribe(&state, move |_, _: &ColorPickerEvent, _| {
            changes.set(changes.get() + 1);
        })
        .detach();
    });
    let swatch = cx.debug_bounds("color-swatch-1").expect("blue swatch");
    cx.simulate_click(swatch.center(), Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.argb()), BLUE);
    assert_eq!(changes.get(), 1, "one change per pick");
}

#[gpui::test]
fn typing_a_hex_applies_it_and_garbage_does_not(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), &PALETTE, RED, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let changes = Rc::new(Cell::new(0));
    cx.update(|_, cx| {
        let changes = changes.clone();
        cx.subscribe(&state, move |_, _: &ColorPickerEvent, _| {
            changes.set(changes.get() + 1);
        })
        .detach();
    });
    // Type into the hex field like a person: clear it silently, focus it,
    // then keystroke the digits. Partials stay drafts; a full hex applies.
    let type_hex = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let field = state.read(cx).hex_input().clone();
            field.update(cx, |field, cx| {
                field.set_value(InputContent::new(""), window, cx)
            });
            let handle = field.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        });
        draw(cx);
        cx.simulate_keystrokes(text);
        draw(cx);
    };
    let field_text =
        |cx: &mut VisualTestContext| state.read_with(cx, |s, cx| s.hex_input().read(cx).value());
    type_hex("0 0 f f 0 0", cx);
    assert_eq!(state.read_with(cx, |s, _| s.argb()), 0xFF00FF00);
    assert_eq!(field_text(cx), "#00FF00", "applies normalize the draft");
    assert_eq!(changes.get(), 1);
    type_hex("F F F", cx);
    assert_eq!(
        state.read_with(cx, |s, _| s.argb()),
        0xFF00FF00,
        "a partial hex stays a draft"
    );
    assert_eq!(changes.get(), 1, "and stays silent");
    type_hex("0 0 0 0 F F", cx);
    assert_eq!(state.read_with(cx, |s, _| s.argb()), BLUE);
    assert_eq!(changes.get(), 2);
}

#[gpui::test]
fn reset_restores_the_initial_color(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| ColorPickerState::new(labels(), &PALETTE, RED, window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let changes = Rc::new(Cell::new(0));
    cx.update(|_, cx| {
        let changes = changes.clone();
        cx.subscribe(&state, move |_, _: &ColorPickerEvent, _| {
            changes.set(changes.get() + 1);
        })
        .detach();
    });
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_argb(BLUE, window, cx)));
    draw(cx);
    cx.update(|window, cx| state.update(cx, |s, cx| s.reset(window, cx)));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.argb()), RED);
    assert_eq!(changes.get(), 2, "set then reset");
    cx.update(|window, cx| state.update(cx, |s, cx| s.reset(window, cx)));
    draw(cx);
    assert_eq!(changes.get(), 2, "resetting the initial color is silent");
}
