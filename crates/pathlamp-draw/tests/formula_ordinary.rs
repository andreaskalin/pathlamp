//! Formulas as people write them are drawn, each of a line of
//! `formula_ordinary.txt`: a command that they need is on the list.

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::painted;
use pathlamp_draw::formula_svg;

#[test]
fn ordinary_formulas_are_drawn() {
    let lines = include_str!("formula_ordinary.txt").lines();
    let formulas: Vec<&str> = lines.filter(|line| !line.starts_with("## ")).collect();
    assert!(formulas.len() >= 270, "{}", formulas.len());
    let mut refused = Vec::new();
    for tex in formulas {
        for block in [true, false] {
            match formula_svg(tex, block).map(|set| painted(&set)) {
                Ok(Ok(_)) => {}
                Ok(Err(wrong)) => refused.push(format!("{wrong}: {tex}")),
                Err(why) => refused.push(format!("{why:?}: {tex}")),
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
