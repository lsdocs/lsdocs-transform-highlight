# lsdocs-transform-highlight

Part of [lsdocs](https://github.com/lsdocs), a documentation processor
built on an LSP-style protocol, whose parsers, transformers and renderers
are plugins.

`crates/transform-highlight` (`lsdocs-transform-highlight`, builtin
`transform-highlight`): syntax highlighting of code blocks with syntect,
as `custom:highlight` nodes renderers write as HTML.

Its settings and behavior are described in the lsdocs documentation
(https://lsdocs.github.io, "transform-highlight").

## The executable

lsdocs has the plugin built in. The `lsdocs-transform-highlight` executable is the same
plugin on its own, for a version other than the one built into lsdocs:
install it with `cargo binstall lsdocs-transform-highlight`, `pip install lsdocs-transform-highlight` or
`npm install -g @lsdocs/transform-highlight`, then use it in place of the
built-in with

```toml
[[plugins]]
name = "transform-highlight"
command = ["lsdocs-transform-highlight", "run-plugin"]
```

It has no commands of its own; `--version` prints the plugin's version
and protocol version.

## Known limitations

- Highlighted lines (`data-lines`) and line numbers are carried as data
  but not drawn by the `default` theme (see lsdocs-render-html).

## TODO

- [ ] Nothing open here.
