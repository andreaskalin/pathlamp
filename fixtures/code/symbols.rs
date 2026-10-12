// Symbols of a Rust file: every kind of definition the outline shows,
// and call sites.
//
// Definitions:
//   module geometry
//   constant UNIT
//   class Point
//   class Shape
//   interface Area
//   function area
//   function new
//   function norm
//   macro square
//   function scaled
//   function total
//   function main
//
// References:
//   function scaled
//   function norm
//   function new
//   function total
//   function scaled
//   function total
//
// The constant UNIT is told from its use by the word before it, and the
// path call Point::new by the `::` before and the `(` after.
mod geometry {
    pub const UNIT: f64 = 1.0;
}

struct Point {
    x: f64,
    y: f64,
}

enum Shape {
    Dot(Point),
    Empty,
}

trait Area {
    fn area(&self) -> f64;
}

impl Point {
    fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    fn norm(&self) -> f64 {
        square!(self.x) + square!(self.y)
    }
}

macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}

fn scaled(value: f64) -> f64 {
    value * geometry::UNIT
}

fn total(point: &Point) -> f64 {
    scaled(point.norm())
}

fn main() {
    let point = Point::new(3.0, 4.0);
    let sum = total(&point);
    let twice = scaled(sum) * 2.0;
    let again = total(&point) + twice;
}
