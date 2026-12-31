//! Reads the source of the engine crates and writes down what each of them offers: every public
//! module, type, field, function and constant, with its signature and its own documentation.

use std::{
    fmt::Write,
    path::{Path, PathBuf},
};
use syn::{Attribute, ImplItem, Item, ItemImpl, ItemUse, UseTree, Visibility};

/// Where the pages go, from the root of the repository.
pub const DOCS_FOLDER: &str = "docs/api";

/// One Markdown file.
pub struct Page {
    pub file_name: String,
    pub markdown: String,
}

/// The root of the repository this tool was built in.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Crates that stand elsewhere: their names, and where they are.
const OTHERS: &[(&str, &str)] = &[("gos_core", "gos-engine/core")];

/// A page for every crate in `crates/` and of [`OTHERS`], and `README.md`, which lists all of their modules.
pub fn pages() -> Vec<Page> {
    let mut crates: Vec<(String, PathBuf)> = std::fs::read_dir(repository().join("crates")).expect("the crates folder").filter_map(|entry| Some(entry.ok()?.path())).filter(|path| path.join("src/lib.rs").exists())
        .map(|path| (path.file_name().expect("a crate has a name").to_string_lossy().into_owned(), path)).chain(OTHERS.iter().map(|(name, folder)| (name.to_string(), repository().join(folder)))).collect();
    crates.sort();
    let mut index = String::from(
        "# Engine API\n\nGenerated from the source by `cargo run -p api_docs`; do not edit by hand.\n\
         Look here before writing anything: if the engine has it, use it. If it does not and another\n\
         game could want it, add it to the engine (see `AGENTS.md`).\n",
    );
    let mut pages = Vec::new();
    for (name, folder) in crates {
        let root = Module::read(name.clone(), &folder.join("src/lib.rs"), &folder.join("src"));
        let _ = write!(index, "\n## [`{name}`]({name}.md)\n\n{}\n\n", first_paragraph(&root.documentation));
        let mut markdown = format!("# `{name}`\n\nGenerated from the source by `cargo run -p api_docs`; do not edit by hand.\n");
        root.write(&mut markdown);
        root.write_index(&mut index, &format!("{name}.md"));
        pages.push(Page { file_name: format!("{name}.md"), markdown });
    }
    pages.push(Page { file_name: "README.md".into(), markdown: index });
    pages
}

/// A public module: what it says of itself and what it holds.
struct Module {
    /// As it is written in a `use`.
    path: String,
    documentation: String,
    entries: Vec<Entry>,
    children: Vec<Module>,
}

/// One public thing in a module.
struct Entry {
    signature: String,
    documentation: String,
    /// Associated functions and constants.
    methods: Vec<Entry>,
    /// Of a type, so that its `impl` blocks find it.
    type_name: Option<String>,
}

impl Module {
    fn read(path: String, file: &Path, children_folder: &Path) -> Self {
        let source = std::fs::read_to_string(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let parsed = syn::parse_file(&source).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        Self::from_items(path, documentation(&parsed.attrs), &parsed.items, file.parent().expect("a file is in a folder"), children_folder)
    }

    fn from_items(path: String, documentation_text: String, items: &[Item], source_folder: &Path, children_folder: &Path) -> Self {
        let mut module = Self { path, documentation: documentation_text, entries: Vec::new(), children: Vec::new() };
        let mut implementations = Vec::new();
        for item in items {
            match item {
                Item::Mod(child) if !is_hidden(&child.attrs) => {
                    let name = child.ident.to_string();
                    let child_path = format!("{}::{name}", module.path);
                    let own_folder = children_folder.join(&name);
                    let read = match &child.content {
                        Some((_, items)) => Self::from_items(child_path, documentation(&child.attrs), items, &own_folder, &own_folder),
                        None => {
                            let beside = children_folder.join(format!("{name}.rs"));
                            let file = match named_file(&child.attrs) {
                                // `#[path]` counts from where the parent's own file is.
                                Some(named) => source_folder.join(named),
                                None if beside.exists() => beside,
                                None => own_folder.join("mod.rs"),
                            };
                            Self::read(child_path, &file, &own_folder)
                        }
                    };
                    if is_public(&child.vis) {
                        module.children.push(read);
                    } else {
                        module.adopt(read, &names_taken_from(&name, items));
                    }
                }
                Item::Impl(block) if block.trait_.is_none() => implementations.push(block),
                _ => module.entries.extend(entry(item)),
            }
        }
        for block in implementations {
            module.attach(block);
        }
        module.entries.retain(|entry| !entry.signature.is_empty());
        module
    }

    /// Takes in what a private module gives through `pub use`.
    fn adopt(&mut self, private: Module, taken: &Taken) {
        self.entries.extend(private.entries.into_iter().filter(|entry| taken.everything || entry.type_name.as_ref().is_some_and(|name| taken.names.contains(name))));
    }

    /// Puts the public methods of an `impl` block under their type.
    fn attach(&mut self, block: &ItemImpl) {
        let syn::Type::Path(of) = &*block.self_ty else { return };
        let Some(name) = of.path.segments.last().map(|segment| segment.ident.to_string()) else { return };
        let methods = block.items.iter().filter_map(|item| match item {
            ImplItem::Fn(function) if is_public(&function.vis) && !is_hidden(&function.attrs) => {
                let mut bare = function.clone();
                bare.attrs.clear();
                bare.block.stmts.clear();
                Some(Entry { signature: without_body(&print(Item::Fn(syn::ItemFn { attrs: Vec::new(), vis: bare.vis, sig: bare.sig, block: Box::new(bare.block) }))), documentation: documentation(&function.attrs), methods: Vec::new(), type_name: None })
            }
            ImplItem::Const(constant) if is_public(&constant.vis) && !is_hidden(&constant.attrs) => {
                let (name, of) = (&constant.ident, print_type(&constant.ty));
                Some(Entry { signature: format!("pub const {name}: {of}"), documentation: documentation(&constant.attrs), methods: Vec::new(), type_name: None })
            }
            _ => None,
        });
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.type_name.as_deref() == Some(&name)) {
            entry.methods.extend(methods);
        }
    }

    fn write(&self, out: &mut String) {
        let _ = write!(out, "\n## `{}`\n\n{}", self.path, spaced(&deeper(&self.documentation)));
        for entry in &self.entries {
            let _ = write!(out, "```rust\n{}\n```\n\n{}", entry.signature, spaced(&entry.documentation));
            for method in &entry.methods {
                let about = first_paragraph(&method.documentation).replace('\n', " ");
                let _ = writeln!(out, "* `{}`{}{about}", one_line(&method.signature), if about.is_empty() { "" } else { " - " });
            }
            if !entry.methods.is_empty() {
                out.push('\n');
            }
        }
        self.children.iter().for_each(|child| child.write(out));
    }

    fn write_index(&self, out: &mut String, file_name: &str) {
        for child in &self.children {
            let about = first_paragraph(&child.documentation).replace('\n', " ");
            let anchor: String = child.path.chars().filter(|c| *c != ':').collect();
            let _ = writeln!(out, "* [`{}`]({file_name}#{anchor}): {about}", child.path);
            child.write_index(out, file_name);
        }
    }
}

/// What a module lets through of one of its private children.
struct Taken {
    everything: bool,
    names: Vec<String>,
}

fn names_taken_from(module: &str, items: &[Item]) -> Taken {
    fn walk(tree: &UseTree, inside: bool, module: &str, taken: &mut Taken) {
        match tree {
            UseTree::Path(path) => walk(&path.tree, inside || path.ident == module, module, taken),
            UseTree::Group(group) => group.items.iter().for_each(|tree| walk(tree, inside, module, taken)),
            UseTree::Glob(_) if inside => taken.everything = true,
            UseTree::Name(name) if inside => taken.names.push(name.ident.to_string()),
            UseTree::Rename(name) if inside => taken.names.push(name.ident.to_string()),
            _ => {}
        }
    }
    let mut taken = Taken { everything: false, names: Vec::new() };
    for item in items {
        if let Item::Use(ItemUse { vis, tree, .. }) = item
            && is_public(vis)
        {
            walk(tree, false, module, &mut taken);
        }
    }
    taken
}

/// How a public item is declared, without attributes, bodies or private fields.
fn entry(item: &Item) -> Option<Entry> {
    let make = |signature: String, attributes: &[Attribute], name: String| Entry { signature, documentation: documentation(attributes), methods: Vec::new(), type_name: Some(name) };
    match item {
        Item::Struct(it) if is_public(&it.vis) && !is_hidden(&it.attrs) => {
            let mut bare = it.clone();
            bare.attrs.clear();
            let mut has_private_fields = false;
            if let syn::Fields::Named(fields) = &mut bare.fields {
                let all = std::mem::take(&mut fields.named);
                has_private_fields = all.iter().any(|field| !is_public(&field.vis));
                fields.named = all.into_iter().filter(|field| is_public(&field.vis)).collect();
                fields.named.iter_mut().for_each(|field| keep_only_words(&mut field.attrs));
            }
            let mut signature = print(Item::Struct(bare));
            if has_private_fields && let Some(end) = signature.rfind('}') {
                signature.replace_range(end.., if signature[..end].ends_with('\n') { "    // and private fields\n}" } else { " /* private fields */ }" });
            }
            Some(make(signature, &it.attrs, it.ident.to_string()))
        }
        Item::Enum(it) if is_public(&it.vis) && !is_hidden(&it.attrs) => {
            let mut bare = it.clone();
            bare.attrs.clear();
            for variant in &mut bare.variants {
                keep_only_words(&mut variant.attrs);
                variant.fields.iter_mut().for_each(|field| keep_only_words(&mut field.attrs));
            }
            Some(make(print(Item::Enum(bare)), &it.attrs, it.ident.to_string()))
        }
        Item::Trait(it) if is_public(&it.vis) && !is_hidden(&it.attrs) => {
            let mut bare = it.clone();
            bare.attrs.clear();
            for item in &mut bare.items {
                if let syn::TraitItem::Fn(function) = item {
                    keep_only_words(&mut function.attrs);
                    function.default = None;
                }
            }
            Some(make(print(Item::Trait(bare)), &it.attrs, it.ident.to_string()))
        }
        Item::Fn(it) if is_public(&it.vis) && !is_hidden(&it.attrs) => {
            let mut bare = it.clone();
            bare.attrs.clear();
            bare.block.stmts.clear();
            Some(make(without_body(&print(Item::Fn(bare))), &it.attrs, it.sig.ident.to_string()))
        }
        Item::Const(it) if is_public(&it.vis) && !is_hidden(&it.attrs) => {
            let mut bare = it.clone();
            bare.attrs.clear();
            let whole = print(Item::Const(bare));
            // A number tells a reader something; a page of table does not.
            let signature = if whole.lines().count() == 1 { whole } else { format!("pub const {}: {};", it.ident, print_type(&it.ty)) };
            Some(make(signature, &it.attrs, it.ident.to_string()))
        }
        Item::Type(it) if is_public(&it.vis) && !is_hidden(&it.attrs) => {
            let mut bare = it.clone();
            bare.attrs.clear();
            Some(make(print(Item::Type(bare)), &it.attrs, it.ident.to_string()))
        }
        _ => None,
    }
}

/// What `#[path = "..."]` says.
fn named_file(attributes: &[Attribute]) -> Option<String> {
    attributes.iter().filter(|attribute| attribute.path().is_ident("path")).find_map(text_of)
}

fn text_of(attribute: &Attribute) -> Option<String> {
    let syn::Meta::NameValue(pair) = &attribute.meta else { return None };
    let syn::Expr::Lit(literal) = &pair.value else { return None };
    let syn::Lit::Str(text) = &literal.lit else { return None };
    Some(text.value())
}

fn is_public(visibility: &Visibility) -> bool {
    matches!(visibility, Visibility::Public(_))
}

/// Tests, and what asks not to be documented.
fn is_hidden(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let words = attribute.meta.require_list().map(|list| list.tokens.to_string()).unwrap_or_default();
        attribute.path().is_ident("cfg") && words == "test" || attribute.path().is_ident("doc") && words == "hidden"
    })
}

fn keep_only_words(attributes: &mut Vec<Attribute>) {
    attributes.retain(|attribute| attribute.path().is_ident("doc"));
}

fn documentation(attributes: &[Attribute]) -> String {
    let mut lines = Vec::new();
    for text in attributes.iter().filter(|attribute| attribute.path().is_ident("doc")).filter_map(text_of) {
        lines.push(text.strip_prefix(' ').unwrap_or(&text).to_string());
    }
    without_paths(lines.join("\n").trim())
}

/// Links to a path in the source (`[word](crate::there)`) lead nowhere from a page: only their word stays.
fn without_paths(text: &str) -> String {
    let mut parts = text.split("](crate::");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        if let Some(start) = out.rfind('[') {
            out.remove(start);
        }
        out.push_str(part.split_once(')').map_or(part, |(_, rest)| rest));
    }
    out
}

fn first_paragraph(text: &str) -> String {
    text.split("\n\n").next().unwrap_or_default().to_string()
}

/// Headings inside a module's own words go below that of the module.
fn deeper(text: &str) -> String {
    text.lines().map(|line| if line.starts_with('#') { format!("##{line}") } else { line.to_string() }).collect::<Vec<_>>().join("\n")
}

fn spaced(text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("{text}\n\n") }
}

fn one_line(signature: &str) -> String {
    signature.split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(").replace(", )", ")").replace(",)", ")")
}

fn without_body(function: &str) -> String {
    function.trim_end().trim_end_matches("{}").trim_end().to_string()
}

fn print(item: Item) -> String {
    prettyplease::unparse(&syn::File { shebang: None, attrs: Vec::new(), items: vec![item] }).trim_end().to_string()
}

fn print_type(of: &syn::Type) -> String {
    let alias = print(Item::Type(syn::parse_quote!(type It = #of;)));
    alias.trim_start_matches("type It = ").trim_end_matches(';').to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_link_into_the_source_becomes_its_word() {
        assert_eq!(super::without_paths("see [`a`](crate::b::a) and [`c`](crate::c), [d](e.md)"), "see `a` and `c`, [d](e.md)");
        assert_eq!(super::without_paths("nothing [here]"), "nothing [here]");
    }
}
