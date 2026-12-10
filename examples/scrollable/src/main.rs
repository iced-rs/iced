//! A `scrollable` widget with alignment anchors and scroll operations.
use iced::widget::{
    button, column, container, operation, progress_bar, radio, row, scrollable, slider, space, text,
};
use iced::{Border, Center, Color, Fill, Task, Theme, Widget};

fn main() -> iced::Result {
    iced::application(
        ScrollableDemo::default,
        ScrollableDemo::update,
        ScrollableDemo::view,
    )
    .theme(ScrollableDemo::theme)
    .run()
}

struct ScrollableDemo {
    scrollable_direction: Direction,
    scrollbar_width: u32,
    scrollbar_margin: u32,
    scrollbar_padding: u32,
    scroller_width: u32,
    current_scroll_offset: scrollable::RelativeOffset,
    anchor: scrollable::Anchor,
    last_source: Option<scrollable::Source>,
}

#[derive(Debug, Clone, Eq, PartialEq, Copy)]
enum Direction {
    Vertical,
    Horizontal,
    Multi,
}

#[derive(Debug, Clone)]
enum Message {
    SwitchDirection(Direction),
    AlignmentChanged(scrollable::Anchor),
    ScrollbarWidthChanged(u32),
    ScrollbarMarginChanged(u32),
    ScrollbarPaddingChanged(u32),
    ScrollerWidthChanged(u32),
    ScrollToBeginning,
    ScrollToEnd,
    Scrolled(scrollable::Scroll),
}

impl ScrollableDemo {
    fn new() -> Self {
        ScrollableDemo {
            scrollable_direction: Direction::Vertical,
            scrollbar_width: 10,
            scrollbar_margin: 0,
            scrollbar_padding: 0,
            scroller_width: 10,
            current_scroll_offset: scrollable::RelativeOffset::START,
            anchor: scrollable::Anchor::Start,
            last_source: None,
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchDirection(direction) => {
                self.current_scroll_offset = scrollable::RelativeOffset::START;
                self.scrollable_direction = direction;

                operation::scrollable::snap_to(
                    SCROLLABLE,
                    self.current_scroll_offset,
                    operation::Animation::Auto,
                )
            }
            Message::AlignmentChanged(alignment) => {
                self.current_scroll_offset = scrollable::RelativeOffset::START;
                self.anchor = alignment;

                operation::scrollable::snap_to(
                    SCROLLABLE,
                    self.current_scroll_offset,
                    operation::Animation::Auto,
                )
            }
            Message::ScrollbarWidthChanged(width) => {
                self.scrollbar_width = width;

                Task::none()
            }
            Message::ScrollbarMarginChanged(margin) => {
                self.scrollbar_margin = margin;

                Task::none()
            }
            Message::ScrollbarPaddingChanged(padding) => {
                self.scrollbar_padding = padding;

                Task::none()
            }
            Message::ScrollerWidthChanged(width) => {
                self.scroller_width = width;

                Task::none()
            }
            Message::ScrollToBeginning => {
                self.current_scroll_offset = scrollable::RelativeOffset::START;

                operation::scrollable::snap_to(
                    SCROLLABLE,
                    self.current_scroll_offset,
                    operation::Animation::Auto,
                )
            }
            Message::ScrollToEnd => {
                self.current_scroll_offset = scrollable::RelativeOffset::END;

                operation::scrollable::snap_to(
                    SCROLLABLE,
                    self.current_scroll_offset,
                    operation::Animation::Auto,
                )
            }
            Message::Scrolled(scroll) => {
                self.current_scroll_offset = scroll.viewport.relative_offset();
                self.last_source = Some(scroll.source);

                Task::none()
            }
        }
    }

    fn view(&self) -> impl Widget<Message> {
        let scrollbar_width_slider =
            slider(0..=15, self.scrollbar_width, Message::ScrollbarWidthChanged);
        let scrollbar_margin_slider = slider(
            0..=15,
            self.scrollbar_margin,
            Message::ScrollbarMarginChanged,
        );
        let scrollbar_padding_slider = slider(
            0..=15,
            self.scrollbar_padding,
            Message::ScrollbarPaddingChanged,
        );
        let scroller_width_slider =
            slider(0..=15, self.scroller_width, Message::ScrollerWidthChanged);

        let scroll_slider_controls = column![
            text("Scrollbar width:"),
            scrollbar_width_slider,
            text("Scrollbar margin:"),
            scrollbar_margin_slider,
            text("Scrollbar padding:"),
            scrollbar_padding_slider,
            text("Scroller width:"),
            scroller_width_slider,
        ]
        .spacing(10);

        let scroll_orientation_controls = column![
            text("Scrollbar direction:"),
            radio(
                "Vertical",
                Direction::Vertical,
                Some(self.scrollable_direction),
                Message::SwitchDirection,
            ),
            radio(
                "Horizontal",
                Direction::Horizontal,
                Some(self.scrollable_direction),
                Message::SwitchDirection,
            ),
            radio(
                "Both!",
                Direction::Multi,
                Some(self.scrollable_direction),
                Message::SwitchDirection,
            ),
        ]
        .spacing(10);

        let scroll_alignment_controls = column![
            text("Scrollable alignment:"),
            radio(
                "Start",
                scrollable::Anchor::Start,
                Some(self.anchor),
                Message::AlignmentChanged,
            ),
            radio(
                "End",
                scrollable::Anchor::End,
                Some(self.anchor),
                Message::AlignmentChanged,
            )
        ]
        .spacing(10);

        let scroll_controls = row![
            scroll_slider_controls,
            scroll_orientation_controls,
            scroll_alignment_controls
        ]
        .spacing(20);

        let scroll_to_end_button = || {
            button("Scroll to end")
                .padding(10)
                .on_press(Message::ScrollToEnd)
        };

        let scroll_to_beginning_button = || {
            button("Scroll to beginning")
                .padding(10)
                .on_press(Message::ScrollToBeginning)
        };

        let scrollable_content = match self.scrollable_direction {
            Direction::Vertical => scrollable(
                column![
                    scroll_to_end_button(),
                    text("Beginning!"),
                    space().height(1200),
                    text("Middle!"),
                    space().height(1200),
                    text("End!"),
                    scroll_to_beginning_button(),
                ]
                .align_x(Center)
                .padding([40, 0])
                .spacing(40),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(self.scrollbar_width)
                    .margin(self.scrollbar_margin)
                    .padding(self.scrollbar_padding)
                    .scroller_width(self.scroller_width)
                    .anchor(self.anchor),
            ))
            .width(Fill)
            .height(Fill)
            .id(SCROLLABLE)
            .on_scroll(Message::Scrolled)
            .auto_scroll(true)
            .boxed(),
            Direction::Horizontal => scrollable(
                row![
                    scroll_to_end_button(),
                    text("Beginning!"),
                    space().width(1200),
                    text("Middle!"),
                    space().width(1200),
                    text("End!"),
                    scroll_to_beginning_button(),
                ]
                .height(450)
                .align_y(Center)
                .padding([0, 40])
                .spacing(40),
            )
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new()
                    .width(self.scrollbar_width)
                    .margin(self.scrollbar_margin)
                    .padding(self.scrollbar_padding)
                    .scroller_width(self.scroller_width)
                    .anchor(self.anchor),
            ))
            .width(Fill)
            .height(Fill)
            .id(SCROLLABLE)
            .on_scroll(Message::Scrolled)
            .auto_scroll(true)
            .boxed(),
            Direction::Multi => scrollable(
                //horizontal content
                row![
                    column![text("Let's do some scrolling!"), space().height(2400)],
                    scroll_to_end_button(),
                    text("Horizontal - Beginning!"),
                    space().width(1200),
                    //vertical content
                    column![
                        text("Horizontal - Middle!"),
                        scroll_to_end_button(),
                        text("Vertical - Beginning!"),
                        space().height(1200),
                        text("Vertical - Middle!"),
                        space().height(1200),
                        text("Vertical - End!"),
                        scroll_to_beginning_button(),
                        space().height(40),
                    ]
                    .spacing(40),
                    space().width(1200),
                    text("Horizontal - End!"),
                    scroll_to_beginning_button(),
                ]
                .align_y(Center)
                .padding([0, 40])
                .spacing(40),
            )
            .direction({
                let scrollbar = scrollable::Scrollbar::new()
                    .width(self.scrollbar_width)
                    .margin(self.scrollbar_margin)
                    .padding(self.scrollbar_padding)
                    .scroller_width(self.scroller_width)
                    .anchor(self.anchor);

                scrollable::Direction::Both {
                    horizontal: scrollbar,
                    vertical: scrollbar,
                }
            })
            .width(Fill)
            .height(Fill)
            .id(SCROLLABLE)
            .on_scroll(Message::Scrolled)
            .auto_scroll(true)
            .boxed(),
        };

        let progress_bars = match self.scrollable_direction {
            Direction::Vertical => progress_bar(0.0..=1.0, self.current_scroll_offset.y).boxed(),
            Direction::Horizontal => progress_bar(0.0..=1.0, self.current_scroll_offset.x)
                .style(progress_bar_custom_style)
                .boxed(),
            Direction::Multi => column![
                progress_bar(0.0..=1.0, self.current_scroll_offset.y),
                progress_bar(0.0..=1.0, self.current_scroll_offset.x)
                    .style(progress_bar_custom_style)
            ]
            .spacing(10)
            .boxed(),
        };

        let source = match self.last_source {
            Some(source) => text(format!("Source: {source:?}")),
            None => text("Source: ?"),
        };

        let scroll_info = row![progress_bars, source].align_y(Center).spacing(10);

        let content = column![scroll_controls, scrollable_content, scroll_info]
            .align_x(Center)
            .spacing(10);

        container(content).padding(20)
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

impl Default for ScrollableDemo {
    fn default() -> Self {
        Self::new()
    }
}

fn progress_bar_custom_style(theme: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: theme.palette().background.strong.color.into(),
        bar: Color::from_rgb8(250, 85, 134).into(),
        border: Border::default(),
    }
}

const SCROLLABLE: &str = "scrollable";
