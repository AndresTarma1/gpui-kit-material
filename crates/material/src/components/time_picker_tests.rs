use super::*;
#[cfg(feature = "dialogs")]
use crate::components::MaterialDialog;
use core::prelude::v1::test;
use std::time::Duration;

fn t(h: u32, m: u32) -> Time {
    hms(h, m, 0).unwrap()
}

pub(crate) fn labels() -> TimePickerLabels {
    let s = SharedString::new_static;
    TimePickerLabels {
        select_title: s("Select time"),
        enter_title: s("Enter time"),
        hour: s("Hour"),
        minute: s("Minute"),
        am: s("AM"),
        pm: s("PM"),
        confirm: s("OK"),
        cancel: s("Cancel"),
        switch_to_input: s("Keyboard"),
        switch_to_dial: s("Dial"),
        switch_to_scroll: s("Scroll"),
        number: Rc::new(|n| n.to_string().into()),
        two_digits: Rc::new(|n| format!("{n:02}").into()),
        separator: s(":"),
    }
}

#[test]
fn the_hand_turns_along_the_shorter_arc() {
    // From 11 o'clock to 1 o'clock goes forward through 12.
    let from = hand_turns(t(11, 0), TimeUnit::Hour, None);
    let to = hand_turns(t(1, 0), TimeUnit::Hour, Some(from));
    assert!((to - (from + 2. / 12.)).abs() < 1e-5, "{from} -> {to}");
    let back = hand_turns(t(10, 0), TimeUnit::Hour, Some(to));
    assert!((back - (to - 3. / 12.)).abs() < 1e-5);
    assert!((hand_turns(t(7, 30), TimeUnit::Minute, None) - 0.5).abs() < 1e-5);
}

#[test]
fn twenty_four_hour_hours_use_the_inner_ring() {
    let f = TimeFormat::TwentyFourHour;
    assert!(inner_ring(t(20, 0), TimeUnit::Hour, f));
    assert!(inner_ring(t(0, 0), TimeUnit::Hour, f));
    assert!(!inner_ring(t(12, 0), TimeUnit::Hour, f));
    assert!(!inner_ring(t(7, 0), TimeUnit::Hour, f));
    assert!(!inner_ring(t(20, 0), TimeUnit::Minute, f));
    assert!(!inner_ring(
        t(20, 0),
        TimeUnit::Hour,
        TimeFormat::TwelveHour
    ));
}

#[test]
fn pointer_positions_pick_the_nearest_value() {
    let base = t(9, 0);
    // Straight down on the outer ring of a 12-hour face is 6 (keeping AM).
    let six = dial_pick(
        base,
        TimeUnit::Hour,
        TimeFormat::TwelveHour,
        point(0., 100.),
    );
    assert_eq!(six, t(6, 0));
    let pm = dial_pick(
        t(21, 0),
        TimeUnit::Hour,
        TimeFormat::TwelveHour,
        point(0., -100.),
    );
    assert_eq!(pm, t(12, 0), "12 o'clock in the PM period is noon");
    let f = TimeFormat::TwentyFourHour;
    assert_eq!(dial_pick(base, TimeUnit::Hour, f, point(0., 76.)), t(18, 0));
    assert_eq!(dial_pick(base, TimeUnit::Hour, f, point(0., -76.)), t(0, 0));
    assert_eq!(
        dial_pick(base, TimeUnit::Hour, f, point(0., -104.)),
        t(12, 0)
    );
    assert_eq!(
        dial_pick(base, TimeUnit::Minute, f, point(100., 0.)),
        t(9, 15)
    );
}

#[test]
fn steps_wrap_within_the_period_or_day() {
    let h12 = TimeFormat::TwelveHour;
    assert_eq!(step_time(t(23, 0), TimeUnit::Hour, h12, 1), t(12, 0));
    assert_eq!(step_time(t(0, 0), TimeUnit::Hour, h12, -1), t(11, 0));
    let h24 = TimeFormat::TwentyFourHour;
    assert_eq!(step_time(t(23, 0), TimeUnit::Hour, h24, 1), t(0, 0));
    assert_eq!(step_time(t(5, 59), TimeUnit::Minute, h24, 1), t(5, 0));
}

struct Harness(Entity<TimePickerState>);
impl Render for Harness {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div().size_full().child(TimePicker::new("picker", &self.0))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn the_dial_steps_and_the_period_toggles(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(7, 0), window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    cx.update(|window, cx| state.read(cx).dial_focus().clone().focus(window, cx));
    cx.simulate_keystrokes("up up");
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 0));
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_pm(true, window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(21, 0));
    // Base's field follows the dial.
    let field = state.read_with(cx, |s, _| s.field().clone());
    assert_eq!(field.read_with(cx, |f, _| f.time()), t(21, 0));
}

#[gpui::test]
fn typing_in_input_mode_updates_the_time(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| {
            TimePickerState::new(labels(), t(7, 0), window, cx)
                .format(TimeFormat::TwentyFourHour, window, cx)
                .input_mode()
        }))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    cx.update(|window, cx| {
        let handle = state.read(cx).field().read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    draw(cx);
    cx.simulate_keystrokes("2 0 3 5");
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(20, 35));
}

/// A step that does not divide 60 has its marks from 0 and wraps to 0 past the last,
/// in both directions and for a pointer past the last mark.
#[gpui::test]
fn a_minute_step_that_does_not_divide_sixty_keeps_its_grid(cx: &mut TestAppContext) {
    assert_eq!(step_minutes(56, 7, 1), 0, "past the last mark");
    assert_eq!(step_minutes(0, 7, -1), 56, "back from 0");
    assert_eq!(step_minutes(49, 7, 1), 56);
    assert_eq!(step_minutes(58, 7, 1), 0, "off grid past the last mark");
    assert_eq!(step_minutes(58, 7, -1), 56);
    assert_eq!(step_minutes(40, 25, 1), 50);
    assert_eq!(step_minutes(50, 25, 1), 0);
    assert_eq!(step_minutes(0, 25, -1), 50);

    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(7, 0), window, cx).minute_step(7)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    // The fifty-ninth minute on the dial is nearer 0 than 56.
    let pick = |minute: f32, cx: &mut VisualTestContext| {
        let angle = minute / 60. * std::f32::consts::TAU;
        cx.update(|window, cx| {
            state.update(cx, |s, cx| {
                s.set_unit(TimeUnit::Minute, cx);
                s.pick(point(angle.sin() * 100., -angle.cos() * 100.), window, cx);
            });
        });
        state.read_with(cx, |s, _| s.time().minute())
    };
    assert_eq!(pick(59., cx), 0);
    assert_eq!(pick(57., cx), 56);
}

#[test]
fn minute_steps_snap_to_their_grid() {
    assert_eq!(step_minutes(10, 15, 1), 15, "off grid: up to the next mark");
    assert_eq!(
        step_minutes(10, 15, -1),
        0,
        "off grid: down to the previous mark"
    );
    assert_eq!(step_minutes(15, 15, 1), 30);
    assert_eq!(step_minutes(45, 15, 1), 0, "wraps within the hour");
    assert_eq!(step_minutes(0, 5, -1), 55);
    assert_eq!(step_minutes(7, 1, 1), 8);
}

#[test]
fn limits_clamp_and_fade_out_of_range_values() {
    let limits = Some((t(9, 30), t(17, 0)));
    assert_eq!(clamp_time(t(8, 0), limits), t(9, 30));
    assert_eq!(clamp_time(t(18, 0), limits), t(17, 0));
    assert_eq!(clamp_time(t(12, 0), limits), t(12, 0));
    assert_eq!(clamp_time(t(8, 0), None), t(8, 0));
    assert!(!within_limits(t(9, 0), TimeUnit::Hour, 8, limits));
    assert!(
        within_limits(t(9, 0), TimeUnit::Hour, 9, limits),
        "9:30-9:59 fits"
    );
    assert!(!within_limits(t(9, 0), TimeUnit::Minute, 15, limits));
    assert!(within_limits(t(9, 0), TimeUnit::Minute, 45, limits));
    assert!(!within_limits(t(17, 0), TimeUnit::Minute, 5, limits));
}

#[gpui::test]
fn seconds_steps_and_limits_shape_the_state(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| {
            TimePickerState::new(labels(), t(7, 10), window, cx)
                .seconds("Second", window, cx)
                .minute_step(15)
                .limits(t(8, 0), t(20, 0), window, cx)
                .unit(TimeUnit::Minute)
        }))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    assert_eq!(
        state.read_with(cx, |s, _| s.time()),
        t(8, 0),
        "moved inside the limits"
    );
    assert!(state.read_with(cx, |s, _| s.shows_seconds()));
    cx.update(|window, cx| state.read(cx).dial_focus().clone().focus(window, cx));
    cx.simulate_keystrokes("up up");
    assert_eq!(
        state.read_with(cx, |s, _| s.time()),
        t(8, 30),
        "15-minute steps"
    );
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_pm(true, window, cx)));
    assert_eq!(
        state.read_with(cx, |s, _| s.time()),
        t(20, 0),
        "PM clamps to the latest"
    );
    cx.update(|_, cx| state.update(cx, |s, cx| s.set_unit(TimeUnit::Second, cx)));
    cx.update(|window, cx| state.update(cx, |s, cx| s.step(-1, window, cx)));
    assert_eq!(
        state.read_with(cx, |s, _| s.time()),
        t(20, 0),
        "seconds wrap within the minute (to 20:00:59), clamped back to the latest"
    );
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_time(t(12, 0), window, cx)));
    cx.update(|window, cx| state.update(cx, |s, cx| s.step(-1, window, cx)));
    assert_eq!(
        state.read_with(cx, |s, _| s.time()),
        hms(12, 0, 59).unwrap(),
        "seconds wrap within the minute"
    );
    draw(cx);
}

fn init_picker(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
}

#[gpui::test]
fn limits_do_not_get_in_the_way_of_typing(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| {
            TimePickerState::new(labels(), t(10, 0), window, cx)
                .format(TimeFormat::TwentyFourHour, window, cx)
                .limits(t(9, 0), t(17, 0), window, cx)
                .input_mode()
        }))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let handle = state.read_with(cx, |s, cx| s.field().read(cx).focus_handle(cx));
    cx.update(|window, cx| handle.focus(window, cx));
    draw(cx);
    // The 1 alone would be 01:00, outside the limits: wait for the 5.
    cx.simulate_keystrokes("1 5");
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(15, 0));
    // A value that stays outside lands inside for the caller, at once, and
    // on the field once typing leaves it.
    cx.simulate_keystrokes("left 2 0");
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(17, 0));
    let dial = state.read_with(cx, |s, _| s.dial_focus().clone());
    cx.update(|window, cx| dial.focus(window, cx));
    draw(cx);
    let field = state.read_with(cx, |s, _| s.field().clone());
    assert_eq!(field.read_with(cx, |f, _| f.time()), t(17, 0));
}

#[gpui::test]
fn a_dial_drag_follows_the_pointer_past_the_dial(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(7, 0), window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let top = gpui::point(dial.center().x, dial.top() + px(10.));
    cx.simulate_mouse_down(top, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()).hour(), 0, "12 o'clock");
    let beyond = gpui::point(dial.right() + px(300.), dial.center().y);
    cx.simulate_mouse_move(beyond, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()).hour(), 3, "3 o'clock");
    cx.simulate_mouse_up(beyond, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(
        state.read_with(cx, |s, _| s.unit),
        TimeUnit::Minute,
        "the release moves on, wherever it was"
    );
}

struct Separated(Entity<TimePickerState>);
impl Render for Separated {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div().size_full().child(TimePicker::new("picker", &self.0))
    }
}

/// The separator is the caller's in both modes: some locales write `7.05`.
#[gpui::test]
fn the_time_separator_comes_from_the_labels(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let mut widths = Vec::new();
    for separator in [":", "::::"] {
        let (view, cx) = cx.add_window_view(move |window, cx| {
            let labels = TimePickerLabels {
                separator: separator.into(),
                ..labels()
            };
            Separated(cx.new(|cx| TimePickerState::new(labels, t(7, 0), window, cx)))
        });
        let state = view.read_with(cx, |h, _| h.0.clone());
        draw(cx);
        let dial = cx.debug_bounds("time-separator").unwrap().size.width;
        // The mode switch cycles dial -> scroll -> input.
        cx.update(|window, cx| state.update(cx, |s, cx| s.toggle_mode(window, cx)));
        cx.update(|window, cx| state.update(cx, |s, cx| s.toggle_mode(window, cx)));
        draw(cx);
        let hour = cx.debug_bounds("time-field-hour").unwrap();
        let minute = cx.debug_bounds("time-field-minute").unwrap();
        widths.push((dial, minute.left() - hour.right()));
    }
    assert!(widths[1].0 > widths[0].0, "dial {widths:?}");
    assert!(widths[1].1 > widths[0].1, "field {widths:?}");
}

struct InputSpecimen(Entity<TimePickerState>);
impl Render for InputSpecimen {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div()
            .size_full()
            .child(TimePicker::new("picker", &self.0).specimen())
    }
}

/// The dial's specimen is static, and the input's has to be as well.
#[gpui::test]
fn the_period_of_an_input_specimen_does_not_change_the_time(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let picker = cx.new(|cx| TimePickerState::new(labels(), t(9, 30), window, cx).input_mode());
        InputSpecimen(picker)
    });
    let state = view.read_with(cx, |view, _| view.0.clone());
    draw(cx);
    draw(cx);
    let period = cx.debug_bounds("time-period").expect("a period selector");
    // The lower half of a vertical selector is PM.
    let spot = gpui::point(period.center().x, period.bottom() - gpui::px(4.));
    cx.simulate_click(spot, Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.time()), t(9, 30));
}

#[test]
fn dial_numbers_hover_in_the_kits_roles() {
    let ink = color(ColorRole::ON_SURFACE);
    assert_eq!(dial_number_hover(false), ink.opacity(0.08));
    let selected = color(ColorRole::ON_PRIMARY_CONTAINER);
    assert_eq!(dial_number_hover(true), selected.opacity(0.08));
}

#[gpui::test]
fn a_dial_number_hovers_under_the_pointer(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(7, 0), window, cx)))
    });
    draw(cx);
    let hover = gpui::Background::from(dial_number_hover(false));
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background == hover)
        })
    };
    assert!(!painted(cx), "not until the pointer is over a number");
    // 12 is at the top of the dial; 7 is selected.
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let over_twelve = gpui::point(dial.center().x, dial.top() + px(26.));
    cx.simulate_mouse_move(over_twelve, None, Modifiers::default());
    draw(cx);
    assert!(painted(cx));
}

/// Where dial number `hour` (1-12) sits, in pixels.
fn hour_spot(dial: gpui::Bounds<gpui::Pixels>, hour: u32) -> gpui::Point<gpui::Pixels> {
    use std::f32::consts::PI;
    let scale = f32::from(dial.size.width) / 256.;
    let a = (hour % 12) as f32 / 12. * 2. * PI;
    gpui::point(
        dial.origin.x + px((128. + 104. * a.sin()) * scale),
        dial.origin.y + px((128. - 104. * a.cos()) * scale),
    )
}

/// Logical centers of every quad painting the dial-number hover fill.
fn dial_hover_spots(cx: &mut VisualTestContext) -> Vec<gpui::Point<f32>> {
    let scale = cx.update(|window, _| window.scale_factor());
    let hover = gpui::Background::from(dial_number_hover(false));
    cx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .filter(|quad| quad.background == hover)
            .map(|quad| {
                let c = quad.bounds.center();
                gpui::point(c.x.0 / scale, c.y.0 / scale)
            })
            .collect()
    })
}

/// Hovering dial numbers keeps working after selecting another number and
/// after the dial moves on to another unit: the highlight follows the
/// cursor instead of sticking or going dead.
#[gpui::test]
fn dial_hover_survives_reselect_and_unit_change(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(7, 0), window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let hover = gpui::Background::from(dial_number_hover(false));
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background == hover)
        })
    };
    // Baseline: hovering 12 highlights it, and only it.
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let twelve = hour_spot(dial, 12);
    cx.simulate_mouse_move(twelve, None, Modifiers::default());
    draw(cx);
    assert!(painted(cx), "hour 12 highlights");
    for spot in dial_hover_spots(cx) {
        let dx = (spot.x - f32::from(twelve.x)).abs();
        let dy = (spot.y - f32::from(twelve.y)).abs();
        assert!(dx < 30. && dy < 30., "hover stays on hour 12, got {spot:?}");
    }
    // Clicking 1 selects it (as a press would) and the hand swings over;
    // hovering 2 must light up while the hand is still travelling.
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_time(t(1, 0), window, cx)));
    cx.executor().advance_clock(Duration::from_millis(60));
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let two = hour_spot(dial, 2);
    cx.simulate_mouse_move(two, None, Modifiers::default());
    draw(cx);
    assert!(painted(cx), "hour 2 highlights mid-swing");
    for spot in dial_hover_spots(cx) {
        let dx = (spot.x - f32::from(two.x)).abs();
        let dy = (spot.y - f32::from(two.y)).abs();
        assert!(dx < 30. && dy < 30., "hover moves to hour 2, got {spot:?}");
    }
    cx.executor().advance_clock(Duration::from_secs(2));
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    cx.simulate_mouse_move(hour_spot(dial, 2), None, Modifiers::default());
    draw(cx);
    assert!(painted(cx), "hour 2 highlights after reselect");
    // A real press-and-release on 1 selects it; hovering 2 afterwards must
    // still light up exactly where the cursor is.
    let one = hour_spot(cx.debug_bounds("clock-dial").unwrap(), 1);
    cx.simulate_click(one, Modifiers::default());
    cx.executor().advance_clock(Duration::from_secs(1));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(1, 0));
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let after = hour_spot(dial, 2);
    cx.simulate_mouse_move(after, None, Modifiers::default());
    draw(cx);
    let spots = dial_hover_spots(cx);
    assert!(!spots.is_empty(), "hour 2 highlights after a real click");
    for spot in spots {
        let dx = (spot.x - f32::from(after.x)).abs();
        let dy = (spot.y - f32::from(after.y)).abs();
        assert!(dx < 30. && dy < 30., "hover sits on hour 2, got {spot:?}");
    }
    // A press-drag-release (as real clicks often are) must not break hover
    // afterwards either.
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let from = hour_spot(dial, 5);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    cx.simulate_mouse_move(hour_spot(dial, 6), None, Modifiers::default());
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    cx.simulate_mouse_up(hour_spot(dial, 6), MouseButton::Left, Modifiers::default());
    cx.executor().advance_clock(Duration::from_secs(1));
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let seven = hour_spot(dial, 7);
    cx.simulate_mouse_move(seven, None, Modifiers::default());
    draw(cx);
    let spots = dial_hover_spots(cx);
    assert!(!spots.is_empty(), "hour 7 highlights after a drag-click");
    for spot in spots {
        let dx = (spot.x - f32::from(seven.x)).abs();
        let dy = (spot.y - f32::from(seven.y)).abs();
        assert!(dx < 30. && dy < 30., "hover sits on hour 7, got {spot:?}");
    }
    // Moving on to the minute unit keeps hover alive too.
    cx.update(|_window, cx| state.update(cx, |s, cx| s.set_unit(TimeUnit::Minute, cx)));
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    let fifteen = hour_spot(dial, 3);
    cx.simulate_mouse_move(fifteen, None, Modifiers::default());
    draw(cx);
    assert!(
        painted(cx),
        "a minute number highlights after the unit change"
    );
    for spot in dial_hover_spots(cx) {
        let dx = (spot.x - f32::from(fifteen.x)).abs();
        let dy = (spot.y - f32::from(fifteen.y)).abs();
        assert!(
            dx < 30. && dy < 30.,
            "hover lands on minute 15, got {spot:?}"
        );
    }
}

/// Which minute rows paint the unselected hover fill right now, by value.
/// A live hover reports exactly the row under the cursor; a stuck one keeps
/// reporting the old row (or several at once).
#[cfg(feature = "dialogs")]
struct DialogHarness(Entity<TimePickerState>);
#[cfg(feature = "dialogs")]
impl Render for DialogHarness {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div().size_full().child(
            MaterialDialog::new("dialog")
                .headline("Select time")
                .modal(true)
                .content(TimePicker::new("dialog-picker", &self.0)),
        )
    }
}

#[cfg(feature = "dialogs")]
#[gpui::test]
fn scroll_hover_hands_off_inside_a_modal(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        DialogHarness(
            cx.new(|cx| TimePickerState::new(labels(), t(9, 0), window, cx).scroll_mode()),
        )
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    for name in ["1", "2", "3", "2"] {
        let spot = cx
            .debug_bounds(Box::leak(format!("scroll-minute-{name}").into_boxed_str()))
            .expect("row")
            .center();
        cx.simulate_mouse_move(spot, None, Modifiers::default());
        draw(cx);
        assert_eq!(
            hovered_minutes(cx),
            vec![name.parse::<u32>().unwrap()],
            "hover tracks the cursor in a modal on minute {name}"
        );
    }
    let two = cx.debug_bounds("scroll-minute-2").expect("row").center();
    cx.simulate_click(two, Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 2));
    let three = cx.debug_bounds("scroll-minute-3").expect("row").center();
    cx.simulate_mouse_move(three, None, Modifiers::default());
    draw(cx);
    assert_eq!(
        hovered_minutes(cx),
        vec![3],
        "hover hands off after modal reselect"
    );
}

struct DialogDialHarness(Entity<TimePickerState>);
#[cfg(feature = "dialogs")]
impl Render for DialogDialHarness {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div().size_full().child(
            MaterialDialog::new("dialog")
                .headline("Select time")
                .modal(true)
                .content(TimePicker::new("dialog-dial", &self.0)),
        )
    }
}

/// The video repro: in a modal dialog, hovering dial numbers must keep
/// working after clicking one (which also advances the dial's unit).
#[cfg(feature = "dialogs")]
#[gpui::test]
fn dial_hover_survives_click_inside_a_modal(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        DialogDialHarness(cx.new(|cx| TimePickerState::new(labels(), t(9, 0), window, cx)))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let dial = cx.debug_bounds("clock-dial").unwrap();
    cx.simulate_mouse_move(hour_spot(dial, 12), None, Modifiers::default());
    draw(cx);
    assert!(!dial_hover_spots(cx).is_empty(), "hour 12 highlights");
    // Clicking 1 selects it and the release moves on to minutes.
    let one = hour_spot(cx.debug_bounds("clock-dial").unwrap(), 1);
    cx.simulate_click(one, Modifiers::default());
    cx.executor().advance_clock(Duration::from_secs(1));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(1, 0));
    assert_eq!(
        state.read_with(cx, |s, _| s.current_unit()),
        TimeUnit::Minute
    );
    // Hovering minute numbers must light up exactly where the cursor is.
    for minute in [10u32, 20, 30] {
        let dial = cx.debug_bounds("clock-dial").unwrap();
        let spot = hour_spot(dial, minute / 5);
        cx.simulate_mouse_move(spot, None, Modifiers::default());
        draw(cx);
        let spots = dial_hover_spots(cx);
        assert!(!spots.is_empty(), "minute {minute} highlights");
        for spot in spots {
            let dx = (spot.x - f32::from(hour_spot(dial, minute / 5).x)).abs();
            let dy = (spot.y - f32::from(hour_spot(dial, minute / 5).y)).abs();
            assert!(dx < 30. && dy < 30., "hover sits on minute {minute}");
        }
    }
}

fn hovered_minutes(cx: &mut VisualTestContext) -> Vec<u32> {
    let scale = cx.update(|window, _| window.scale_factor());
    let quads = cx.update(|window, _| {
        let hover = gpui::Background::from(scroll_row_hover(false));
        window
            .painted_quads()
            .iter()
            .filter(|quad| quad.background == hover)
            .map(|quad| quad.bounds)
            .collect::<Vec<_>>()
    });
    let mut rows = Vec::new();
    for value in 0..60u32 {
        let Some(bounds) =
            cx.debug_bounds(Box::leak(format!("scroll-minute-{value}").into_boxed_str()))
        else {
            continue;
        };
        let (x, y) = (
            f32::from(bounds.origin.x) * scale,
            f32::from(bounds.origin.y) * scale,
        );
        if quads
            .iter()
            .any(|quad| (quad.origin.x.0 - x).abs() < 1. && (quad.origin.y.0 - y).abs() < 1.)
        {
            rows.push(value);
        }
    }
    rows
}

#[gpui::test]
fn scroll_rows_hand_off_hover_realtime(cx: &mut TestAppContext) {
    // Like the gallery: motion on, small clock steps between moves.
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(9, 0), window, cx).scroll_mode()))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let at = |cx: &mut VisualTestContext, name: &str| {
        cx.debug_bounds(Box::leak(format!("scroll-minute-{name}").into_boxed_str()))
            .expect("row")
            .center()
    };
    // Hover across rows the way a person does, letting frames elapse.
    for name in ["1", "2", "3", "2"] {
        let spot = at(cx, name);
        cx.simulate_mouse_move(spot, None, Modifiers::default());
        cx.executor().advance_clock(Duration::from_millis(16));
        draw(cx);
        assert_eq!(
            hovered_minutes(cx),
            vec![name.parse::<u32>().unwrap()],
            "hover tracks the cursor on minute {name}"
        );
    }
    // Clicking reselects and recenters; walking on must still hand off.
    let one = at(cx, "1");
    cx.simulate_click(one, Modifiers::default());
    cx.executor().advance_clock(Duration::from_millis(16));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 1));
    for name in ["2", "3", "2"] {
        let spot = at(cx, name);
        cx.simulate_mouse_move(spot, None, Modifiers::default());
        cx.executor().advance_clock(Duration::from_millis(16));
        draw(cx);
        assert_eq!(
            hovered_minutes(cx),
            vec![name.parse::<u32>().unwrap()],
            "hover tracks the cursor after reselect on minute {name}"
        );
    }
}

/// Which minute value is painted under the given point right now, if any.
fn value_under(cx: &mut VisualTestContext, spot: gpui::Point<gpui::Pixels>) -> Option<u32> {
    let (sx, sy) = (f32::from(spot.x), f32::from(spot.y));
    (0..60u32).find(|value| {
        cx.debug_bounds(Box::leak(format!("scroll-minute-{value}").into_boxed_str()))
            .is_some_and(|bounds| {
                let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                sx >= ox && sx < ox + w && sy >= oy && sy < oy + h
            })
    })
}

#[gpui::test]
fn scroll_wheel_keeps_hover_under_the_cursor(cx: &mut TestAppContext) {
    init_picker(cx);
    let (_, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(9, 0), window, cx).scroll_mode()))
    });
    draw(cx);
    let spot = cx.debug_bounds("scroll-minute-1").expect("row").center();
    cx.simulate_mouse_move(spot, None, Modifiers::default());
    draw(cx);
    assert_eq!(hovered_minutes(cx), vec![1]);
    // Wheel down over the list: the content moves under the stationary
    // cursor, and the highlight must follow it instead of sticking.
    for _ in 0..6 {
        cx.simulate_event(gpui::ScrollEvent {
            position: spot,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        draw(cx);
    }
    let under = value_under(cx, spot).expect("a row moved under the cursor");
    assert_ne!(under, 1, "the list actually scrolled");
    assert_eq!(
        hovered_minutes(cx),
        vec![under],
        "hover follows the cursor while wheeling"
    );
}

#[gpui::test]
fn scroll_rows_hand_off_hover(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(9, 0), window, cx).scroll_mode()))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 0));
    assert!(hovered_minutes(cx).is_empty(), "nothing hovered yet");
    let one = cx.debug_bounds("scroll-minute-1").expect("row").center();
    cx.simulate_mouse_move(one, None, Modifiers::default());
    draw(cx);
    assert_eq!(hovered_minutes(cx), vec![1], "only minute-1 highlights");
    let two = cx.debug_bounds("scroll-minute-2").expect("row").center();
    cx.simulate_mouse_move(two, None, Modifiers::default());
    draw(cx);
    assert_eq!(hovered_minutes(cx), vec![2], "hover hands off to minute-2");
    // Clicking reselects and recenters; the next hover must still hand off.
    cx.simulate_click(two, Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 2));
    let three = cx.debug_bounds("scroll-minute-3").expect("row").center();
    cx.simulate_mouse_move(three, None, Modifiers::default());
    draw(cx);
    assert_eq!(
        hovered_minutes(cx),
        vec![3],
        "hover hands off after reselect"
    );
}

#[gpui::test]
fn scroll_columns_offer_hours_minutes_and_seconds(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| {
            TimePickerState::new(labels(), t(7, 30), window, cx)
                .scroll_mode()
                .minute_step(15)
        }))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    let (hours, minutes, mode) =
        state.read_with(cx, |s, _| (s.scroll_hours(), s.scroll_minutes(), s.mode()));
    assert_eq!(mode, TimeInputMode::Scroll);
    assert_eq!(hours, (1..=12).collect::<Vec<_>>());
    assert_eq!(minutes, vec![0, 15, 30, 45]);
    let seconds = state.read_with(cx, |s, _| s.scroll_seconds());
    assert_eq!(seconds.len(), 60);
    // 24-hour clocks offer 0..=23.
    cx.update(|window, cx| {
        state.update(cx, |s, cx| {
            s.set_format(TimeFormat::TwentyFourHour, window, cx)
        })
    });
    let hours = state.read_with(cx, |s, _| s.scroll_hours());
    assert_eq!(hours, (0..24).collect::<Vec<_>>());
}

#[gpui::test]
fn scroll_setters_respect_limits_and_cycle_modes(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| {
            TimePickerState::new(labels(), t(10, 0), window, cx)
                .limits(t(9, 0), t(17, 0), window, cx)
                .scroll_mode()
        }))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    // An hour outside the limits keeps the click inert.
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_hour(7, window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(10, 0));
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_hour(11, window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(11, 0));
    // The mode switch cycles dial -> scroll -> input -> dial.
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_mode(TimeInputMode::Dial, window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.mode()), TimeInputMode::Dial);
    cx.update(|window, cx| state.update(cx, |s, cx| s.toggle_mode(window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.mode()), TimeInputMode::Scroll);
    cx.update(|window, cx| state.update(cx, |s, cx| s.toggle_mode(window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.mode()), TimeInputMode::Input);
    cx.update(|window, cx| state.update(cx, |s, cx| s.toggle_mode(window, cx)));
    assert_eq!(state.read_with(cx, |s, _| s.mode()), TimeInputMode::Dial);
}

#[gpui::test]
fn scroll_renders_selects_and_steps(cx: &mut TestAppContext) {
    init_picker(cx);
    let (view, cx) = cx.add_window_view(|window, cx| {
        Harness(cx.new(|cx| TimePickerState::new(labels(), t(9, 0), window, cx).scroll_mode()))
    });
    let state = view.read_with(cx, |h, _| h.0.clone());
    draw(cx);
    // Only the centered rows are realized: pick a visible one, then jump to
    // :30 programmatically and check the columns re-center on it.
    let minute = cx.debug_bounds("scroll-minute-1").expect("a minute row");
    cx.simulate_click(minute.center(), Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 1));
    cx.update(|window, cx| state.update(cx, |s, cx| s.set_minute(30, window, cx)));
    draw(cx);
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 30));
    cx.debug_bounds("scroll-minute-30")
        .expect("columns re-center");
    assert_eq!(
        state.read_with(cx, |s, _| s.current_unit()),
        TimeUnit::Minute
    );
    cx.update(|window, cx| state.read(cx).scroll_focus().clone().focus(window, cx));
    cx.simulate_keystrokes("up");
    assert_eq!(state.read_with(cx, |s, _| s.time()), t(9, 31));
}
