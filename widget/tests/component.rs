//! Tests for [`Component`]s with overlays.
use iced_test::Simulator;
use iced_test::simulator;
use iced_widget::core::{self, Point, Size, mouse};
use iced_widget::{Component, Renderer, Widget, button, component, popover, text, tooltip};

use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Pressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Pressed,
}

/// A [`Component`] whose view is a [`tooltip`](tooltip) over a button.
struct WithTooltip;

impl<'a> Component<'a, Message> for WithTooltip {
    type State = ();
    type Event = Event;

    fn update(&self, _state: &mut (), event: Event, _renderer: &Renderer) -> Option<Message> {
        (event == Self::Event::Pressed).then_some(Message::Pressed)
    }

    fn view(&self, _state: &()) -> impl Widget<Event> + 'a {
        tooltip(button("Press").on_press(Event::Pressed), "Hover me")
            .position(tooltip::Position::Top)
            .delay(Duration::ZERO)
    }
}

#[test]
fn component_with_overlay() {
    let component = component(WithTooltip);
    let mut simulator = Simulator::new(component);

    // Move the cursor over the button: the tooltip opens
    simulator.point_at(Point::new(10.0, 10.0));

    let _ = simulator.simulate([core::Event::Mouse(mouse::Event::CursorMoved {
        position: Point::new(10.0, 10.0),
    })]);

    // The tooltip overlay is part of the user interface now
    let found = simulator
        .find("Hover me")
        .expect("tooltip overlay should be present");
    assert_ne!(found.bounds().size(), Size::ZERO);

    // The tooltip does not block the button: clicking it still forwards the
    // component's message
    let _ = simulator.simulate(simulator::click());

    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        [Message::Pressed]
    );
}

/// A [`Component`] with a button in its [`popover`] that closes it.
struct Closable;

impl<'a> Component<'a, Event> for Closable {
    type State = bool;
    type Event = Event;

    fn update(&self, closed: &mut bool, _event: Event, _renderer: &Renderer) -> Option<Event> {
        *closed = true;
        None
    }

    fn view(&self, &closed: &bool) -> impl Widget<Event> + 'a {
        let label = if closed { "closed" } else { "open" };

        popover(
            text(label),
            (!closed).then(|| button("Close").on_press(Event::Pressed)),
        )
    }
}

/// A [`Component`] that only wraps a [`Closable`].
struct Wrapper;

impl<'a> Component<'a, Message> for Wrapper {
    type State = ();
    type Event = Event;

    fn update(&self, _state: &mut (), _event: Event, _renderer: &Renderer) -> Option<Message> {
        None
    }

    fn view(&self, _state: &()) -> impl Widget<Event> + 'a {
        component(Closable)
    }
}

#[test]
fn nested_component_with_overlay() {
    let mut simulator = Simulator::new(component(Wrapper));

    // Pressing the button in the inner popover changes the inner state
    let _ = simulator.click("Close").expect("popover should be open");

    // The inner view is rebuilt, even though the outer component did not change
    assert!(
        simulator.find("closed").is_ok(),
        "nested component should be rebuilt"
    );
}
