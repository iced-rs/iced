//! Tests for [`Checkbox`](iced_widget::checkbox::Checkbox).
use iced_test::Simulator;
use iced_widget::checkbox;
use iced_widget::core::widget::operation::{self, Operation};
use iced_widget::core::{Point, text};

#[test]
fn label_bounds_are_offset_past_the_checkbox_box() {
    let mut simulator = Simulator::<()>::new(checkbox(false).label("Hello, iced!"));

    let label = simulator.find("Hello, iced!").expect("find checkbox label");

    assert_eq!(label.bounds().x, 24.0);
    assert!(
        label.bounds().width > 16.0,
        "label width should match the text, not the checkbox box: {:?}",
        label.bounds()
    );

    let mut custom = Simulator::<()>::new(checkbox(false).size(20).spacing(12).label("Custom"));

    let custom_label = custom.find("Custom").expect("find custom checkbox label");

    assert_eq!(custom_label.bounds().x, 32.0);
}

#[test]
fn label_text_selection_aligns_with_label_bounds() {
    let mut simulator = Simulator::<()>::new(checkbox(false).label("Hello, iced!"));

    let label = simulator.find("Hello, iced!").expect("find checkbox label");
    let bounds = label.bounds();
    let mid_y = bounds.center_y();

    // Selecting across the first word at the label's actual x coordinates should
    // select from the beginning of the label, not 24px further right.
    let mut select = operation::text::select(
        Point::new(bounds.x, mid_y),
        Point::new(bounds.x + bounds.width * 0.5, mid_y),
        text::Target::Character,
    );
    simulator.operate(&mut select);

    let mut copy = operation::text::copy();
    simulator.operate(&mut operation::black_box(&mut copy));
    let selected = match copy.finish() {
        operation::Outcome::Some(text) => text,
        _ => String::new(),
    };

    assert!(
        selected.starts_with("Hello"),
        "expected selection starting at label origin to begin with \"Hello\", got {selected:?}"
    );

    // Selecting over the checkbox box itself (to the left of the label) should not
    // select the start of the label.
    let mut select_box = operation::text::select(
        Point::new(0.0, mid_y),
        Point::new(16.0, mid_y),
        text::Target::Character,
    );
    simulator.operate(&mut select_box);

    let mut copy_box = operation::text::copy();
    simulator.operate(&mut operation::black_box(&mut copy_box));
    let selected_box = match copy_box.finish() {
        operation::Outcome::Some(text) => text,
        _ => String::new(),
    };

    assert!(
        selected_box.is_empty(),
        "selecting over the checkbox box should not select label text, got {selected_box:?}"
    );
}
