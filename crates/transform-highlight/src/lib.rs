//! First-party syntax highlighting transformer.
//!
//! Highlights every code block whose language it knows (by name or file
//! extension, e.g. `rust` or `rs`), and wraps it in a `custom:highlight`
//! node. Highlighting uses `syntect` with the syntaxes `bat` ships (via
//! `two-face`), which include TOML, TypeScript and many more:
//!
//! ```json
//! {"type": "custom", "kind": "highlight",
//!  "attrs": {"language": "rust", "tokens": [
//!    ["source.rust", [["storage.type.function.rust", ["fn"]], " ", "..."]]]},
//!  "children": [{"type": "code_block", "language": "rust", "value": "..."}]}
//! ```
//!
//! `attrs.tokens` is the code as a tree of tokens, for every format. A
//! token is a string, or `[scope, [tokens]]`: the tokens that the scope
//! holds, which is named as Sublime Text and TextMate name them. The
//! strings, joined, are the block's code. A renderer picks the look of
//! each scope: `render-html` makes it a `<span>` whose CSS classes are the
//! parts of its name (`keyword.control` becomes `hl-keyword hl-control`).
//! The original code block stays as the only child, so renderers that don't
//! know `custom:highlight` can render it unchanged.
//!
//! Code blocks without a language, or in a language it does not know, are
//! left alone.
//!
//! Settings: `languages`, a list of language names or extensions to
//! highlight (default: all), and `aliases`, a table mapping extra names to
//! known ones, e.g. `{ jsonc = "json" }`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use lsdocs_plugin_sdk::doctree::{Custom, Document, Node};
use lsdocs_plugin_sdk::hooks::{DocumentOutput, Hook, Rewrite, RewriteDocument};
use lsdocs_plugin_sdk::protocol::{Defines, NodeDefinition, Stage};
use lsdocs_plugin_sdk::{Context, Kind, Plugin, PluginResult};
use serde_json::{Value, json};
use syntect::parsing::{BasicScopeStackOp, ParseState, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

/// The syntaxes bundled with `two-face` (those of `syntect` plus `bat`'s
/// extras, such as TOML and TypeScript), loaded on first use.
static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// The plugin, as registered with the host.
pub fn plugin() -> Plugin {
    Plugin::new("transform-highlight", env!("CARGO_PKG_VERSION"))
        .settings(|c| {
            lsdocs_plugin_sdk::config::settings_toml_keys(
                c,
                &[
                    ("languages", lsdocs_plugin_sdk::config::Kind::Array),
                    ("aliases", lsdocs_plugin_sdk::config::Kind::Table),
                ],
            )
        })
        // The hook inserts `custom:highlight` nodes.
        .defines(|_| Defines {
            nodes: vec![NodeDefinition {
                name: "custom:highlight".into(),
                ..NodeDefinition::default()
            }],
            ..Defines::default()
        })
        .hook(
            // Reads code blocks (the only node kind it looks at; it
            // descends through every container to find them). Replaces
            // each highlightable one with a `custom:highlight` node that
            // keeps the original code block as its child, so both kinds
            // are written. Reads and writes no metadata. Declared the same
            // whatever the `languages` and `aliases` settings say: they
            // only narrow which blocks change.
            Hook::document("highlight", Stage::Layout)
                .reads_nodes([Kind::CodeBlock])
                .writes_nodes([Kind::CodeBlock])
                .writes_custom(&["highlight"]),
            Highlight,
        )
        .cacheable()
}

/// The highlighting hook.
#[derive(Debug, Clone, Copy, Default)]
pub struct Highlight;

impl RewriteDocument for Highlight {
    async fn run(
        &self,
        document: &mut Document,
        _out: &mut DocumentOutput<Rewrite>,
        ctx: &Context,
    ) -> PluginResult<()> {
        let options = Options::from_value(ctx.settings());
        highlight_all(&mut document.children, &options);
        Ok(())
    }
}

/// What to highlight.
#[derive(Debug, Default)]
struct Options {
    /// Only these languages, if given.
    languages: Option<Vec<String>>,
    /// Extra names for languages.
    aliases: BTreeMap<String, String>,
}

impl Options {
    fn from_value(value: &Value) -> Self {
        let languages = value.get("languages").and_then(Value::as_array).map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .map(str::to_lowercase)
                .collect()
        });
        let aliases = value
            .get("aliases")
            .and_then(Value::as_object)
            .map(|a| {
                a.iter()
                    .filter_map(|(k, v)| Some((k.to_lowercase(), v.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        Self { languages, aliases }
    }

    /// The syntax to highlight `language` with, if any.
    fn syntax(&self, language: &str) -> Option<&'static SyntaxReference> {
        let language = language.to_lowercase();
        let language = self.aliases.get(&language).map_or(language.as_str(), |a| a);
        if let Some(only) = &self.languages
            && !only.iter().any(|l| *l == language)
        {
            return None;
        }
        find_syntax(language)
    }
}

/// A bundled syntax by name (case-insensitive) or file extension.
fn find_syntax(language: &str) -> Option<&'static SyntaxReference> {
    let syntaxes = &*SYNTAXES;
    syntaxes.find_syntax_by_token(language).or_else(|| {
        syntaxes
            .syntaxes()
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(language))
    })
}

/// Highlights every code block in `nodes`, recursively.
fn highlight_all(nodes: &mut [Node], options: &Options) {
    for node in nodes {
        if let Node::CodeBlock(block) = node {
            let syntax = block.language.as_deref().and_then(|l| options.syntax(l));
            if let Some(syntax) = syntax
                && let Some(tokens) = highlight(&block.value, syntax)
            {
                let block = std::mem::take(block);
                *node = Node::Custom(Custom {
                    span: block.span,
                    kind: "highlight".into(),
                    attrs: BTreeMap::from([
                        ("language".into(), json!(block.language)),
                        ("tokens".into(), Value::Array(tokens)),
                    ]),
                    children: vec![Node::CodeBlock(block)],
                });
            }
        } else if let Some(children) = node.children_mut() {
            highlight_all(children, options);
        }
    }
}

/// The tokens of `code`, or `None` if `syntect` fails on it.
fn highlight(code: &str, syntax: &SyntaxReference) -> Option<Vec<Value>> {
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut tree = Tree::default();
    for line in LinesWithEndings::from(code) {
        let mut done = 0;
        for (at, op) in state.parse_line(line, &SYNTAXES).ok()? {
            tree.text(line.get(done..at)?);
            done = at;
            stack
                .apply_with_hook(&op, |op, _| match op {
                    BasicScopeStackOp::Push(scope) => tree.open(scope.build_string()),
                    BasicScopeStackOp::Pop => tree.close(),
                })
                .ok()?;
        }
        tree.text(line.get(done..)?);
    }
    Some(tree.finish())
}

/// The tokens read so far.
#[derive(Default)]
struct Tree {
    /// The tokens outside every open scope.
    root: Vec<Value>,
    /// The open scopes, the outermost first, each with its tokens.
    open: Vec<(String, Vec<Value>)>,
}

impl Tree {
    /// The tokens of the innermost open scope.
    fn top(&mut self) -> &mut Vec<Value> {
        match self.open.last_mut() {
            Some((_, tokens)) => tokens,
            None => &mut self.root,
        }
    }

    fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let tokens = self.top();
        if let Some(Value::String(last)) = tokens.last_mut() {
            last.push_str(text);
        } else {
            tokens.push(Value::String(text.to_owned()));
        }
    }

    fn open(&mut self, scope: String) {
        self.open.push((scope, Vec::new()));
    }

    /// Closes the innermost scope, which is left out if nothing is in it.
    fn close(&mut self) {
        if let Some((scope, tokens)) = self.open.pop()
            && !tokens.is_empty()
        {
            self.top().push(json!([scope, tokens]));
        }
    }

    fn finish(mut self) -> Vec<Value> {
        while !self.open.is_empty() {
            self.close();
        }
        self.root
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use lsdocs_plugin_sdk::doctree::{BlockQuote, CodeBlock};
    use lsdocs_plugin_sdk::protocol::InitializeParams;
    use lsdocs_plugin_sdk::testing;

    fn code(language: Option<&str>, value: &str) -> Node {
        Node::CodeBlock(CodeBlock {
            language: language.map(Into::into),
            value: value.into(),
            ..CodeBlock::default()
        })
    }

    /// The declaration as written down in the PR description: a later change
    /// shows as a diff here.
    #[test]
    fn declares_hooks() {
        let plugin = plugin();
        let setup = plugin.setup(&InitializeParams::default()).unwrap();
        let caps = plugin.capabilities_for(&setup);
        assert_eq!(
            serde_json::to_value(&caps.hooks).unwrap(),
            json!([{
                "id": "highlight",
                "scope": "document",
                "stage": "layout",
                "reads": [
                    { "node": "code_block" },
                ],
                "writes": [
                    { "node": "code_block" },
                    { "node": "custom:highlight" },
                ],
            }])
        );
        assert_eq!(
            serde_json::to_value(&caps.defines).unwrap(),
            json!({ "nodes": [{ "name": "custom:highlight" }] })
        );
    }

    async fn run(options: Value, children: Vec<Node>) -> Vec<Node> {
        let mut doc = Document::new("a.md");
        doc.children = children;
        let setup = lsdocs_plugin_sdk::Setup::with_settings(
            InitializeParams {
                ..InitializeParams::default()
            },
            options,
        );
        let mut out = testing::run_hooks_in(&plugin(), &testing::context(&setup), vec![doc])
            .await
            .unwrap();
        out.remove(0).0.children
    }

    fn tokens(node: &Node) -> &[Value] {
        let Node::Custom(custom) = node else {
            panic!("not highlighted: {node:?}")
        };
        assert_eq!(custom.kind, "highlight");
        assert!(matches!(custom.children[..], [Node::CodeBlock(_)]));
        custom.attrs["tokens"].as_array().unwrap()
    }

    /// The texts of `tokens`, joined.
    fn joined(tokens: &[Value]) -> String {
        tokens
            .iter()
            .map(|t| match t {
                Value::String(text) => text.clone(),
                t => joined(t[1].as_array().unwrap()),
            })
            .collect()
    }

    /// `tokens` as HTML: a `<span>` for each scope, with its parts as
    /// classes.
    fn html(tokens: &[Value]) -> String {
        tokens
            .iter()
            .map(|t| match t {
                Value::String(text) => lsdocs_plugin_sdk::html::escape(text),
                t => {
                    let classes: Vec<String> = t[0]
                        .as_str()
                        .unwrap()
                        .split('.')
                        .map(|part| format!("hl-{part}"))
                        .collect();
                    let inner = html(t[1].as_array().unwrap());
                    format!("<span class=\"{}\">{inner}</span>", classes.join(" "))
                }
            })
            .collect()
    }

    /// Code in some languages.
    const SAMPLES: &[(&str, &str)] = &[
        (
            "rust",
            "/// Doc.\nfn main<'a>() -> Option<u8> {\n    let x = \"<hi>\\n\"; // it's\n    a()()\n}\n",
        ),
        (
            "python",
            "@dec\ndef f(a: int = 1) -> str:\n    \"\"\"Doc.\n\n    More.\"\"\"\n    return f\"{a!r} é\"\n",
        ),
        (
            "cpp",
            "#include <map>\ntemplate <class T> struct S : B { T x[3]; /* a\n b */ };\n",
        ),
        ("json", "{\"a\": [1, true, null], \"b\": \"\\u00e9\"}\n"),
        ("toml", "# c\n[a.b]\nx = \"y\"\nd = 2020-01-01\n"),
        (
            "bash",
            "for f in *.md; do echo \"${f%.md}\" | sed 's/a/b/'; done",
        ),
        (
            "html",
            "<p class=\"a\">&amp;</p>\n<script>\nlet x = `a${1}`;\n</script>\n<style>a { b: c }</style>\n",
        ),
        (
            "markdown",
            "# Title\n\n*a* [b](c)\n\n```rust\nfn x() {}\n```\n\n- item `code`\n",
        ),
    ];

    #[tokio::test]
    async fn tokens_keep_the_code() {
        for (language, value) in SAMPLES {
            let out = run(Value::Null, vec![code(Some(language), value)]).await;
            assert_eq!(joined(tokens(&out[0])), *value, "{language}");
        }
    }

    /// The tree has what `syntect`'s own HTML has.
    #[test]
    fn tokens_make_syntects_html() {
        use syntect::html::{ClassStyle, ClassedHTMLGenerator};
        for (language, value) in SAMPLES {
            let syntax = find_syntax(language).unwrap();
            let mut generator = ClassedHTMLGenerator::new_with_class_style(
                syntax,
                &SYNTAXES,
                ClassStyle::SpacedPrefixed { prefix: "hl-" },
            );
            for line in LinesWithEndings::from(value) {
                generator
                    .parse_html_for_line_which_includes_newline(line)
                    .unwrap();
            }
            let ours = html(&highlight(value, syntax).unwrap());
            assert_eq!(ours, generator.finalize(), "{language}");
        }
    }

    #[test]
    fn brackets_side_by_side_stay_apart() {
        let syntax = find_syntax("rust").unwrap();
        let all = json!(highlight("fn a() { b()() }\n", syntax).unwrap()).to_string();
        // The end of the first pair and the start of the second.
        let apart = "[\"meta.group.rust\",[[\"punctuation.section.group.end.rust\",[\")\"]]]],\
                     [\"meta.group.rust\",[[\"punctuation.section.group.begin.rust\",[\"(\"]]]]";
        assert!(all.contains(apart), "{all}");
    }

    #[tokio::test]
    async fn highlights_known_languages() {
        let out = run(
            Value::Null,
            vec![
                code(Some("rust"), "fn main() { let x = \"<hi>\"; }\n"),
                code(Some("RS"), "// comment\n"),
                code(None, "plain\n"),
                code(Some("no-such-language"), "x\n"),
                Node::BlockQuote(BlockQuote {
                    children: vec![code(Some("toml"), "a = 1\n")],
                    ..BlockQuote::default()
                }),
            ],
        )
        .await;
        let Node::Custom(rust) = &out[0] else {
            panic!("{out:?}")
        };
        assert_eq!(rust.attrs["language"], "rust");
        let rust = json!(tokens(&out[0])).to_string();
        assert!(
            rust.contains("[\"storage.type.function.rust\",[\"fn\"]]"),
            "{rust}"
        );
        // The text is the code's own, not escaped.
        assert!(rust.contains("<hi>"), "{rust}");
        assert!(html(tokens(&out[1])).contains("hl-comment"));
        assert!(matches!(out[2], Node::CodeBlock(_)));
        assert!(matches!(out[3], Node::CodeBlock(_)));
        assert!(html(tokens(&out[4].children()[0])).contains("hl-toml"));
    }

    #[tokio::test]
    async fn languages_and_aliases_options() {
        let out = run(
            json!({"languages": ["toml", "json"], "aliases": {"jsonc": "json"}}),
            vec![
                code(Some("rust"), "fn x() {}\n"),
                code(Some("jsonc"), "{\"a\": 1}\n"),
            ],
        )
        .await;
        assert!(matches!(out[0], Node::CodeBlock(_)));
        assert!(html(tokens(&out[1])).contains("hl-json"));
    }
}
