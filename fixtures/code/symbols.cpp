// Symbols of a C++ file: the macro is a macro, the class a class.
//
// Definitions:
//   macro LIMIT
//   module geometry
//   class Point
//   function norm
//   function scaled
//   function scaled
//   function total
//   function main
//
// Not told by the syntax: a member's declaration from its definition,
// so `scaled` is listed at both, the second without its `Point::`.
//
// With tree-sitter, the members are methods one level inside the
// class, and the out-of-class `Point::scaled` is a method at the top:
// tree-sitter-cpp's query captures a declarator with a scope as
// `@definition.method`. The query has no macros and no namespaces.
//
// With tree-sitter:
//   class Point 1
//   method norm 2
//   method scaled 2
//   method scaled 1
//   function total 1
//   function main 1
#include <vector>

#define LIMIT 16

namespace geometry {

class Point {
public:
    double x;
    double y;

    double norm() const { return x * x + y * y; }
    double scaled(double factor) const;
};

double Point::scaled(double factor) const {
    return norm() * factor;
}

template <typename T>
T total(const std::vector<T> &values) {
    T sum = T();
    for (const T &value : values) {
        sum += value;
    }
    return sum;
}

}  // namespace geometry

int main() {
    geometry::Point p{3.0, 4.0};
    return p.scaled(2.0) > LIMIT ? 1 : 0;
}
