// Rust `impl` blocks, labelled by what they are (P80): the struct is
// the one definition of `Point`, and each block holds its methods.
//
// Definitions, with tree-sitter:
//   class Point
//   class impl Point
//   method new
//   method norm
//   class impl Display for Point
//   method fmt
//   class Wrapper
//   class impl<T: Clone> From<T> for Wrapper<T>
//   method from
use std::fmt::{self, Display};

struct Point {
    x: f64,
    y: f64,
}

impl Point {
    fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    fn norm(&self) -> f64 {
        self.x * self.x + self.y * self.y
    }
}

impl Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

struct Wrapper<T>(T);

impl<T: Clone>
    From<T> for Wrapper<T>
{
    fn from(value: T) -> Self {
        Wrapper(value)
    }
}
