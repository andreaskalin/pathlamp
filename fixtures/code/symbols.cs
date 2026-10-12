// Symbols of a C# file.
//
// Definitions:
//   module Shapes
//   interface IArea
//   function Area
//   class Color
//   class Point
//   function Point
//   function Norm
//   function Area
namespace Shapes
{
    interface IArea
    {
        double Area();
    }

    enum Color { Red, Green }

    class Point : IArea
    {
        private readonly double x;

        public Point(double x)
        {
            this.x = x;
        }

        public double Norm()
        {
            return x * x;
        }

        public double Area() => Norm();
    }
}
