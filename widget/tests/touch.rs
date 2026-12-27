//! Touch interaction of the built-in widgets, driven through the `Simulator`
//! with simulated fingers.
use iced_test::{Simulator, selector};
use iced_widget::core::widget::Id;
use iced_widget::core::{Length, Rectangle, Theme, Vector, Widget};
use iced_widget::{Renderer, button, checkbox, column, radio, scrollable, space, toggler};

fn simulate<'a, M: 'a>(
    element: impl Widget<M, Theme, Renderer> + 'a,
) -> Simulator<'a, M, Theme, Renderer> {
    Simulator::new(element)
}

fn visible_bounds<'a, M: 'a>(
    simulator: &mut Simulator<'a, M, Theme, Renderer>,
    id: &'static str,
) -> Option<Rectangle> {
    simulator
        .find(selector::id(Id::new(id)))
        .expect("Find widget")
        .visible_bounds()
}

/// Drags from the center of the given widget, inside a tall scrollable list,
/// by `distance` pixels upwards. Returns the messages and whether the list
/// scrolled.
fn drag(element: impl Widget<(), Theme, Renderer> + 'static, distance: f32) -> (usize, bool) {
    let mut simulator = simulate(
        scrollable(column![
            iced_widget::container(element).id("target"),
            space().height(2000)
        ])
        .width(Length::Fill)
        .height(300),
    );
    let before = visible_bounds(&mut simulator, "target");
    let center = before.expect("Target is visible").center();

    let _ = simulator.press_finger(center);
    let _ = simulator.move_finger(center - Vector::new(0.0, distance));
    let _ = simulator.lift_finger();

    // A scrollable applies its new offset on the next redraw
    simulator.draw(&Theme::Light);

    let after = visible_bounds(&mut simulator, "target");

    (simulator.into_messages().count(), after != before)
}

/// Drags each widget that acts on a press by `distance` pixels, checking the
/// produced messages and whether the list scrolled.
fn drag_pressables(distance: f32, expected_messages: usize, expected_scroll: bool) {
    let results = [
        ("button", drag(button("Press").on_press(()), distance)),
        (
            "checkbox",
            drag(checkbox(false).on_toggle(|_| ()), distance),
        ),
        ("toggler", drag(toggler(false).on_toggle(|_| ()), distance)),
        ("radio", drag(radio("Radio", 1, None, |_| ()), distance)),
        (
            "pick_list",
            drag(
                iced_widget::pick_list(Some("a"), ["a", "b"], |option: &&str| (*option).to_owned())
                    .on_select(|_| ())
                    .on_open(()),
                distance,
            ),
        ),
    ];

    for (id, (messages, scrolled)) in results {
        assert_eq!(messages, expected_messages, "messages of {id}");
        assert_eq!(scrolled, expected_scroll, "scroll of {id}");
    }
}

#[test]
fn drag_past_slop_scrolls_and_does_not_press() {
    drag_pressables(50.0, 0, true);
}

#[test]
fn drag_within_slop_presses() {
    drag_pressables(3.0, 1, false);
}

#[test]
fn drag_across_inner_scrollable_scrolls_outer() {
    // A vertical drag on a button in a horizontal carousel
    let carousel = scrollable(button("Press").on_press(()).width(3000))
        .horizontal()
        .width(Length::Fill);

    let (messages, scrolled) = drag(carousel, 50.0);

    assert_eq!(messages, 0);
    assert!(scrolled);
}

#[test]
fn tap_selects_pick_list_option() {
    let mut simulator = simulate(column![
        iced_widget::container(
            iced_widget::pick_list(None::<&str>, ["a", "b"], |option: &&str| {
                (*option).to_owned()
            })
            .on_select(|option| option.to_owned())
        )
        .id("list"),
        space().height(200),
    ]);

    let list = visible_bounds(&mut simulator, "list").expect("List is visible");
    let _ = simulator.tap(list.center());

    let option = simulator.find("b").expect("Find option");
    let _ = simulator.press_finger(option.bounds().center());
    assert_eq!(simulator.drain().count(), 0, "selection waits for the lift");

    let _ = simulator.lift_finger();
    assert_eq!(simulator.into_messages().last().as_deref(), Some("b"));
}

#[test]
fn tap_after_disabling_mid_press_works() {
    fn view(enabled: bool) -> impl Widget<(), Theme, Renderer> {
        iced_widget::container(checkbox(false).on_toggle_maybe(enabled.then_some(|_| ())))
            .id("checkbox")
    }

    let mut simulator = simulate(view(true));
    let center = visible_bounds(&mut simulator, "checkbox")
        .expect("Checkbox is visible")
        .center();

    let _ = simulator.press_finger(center);

    let mut simulator = simulator.rebuild(view(false));
    let _ = simulator.lift_finger();

    let mut simulator = simulator.rebuild(view(true));
    let _ = simulator.tap(center);

    assert_eq!(simulator.into_messages().count(), 1);
}

#[test]
fn mouse_area_is_released_when_drag_scrolls() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Message {
        Press,
        Release,
    }

    let mut simulator = simulate(
        scrollable(column![
            iced_widget::container(
                iced_widget::mouse_area(space().width(100).height(40))
                    .on_press(Message::Press)
                    .on_release(Message::Release)
            )
            .id("area"),
            space().height(2000)
        ])
        .height(300),
    );
    let center = visible_bounds(&mut simulator, "area")
        .expect("Area is visible")
        .center();

    let _ = simulator.press_finger(center);
    let _ = simulator.move_finger(center - Vector::new(0.0, 50.0));
    let _ = simulator.lift_finger();

    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        [Message::Press, Message::Release]
    );
}
