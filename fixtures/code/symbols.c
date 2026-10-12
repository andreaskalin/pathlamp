// Symbols of a C file.
//
// Definitions:
//   macro MAX_POINTS
//   macro SQUARE
//   class point
//   type point_t
//   class color
//   function scaled
//   function norm
//   function scaled
//   function main
//
// Not told by the syntax: a prototype from a definition, so `scaled`
// is listed at both.
#include <stdio.h>

#define MAX_POINTS 16
#define SQUARE(x) ((x) * (x))

struct point {
    double x;
    double y;
};

typedef struct point point_t;

enum color { RED, GREEN };

static double scaled(double value);

double norm(const point_t *p) {
    return SQUARE(p->x) + SQUARE(p->y);
}

static double scaled(double value) {
    return value * 2.0;
}

int main(void) {
    point_t p = {3.0, 4.0};
    printf("%f\n", scaled(norm(&p)));
    return 0;
}
