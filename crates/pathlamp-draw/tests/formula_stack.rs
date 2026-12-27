//! Formulas within each other as deep as they are let be fit the stack of a
//! job, also in a debug build. In a file of its own: a stack that is too small
//! ends the whole program.

#![cfg(feature = "pictures")]

use pathlamp_draw::{NotDrawn, formula_svg};

/// The stack of a thread that is given no other.
const STACK: usize = 2 * 1024 * 1024;

/// What a formula may be put in, each of which the library reads or lays out
/// in a way of its own.
const AROUND: [(&str, &str); 15] = [
    ("{", "}"),
    (r"\hat{", "}"),
    (r"\not{", "}"),
    (r"\mathbf{", "}"),
    (r"\sqrt[{", "}]{x}"),
    (r"\overset{x}{", "}"),
    (r"\underbrace{x}_{", "}"),
    (r"\xrightarrow[{", "}]{x}"),
    (r"\left(", r"\right)"),
    (r"\substack{", "}"),
    (r"\begin{array}{c}", r"\end{array}"),
    (r"\text{$", "$}"),
    (r"\text{\textcolor{red}{$", "$}}"),
    (r"\rotatebox{45}{$", "$}"),
    (r"\color{red}\displaystyle{", "}"),
];

#[test]
fn whatever_is_in_each_other_fits_the_stack() {
    let answers = || {
        for (open, close) in AROUND {
            for levels in [5, 20, 30, 40, 50, 60, 64, 70] {
                let tex = format!("{}x{}", open.repeat(levels), close.repeat(levels));
                let answer = formula_svg(&tex, true).map(|_| ());
                match levels {
                    5 => assert_eq!(answer, Ok(()), "{open}"),
                    70 => assert_eq!(answer, Err(NotDrawn::Invalid), "{open}"),
                    _ => {}
                }
            }
        }
        // Each in the next.
        let all = |end: usize| AROUND.iter().cycle().take(end);
        for end in 1..70 {
            let open: String = all(end).map(|(open, _)| *open).collect();
            let close: Vec<_> = all(end).map(|(_, close)| *close).collect();
            let close: String = close.into_iter().rev().collect();
            let _ = formula_svg(&format!("{open}x{close}"), true);
        }
    };
    let job = std::thread::Builder::new().stack_size(STACK);
    job.spawn(answers).unwrap().join().unwrap();
}
