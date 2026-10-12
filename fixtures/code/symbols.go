// Symbols of a Go file.
//
// Definitions:
//   constant Unit
//   type Point
//   type Area
//   function Area
//   type Celsius
//   function Norm
//   function Scaled
//   function main
//
// Not told by the syntax: the package name, which has the scope of any
// variable; a struct from an interface from another named type, which
// are all a type.
package shapes

const Unit = 1.0

type Point struct {
	X, Y float64
}

type Area interface {
	Area() float64
}

type Celsius float64

func (p Point) Norm() float64 {
	return p.X*p.X + p.Y*p.Y
}

func Scaled(value float64) float64 {
	return value * Unit
}

func main() {
	p := Point{3, 4}
	_ = Scaled(p.Norm())
}
