# Three functions, an if and a for.
function square(n) {
    return n * n
}

function total(values, count,    i, sum) {
    for(i = 1; i <= count; i++) {
        sum += values[i]
    }
    return sum
}

function describe(n) {
    if(n > 10) {
        return "big"
    }
    return "small"
}

BEGIN {
    print describe(square(4)), total(a, 0)
}
