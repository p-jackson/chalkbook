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

#[page("/_playground/{component}/{example}")]
pub(crate) async fn example_page(cx: &Cx) -> Result<impl View> {
    let found = examples::find(component(cx), example(cx)).ok_or_not_found()?;
    Ok(view! {
        <div data-playground-example=(found.id())>
            ((found.render)(cx))
        </div>
    })
}
