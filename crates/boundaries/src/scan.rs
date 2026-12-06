use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

pub(crate) fn sequences(tokens: &TokenStream, visit: &mut impl FnMut(&[TokenTree])) {
    let trees: Vec<TokenTree> = tokens.clone().into_iter().collect();
    visit(&trees);
    for tree in &trees {
        if let TokenTree::Group(group) = tree {
            sequences(&group.stream(), visit);
        }
    }
}

pub(crate) fn string_literals(tokens: &TokenStream) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    sequences(tokens, &mut |trees| {
        for tree in trees {
            if let TokenTree::Literal(literal) = tree
                && let Ok(syn::Lit::Str(string)) = syn::parse_str::<syn::Lit>(&literal.to_string())
            {
                found.push((string.value(), literal.span().start().line));
            }
        }
    });
    found
}

pub(crate) fn is_ident(tree: Option<&TokenTree>, name: &str) -> bool {
    matches!(tree, Some(TokenTree::Ident(ident)) if ident == name)
}

pub(crate) fn is_punct(tree: Option<&TokenTree>, ch: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == ch)
}

pub(crate) fn is_lone_equals(trees: &[TokenTree], index: usize) -> bool {
    let Some(TokenTree::Punct(punct)) = trees.get(index) else {
        return false;
    };
    let previous_joins = index
        .checked_sub(1)
        .and_then(|previous| trees.get(previous))
        .is_some_and(|tree| matches!(tree, TokenTree::Punct(p) if p.spacing() == Spacing::Joint));
    let next = trees.get(index + 1);
    let joins_next =
        punct.spacing() == Spacing::Joint && (is_punct(next, '=') || is_punct(next, '>'));
    punct.as_char() == '=' && !previous_joins && !joins_next
}

pub(crate) fn is_path_separator(trees: &[TokenTree], index: usize) -> bool {
    matches!(trees.get(index), Some(TokenTree::Punct(p)) if p.as_char() == ':' && p.spacing() == Spacing::Joint)
        && is_punct(trees.get(index + 1), ':')
}

pub(crate) fn is_parens(tree: Option<&TokenTree>) -> bool {
    matches!(tree, Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis)
}

pub(crate) fn line(tree: &TokenTree) -> usize {
    tree.span().start().line
}

pub(crate) fn last_segment(path: &syn::Path) -> Option<String> {
    path.segments
        .last()
        .map(|segment| segment.ident.to_string())
}
