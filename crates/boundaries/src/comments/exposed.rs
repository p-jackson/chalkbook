use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
};

use syn::spanned::Spanned as _;

pub(super) type DocLines = HashSet<(PathBuf, usize)>;

pub(super) fn doc_lines(root: &Path) -> io::Result<DocLines> {
    let mut lines = DocLines::new();
    let crates = root.join("crates");
    if !crates.is_dir() {
        return Ok(lines);
    }
    let mut library_roots = Vec::new();
    for entry in std::fs::read_dir(&crates)? {
        let lib = entry?.path().join("src/lib.rs");
        if lib.is_file()
            && let Ok(relative) = lib.strip_prefix(root)
        {
            library_roots.push(relative.to_path_buf());
        }
    }
    for lib in library_roots {
        let library = Library::load(root, &lib)?;
        library.collect(&mut lines);
    }
    Ok(lines)
}

struct Module {
    file: PathBuf,
    parent: Option<usize>,
    children: Vec<Child>,
    items: Vec<syn::Item>,
}

struct Child {
    name: String,
    module: usize,
    public: bool,
}

struct Library {
    modules: Vec<Module>,
    reachable: Vec<bool>,
    reexported: HashSet<(usize, String)>,
    globbed: HashSet<usize>,
    exposed_types: HashSet<String>,
}

impl Library {
    fn load(root: &Path, lib: &Path) -> io::Result<Self> {
        let mut modules = vec![Module {
            file: lib.to_path_buf(),
            parent: None,
            children: Vec::new(),
            items: parse(root, lib)?.items,
        }];
        let mut dirs = vec![lib.parent().map_or_else(PathBuf::new, Path::to_path_buf)];
        let mut next = 0;
        while let Some(module) = modules.get(next) {
            let dir = dirs.get(next).cloned().unwrap_or_default();
            let file = module.file.clone();
            let declared: Vec<syn::ItemMod> = module
                .items
                .iter()
                .filter_map(|item| match item {
                    syn::Item::Mod(declared) if !is_test_only(&declared.attrs) => {
                        Some(declared.clone())
                    }
                    syn::Item::Mod(_) | syn::Item::Verbatim(_) | _ => None,
                })
                .collect();
            for declared in declared {
                let name = declared.ident.to_string();
                let child_dir = dir.join(&name);
                let (child_file, items) = if let Some((_, items)) = declared.content {
                    (file.clone(), items)
                } else {
                    let flat = dir.join(format!("{name}.rs"));
                    let found = if root.join(&flat).is_file() {
                        flat
                    } else {
                        child_dir.join("mod.rs")
                    };
                    let items = parse(root, &found)?.items;
                    (found, items)
                };
                let index = modules.len();
                modules.push(Module {
                    file: child_file,
                    parent: Some(next),
                    children: Vec::new(),
                    items,
                });
                dirs.push(child_dir);
                if let Some(parent) = modules.get_mut(next) {
                    parent.children.push(Child {
                        name,
                        module: index,
                        public: is_public(&declared.vis),
                    });
                }
            }
            next += 1;
        }
        let mut library = Self {
            reachable: vec![false; modules.len()],
            modules,
            reexported: HashSet::new(),
            globbed: HashSet::new(),
            exposed_types: HashSet::new(),
        };
        library.resolve_reachability();
        library.exposed_types = library.find_exposed_types();
        Ok(library)
    }

    fn resolve_reachability(&mut self) {
        if let Some(root) = self.reachable.first_mut() {
            *root = true;
        }
        loop {
            let mut changed = false;
            for index in 0..self.modules.len() {
                if !self.is_reachable(index) {
                    continue;
                }
                let mut newly_reachable = Vec::new();
                let mut reexports = Vec::new();
                if let Some(module) = self.modules.get(index) {
                    newly_reachable.extend(
                        module
                            .children
                            .iter()
                            .filter(|child| child.public)
                            .map(|child| child.module),
                    );
                    for item in &module.items {
                        if let syn::Item::Use(used) = item
                            && is_public(&used.vis)
                            && !is_test_only(&used.attrs)
                        {
                            flatten_use(&used.tree, Vec::new(), &mut reexports);
                        }
                    }
                }
                for (path, leaf) in reexports {
                    let Some(target) = self.resolve(index, &path) else {
                        continue;
                    };
                    match leaf {
                        Leaf::Glob => {
                            changed |= self.globbed.insert(target);
                            if let Some(module) = self.modules.get(target) {
                                newly_reachable.extend(
                                    module
                                        .children
                                        .iter()
                                        .filter(|child| child.public)
                                        .map(|child| child.module),
                                );
                            }
                        }
                        Leaf::Itself => newly_reachable.push(target),
                        Leaf::Name(name) => {
                            if let Some(child) = self.child(target, &name) {
                                newly_reachable.push(child);
                            }
                            changed |= self.reexported.insert((target, name));
                        }
                    }
                }
                for module in newly_reachable {
                    if let Some(reachable) = self.reachable.get_mut(module)
                        && !*reachable
                    {
                        *reachable = true;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    fn is_reachable(&self, module: usize) -> bool {
        self.reachable.get(module).copied().unwrap_or(false)
    }

    fn child(&self, module: usize, name: &str) -> Option<usize> {
        self.modules
            .get(module)?
            .children
            .iter()
            .find(|child| child.name == name)
            .map(|child| child.module)
    }

    fn resolve(&self, from: usize, path: &[String]) -> Option<usize> {
        let mut current = from;
        for segment in path {
            current = match segment.as_str() {
                "crate" => 0,
                "self" => current,
                "super" => self.modules.get(current)?.parent?,
                name => self.child(current, name)?,
            };
        }
        Some(current)
    }

    fn exposes(&self, module: usize, name: &str, visibility: &syn::Visibility) -> bool {
        is_public(visibility)
            && (self.is_reachable(module)
                || self.globbed.contains(&module)
                || self.reexported.contains(&(module, name.to_owned())))
    }

    fn find_exposed_types(&self) -> HashSet<String> {
        let mut types = HashSet::new();
        for (index, module) in self.modules.iter().enumerate() {
            for item in &module.items {
                let named = match item {
                    syn::Item::Struct(item) => Some((&item.ident, &item.vis)),
                    syn::Item::Enum(item) => Some((&item.ident, &item.vis)),
                    syn::Item::Union(item) => Some((&item.ident, &item.vis)),
                    syn::Item::Type(item) => Some((&item.ident, &item.vis)),
                    syn::Item::Trait(item) => Some((&item.ident, &item.vis)),
                    syn::Item::Verbatim(_) | _ => None,
                };
                if let Some((ident, visibility)) = named
                    && self.exposes(index, &ident.to_string(), visibility)
                {
                    types.insert(ident.to_string());
                }
            }
        }
        types
    }

    fn collect(&self, lines: &mut DocLines) {
        for (index, module) in self.modules.iter().enumerate() {
            let mut add = |attrs: &[syn::Attribute]| {
                for line in outer_doc_lines(attrs) {
                    lines.insert((module.file.clone(), line));
                }
            };
            for item in &module.items {
                if is_test_only(item_attrs(item)) {
                    continue;
                }
                self.collect_item(index, item, &mut add);
            }
        }
    }

    fn collect_item(
        &self,
        module: usize,
        item: &syn::Item,
        add: &mut impl FnMut(&[syn::Attribute]),
    ) {
        let exposes = |ident: &syn::Ident, visibility: &syn::Visibility| {
            self.exposes(module, &ident.to_string(), visibility)
        };
        match item {
            syn::Item::Struct(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                    public_fields(item.fields.iter(), add);
                }
            }
            syn::Item::Union(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                    public_fields(item.fields.named.iter(), add);
                }
            }
            syn::Item::Enum(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                    for variant in &item.variants {
                        add(&variant.attrs);
                        for field in &variant.fields {
                            add(&field.attrs);
                        }
                    }
                }
            }
            syn::Item::Trait(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                    for trait_item in &item.items {
                        add(trait_item_attrs(trait_item));
                    }
                }
            }
            syn::Item::Fn(item) => {
                if exposes(&item.sig.ident, &item.vis) {
                    add(&item.attrs);
                    parameters(&item.sig, add);
                }
            }
            syn::Item::Const(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                }
            }
            syn::Item::Static(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                }
            }
            syn::Item::Type(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                }
            }
            syn::Item::TraitAlias(item) => {
                if exposes(&item.ident, &item.vis) {
                    add(&item.attrs);
                }
            }
            syn::Item::Mod(item) => {
                if self
                    .child(module, &item.ident.to_string())
                    .is_some_and(|child| self.is_reachable(child))
                {
                    add(&item.attrs);
                }
            }
            syn::Item::Use(item) => {
                if is_public(&item.vis) && self.is_reachable(module) {
                    add(&item.attrs);
                }
            }
            syn::Item::Macro(item) => {
                if is_macro_export(&item.attrs) {
                    add(&item.attrs);
                }
            }
            syn::Item::Impl(item) => self.collect_impl(item, add),
            syn::Item::ExternCrate(_) | syn::Item::ForeignMod(_) | syn::Item::Verbatim(_) | _ => {}
        }
    }

    fn collect_impl(&self, item: &syn::ItemImpl, add: &mut impl FnMut(&[syn::Attribute])) {
        let syn::Type::Path(self_type) = &*item.self_ty else {
            return;
        };
        let exposed = self_type
            .path
            .segments
            .last()
            .is_some_and(|segment| self.exposed_types.contains(&segment.ident.to_string()));
        if !exposed {
            return;
        }
        add(&item.attrs);
        let trait_impl = item.trait_.is_some();
        for impl_item in &item.items {
            let visibility = match impl_item {
                syn::ImplItem::Fn(inner) => Some(&inner.vis),
                syn::ImplItem::Const(inner) => Some(&inner.vis),
                syn::ImplItem::Type(inner) => Some(&inner.vis),
                syn::ImplItem::Macro(_) | syn::ImplItem::Verbatim(_) | _ => None,
            };
            if trait_impl || visibility.is_some_and(is_public) {
                add(impl_item_attrs(impl_item));
                if let syn::ImplItem::Fn(method) = impl_item {
                    parameters(&method.sig, add);
                }
            }
        }
    }
}

enum Leaf {
    Name(String),
    Itself,
    Glob,
}

fn flatten_use(tree: &syn::UseTree, prefix: Vec<String>, out: &mut Vec<(Vec<String>, Leaf)>) {
    match tree {
        syn::UseTree::Path(path) => {
            let mut prefix = prefix;
            prefix.push(path.ident.to_string());
            flatten_use(&path.tree, prefix, out);
        }
        syn::UseTree::Name(name) if name.ident == "self" => out.push((prefix, Leaf::Itself)),
        syn::UseTree::Name(name) => out.push((prefix, Leaf::Name(name.ident.to_string()))),
        syn::UseTree::Rename(rename) if rename.ident == "self" => out.push((prefix, Leaf::Itself)),
        syn::UseTree::Rename(rename) => {
            out.push((prefix, Leaf::Name(rename.ident.to_string())));
        }
        syn::UseTree::Glob(_) => out.push((prefix, Leaf::Glob)),
        syn::UseTree::Group(group) => {
            for tree in &group.items {
                flatten_use(tree, prefix.clone(), out);
            }
        }
    }
}

fn parameters(signature: &syn::Signature, add: &mut impl FnMut(&[syn::Attribute])) {
    for input in &signature.inputs {
        match input {
            syn::FnArg::Receiver(receiver) => add(&receiver.attrs),
            syn::FnArg::Typed(typed) => add(&typed.attrs),
        }
    }
}

fn public_fields<'a>(
    fields: impl Iterator<Item = &'a syn::Field>,
    add: &mut impl FnMut(&[syn::Attribute]),
) {
    for field in fields.filter(|field| is_public(&field.vis)) {
        add(&field.attrs);
    }
}

fn parse(root: &Path, file: &Path) -> io::Result<syn::File> {
    let text = std::fs::read_to_string(root.join(file))
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", file.display())))?;
    syn::parse_file(&text).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "{}:{}: couldn't parse: {error}",
                file.display(),
                error.span().start().line
            ),
        )
    })
}

fn is_public(visibility: &syn::Visibility) -> bool {
    matches!(visibility, syn::Visibility::Public(_))
}

fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr.meta.require_list().is_ok_and(|list| {
                list.tokens.clone().into_iter().any(
                |token| matches!(token, proc_macro2::TokenTree::Ident(ident) if ident == "test"),
            )
            })
    })
}

fn is_macro_export(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .any(|attr| attr.path().is_ident("macro_export"))
}

fn outer_doc_lines(attrs: &[syn::Attribute]) -> impl Iterator<Item = usize> + '_ {
    attrs
        .iter()
        .filter(|attr| matches!(attr.style, syn::AttrStyle::Outer) && attr.path().is_ident("doc"))
        .map(|attr| attr.span().start().line)
}

fn item_attrs(item: &syn::Item) -> &[syn::Attribute] {
    match item {
        syn::Item::Const(item) => &item.attrs,
        syn::Item::Enum(item) => &item.attrs,
        syn::Item::ExternCrate(item) => &item.attrs,
        syn::Item::Fn(item) => &item.attrs,
        syn::Item::ForeignMod(item) => &item.attrs,
        syn::Item::Impl(item) => &item.attrs,
        syn::Item::Macro(item) => &item.attrs,
        syn::Item::Mod(item) => &item.attrs,
        syn::Item::Static(item) => &item.attrs,
        syn::Item::Struct(item) => &item.attrs,
        syn::Item::Trait(item) => &item.attrs,
        syn::Item::TraitAlias(item) => &item.attrs,
        syn::Item::Type(item) => &item.attrs,
        syn::Item::Union(item) => &item.attrs,
        syn::Item::Use(item) => &item.attrs,
        syn::Item::Verbatim(_) | _ => &[],
    }
}

fn trait_item_attrs(item: &syn::TraitItem) -> &[syn::Attribute] {
    match item {
        syn::TraitItem::Const(item) => &item.attrs,
        syn::TraitItem::Fn(item) => &item.attrs,
        syn::TraitItem::Type(item) => &item.attrs,
        syn::TraitItem::Macro(item) => &item.attrs,
        syn::TraitItem::Verbatim(_) | _ => &[],
    }
}

fn impl_item_attrs(item: &syn::ImplItem) -> &[syn::Attribute] {
    match item {
        syn::ImplItem::Const(item) => &item.attrs,
        syn::ImplItem::Fn(item) => &item.attrs,
        syn::ImplItem::Type(item) => &item.attrs,
        syn::ImplItem::Macro(item) => &item.attrs,
        syn::ImplItem::Verbatim(_) | _ => &[],
    }
}
