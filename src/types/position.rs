//! Zero-based `(line, col)` cursor position in the buffer.

/// Ordered by line, then column (field order matters for the derived `Ord`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    line: usize,
    col: usize,
}

impl Position {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn col(&self) -> usize {
        self.col
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_position_with_correct_values() {
        let pos = Position::new(3, 7);

        assert_eq!(pos.line(), 3);
        assert_eq!(pos.col(), 7);
    }

    #[test]
    fn should_be_equal_when_same_line_and_col() {
        let a = Position::new(0, 0);
        let b = Position::new(0, 0);

        assert_eq!(a, b);
    }

    #[test]
    fn should_not_be_equal_when_different() {
        let a = Position::new(1, 2);
        let b = Position::new(2, 1);

        assert_ne!(a, b);
    }
}
