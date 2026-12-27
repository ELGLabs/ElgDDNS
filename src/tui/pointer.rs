//! Use the same hit areas for rendering and handling mouse input.
use crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Key(KeyCode),
    SelectHost(usize),
}

impl From<KeyCode> for Action {
    fn from(key: KeyCode) -> Self {
        Self::Key(key)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub bounds: Rect,
    pub key: Action,
}

#[derive(Default)]
pub struct Pointer {
    pub hits: Vec<Hit>,
    pub hover: Option<Action>,
    pressed: Option<Hit>,
    pub selecting: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Response {
    Ignore,
    Repaint,
    Activate(Action),
}

impl Pointer {
    pub fn reset(&mut self) {
        self.hover = None;
        self.pressed = None;
    }

    pub fn respond(&mut self, mouse: MouseEvent) -> Response {
        if self.selecting {
            return Response::Ignore;
        }
        let position = Position::new(mouse.column, mouse.row);
        let hit = self
            .hits
            .iter()
            .find(|h| h.bounds.contains(position))
            .copied();
        let previous = self.hover;
        self.hover = hit.map(|h| h.key);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.pressed = hit,
            MouseEventKind::Up(MouseButton::Left) => {
                if let Some(button) = self.pressed.take()
                    && Some(button) == hit
                {
                    self.hover = None;
                    return Response::Activate(button.key);
                }
            }
            MouseEventKind::Moved => {}
            _ => self.pressed = None,
        }
        if previous != self.hover {
            Response::Repaint
        } else {
            Response::Ignore
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyModifiers, MouseButton::Left, MouseEventKind::*};

    fn event(kind: MouseEventKind, column: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column,
            row: 3,
            modifiers: KeyModifiers::NONE,
        }
    }

    #[test]
    fn click_requires_matching_press_and_release_without_drag() {
        let key = Action::Key(KeyCode::Char('y'));
        let mut p = Pointer::default();
        p.hits.push(Hit {
            bounds: Rect::new(2, 3, 10, 1),
            key,
        });
        assert_eq!(p.respond(event(Down(Left), 3)), Response::Repaint);
        assert_eq!(p.respond(event(Up(Left), 12)), Response::Repaint);
        p.respond(event(Down(Left), 3));
        p.respond(event(Drag(Left), 4));
        assert_eq!(p.respond(event(Up(Left), 3)), Response::Ignore);
        p.respond(event(Down(Left), 4));
        p.reset();
        assert_eq!(p.respond(event(Up(Left), 4)), Response::Repaint);
        p.respond(event(Down(Left), 4));
        assert_eq!(p.respond(event(Up(Left), 4)), Response::Activate(key));
        p.selecting = true;
        assert_eq!(p.respond(event(Down(Left), 4)), Response::Ignore);
        assert_eq!(p.respond(event(Up(Left), 4)), Response::Ignore);
    }
}
