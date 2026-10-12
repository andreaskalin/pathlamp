// Symbols of a TypeScript file: four definitions, and ten type
// annotations that are none.
//
// Definitions:
//   interface Shape
//   class Circle
//   type Pair
//   function describe
interface Shape {
    name: string;
    sides: number;
    origin: Pair;
}

class Circle implements Shape {
    name: string = "circle";
    sides: number = 0;
    origin: Pair = [0, 0];
    radius: number = 1;
}

type Pair = [number, number];

function describe(shape: Shape, scale: number): string {
    return shape.name + scale;
}
