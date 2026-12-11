# Accessibility

Iced provides keyboard events and widget focus operations. These are
building blocks, not a guarantee that an application can be used without
a mouse or with a screen reader.

## Keyboard navigation

Applications can subscribe to unhandled keyboard events with `iced::keyboard::listen`.
The [Todos example](examples/todos/src/main.rs) handles Tab and Shift+Tab by
returning `iced::widget::operation::focus_next` and `focus_previous` tasks,
respectively. These operations visit widgets that participate in focus
operations, such as text inputs and text editors. They do not make every
control focusable or give it a keyboard action. See
[keyboard navigation limitations (#489)](https://github.com/iced-rs/iced/issues/489).

## Screen readers

Iced does not currently expose its widget tree to operating-system screen
readers. Keyboard focus is separate from that integration. See
[the accessibility discussion (#282)](https://github.com/iced-rs/iced/issues/282)
and [the implementation issue (#552)](https://github.com/iced-rs/iced/issues/552).
