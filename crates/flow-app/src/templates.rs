//! The example flows, built into the app so that everyone has them.

pub struct Template {
    pub id: &'static str,
    pub text: &'static str,
}

macro_rules! example {
    ($id:literal) => {
        Template {
            id: $id,
            text: include_str!(concat!("../../../examples/flows/", $id, ".md")),
        }
    };
}

/// The simplest first: it is the one a new person is offered.
const ALL: &[Template] = &[
    example!("hello"),
    example!("second-opinion"),
    example!("look-from-three-sides"),
    example!("improve-until-good"),
    example!("weekly-update"),
    example!("research-swarm"),
    example!("write-review-rewrite"),
];

pub fn templates() -> &'static [Template] {
    ALL
}
