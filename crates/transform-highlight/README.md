# lsdocs-transform-highlight

First-party syntax highlighting transformer plugin. A plugin of [lsdocs](https://lsdocs.github.io), the documentation processor: what it does and its settings are in [Built-in plugins](https://lsdocs.github.io/plugins/#transform-highlight).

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

Source: https://github.com/lsdocs/lsdocs-transform-highlight. License: Apache-2.0 OR MIT.
