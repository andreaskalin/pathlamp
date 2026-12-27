//! For documents with formulas put at random among prices, shell variables
//! and ordinary markdown, the highlighting job gives each formula the classes
//! that it has alone, and nothing outside a formula any that it did not have
//! (markdown 6, tex-colours). `test-support/formulas.rs` writes the documents
//! and knows their formulas.

#[path = "../../../test-support/tex_classes.rs"]
mod tex_classes;
#[path = "../../../test-support/formulas.rs"]
mod written;

use std::cell::RefCell;

use proptest::prelude::*;
use tex_classes::{Classes, Reader, told};
use written::documents;

/// The one line of code in the documents that are written, in a fence of
/// `sh`, and its classes there.
const CODE: &str = "echo $A$ $x$";

fn of_code(reader: &mut Reader) -> Classes {
    let fence = format!("```sh\n{CODE}\n```\n");
    let classes = reader.tokens(&fence).into_iter();
    classes
        .map(|(at, class)| (at - "```sh\n".len(), class))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn each_formula_has_the_classes_it_has_alone_and_nothing_else_any(written in documents()) {
        // The syntaxes are loaded once.
        thread_local!(static READER: RefCell<Reader> = RefCell::default());
        READER.with_borrow_mut(|reader| {
            let md = &written.md;
            let mut expected = Classes::new();
            for formula in &written.formulas {
                let classes = reader.formula(md, formula.source.clone(), &formula.tex);
                expected.extend(classes);
            }
            let code = of_code(reader);
            for (start, _) in md.match_indices(CODE) {
                expected.extend(code.iter().map(|(at, class)| (start + at, class.clone())));
            }
            let found = reader.tokens(md);
            prop_assert_eq!(told(md, &found), told(md, &expected), "{:?}", md);
            Ok(())
        })?;
    }
}
