//! `/_playground`: every `ui` component's named examples, each on its own page.
//! The `@visual` Playwright tests take a baseline of each one (ADR 0005), and
//! agents look at them through the Playwright MCP. Only in `test-support` builds.

use topcoat::{
    Result,
    context::Cx,
    router::{error::RouterErrorExt as _, href, page, path_param},
    view::{View, view},
};
use ui::{
    examples::{self, Example},
    layout::{screen::screen, section::section},
};

path_param!(component);
path_param!(example);

/// Lists every example, grouped by component, each linking to its own page.
#[page("/_playground")]
pub(crate) async fn index(cx: &Cx) -> Result<impl View> {
    let all: Vec<&'static Example> = examples::all().collect();
    let groups: Vec<(&'static str, Vec<&'static Example>)> = all
        .chunk_by(|a, b| a.component == b.component)
        .filter_map(|group| Some((group.first()?.component, group.to_vec())))
        .collect();
    Ok(view! {
        screen(
            title: "Playground",
            for (component, group) in groups {
                section(
                    title: component,
                    <ul>
                        for example in group {
                            <li>
                                <a href=(href!(example_page, component: example.component, example: example.name))>
                                    (example.id())
                                </a>
                            </li>
                        }
                    </ul>
                )
            }
        )
    })
}

/// One example, alone on the page. 404 for an unknown component or name.
#[page("/_playground/{component}/{example}")]
pub(crate) async fn example_page(cx: &Cx) -> Result<impl View> {
    let found = examples::find(component(cx), example(cx)).ok_or_not_found()?;
    Ok(view! {
        <div data-playground-example=(found.id())>
            ((found.render)(cx))
        </div>
    })
}
