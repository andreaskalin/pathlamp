// Symbols of a Java file.
//
// Definitions:
//   module shapes
//   class Area
//   function area
//   class Color
//   constant GREEN
//   class Symbols
//   constant UNIT
//   function Symbols
//   function norm
//   function area
//   function main
//
// Not told by the syntax: an interface from a class; the first
// constant of an enum (`RED`), which it takes for a class name.
package shapes;

interface Area {
    double area();
}

enum Color { RED, GREEN }

class Symbols implements Area {
    static final double UNIT = 1.0;
    private final double x;

    Symbols(double x) {
        this.x = x;
    }

    double norm() {
        return x * x * UNIT;
    }

    public double area() {
        return norm();
    }

    public static void main(String[] args) {
        System.out.println(new Symbols(3.0).area());
    }
}
