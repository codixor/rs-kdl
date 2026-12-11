# rs-kdl

A KDL v2 reader and writer for Rust. Use `Reader` to process events as they
arrive or collect them into a `Document` to inspect and edit nodes.
Version 0.4.0 requires Rust 1.100 or newer.
[crates.io](https://crates.io/crates/rs-kdl/0.4.0) · [API reference](https://docs.rs/rs-kdl/0.4.0/rs_kdl/)

## Quick start

```sh
cargo add rs-kdl@0.4.0
```

```rust
use rs_kdl::{Document, Reader};

fn main() {
    let source: &[u8] = b"service \"api\" port=8080\nservice \"worker\"\n";
    let document = Reader::new(source).collect::<Result<Document, _>>().unwrap();
    assert_eq!(document.get("service").count(), 2);
}
```

## Format adapters

The default build enables `std` and all three adapters. Use `InteropDocument`
for a value shared across formats and `Document` for a KDL node tree.

| Feature | Dependency in rs-kdl 0.4.0 | Text entry point |
| --- | --- | --- |
| `json-interop` | `rs-json` 0.6.1 (0.6 series) | `InteropDocument::from_json_str` |
| `toml-interop` | `rs-toml` 0.4.1 (0.4 series) | `InteropDocument::from_toml_str` |
| `yaml-interop` | `rs-yaml` 0.6.0 (0.6 series) | `InteropDocument::from_yaml_str` |

For KDL plus JSON only, use `cargo add rs-kdl@0.4.0 --no-default-features --features json-interop`.
The borrowed `from_json_item` API accepts an `rs-json` 0.6 value. Applications
using another `rs-json` series can pass JSON text to `from_json_str` across that version boundary.

The YAML adapter accepts string map keys and rejects aliases and explicit tags. TOML text output requires a table root and rejects null values.

## Examples and conversion behavior

- `cargo run --example parse_document`
- `cargo run --example stream_events`
- `cargo run --example write_document`
- `cargo run --example validate_stream`
- `cargo run --example json_contract`
- `cargo run --example toml_contract`
- `cargo run --example yaml_contract`

## Interop example

```rust
use rs_kdl::{Document, InteropDocument, Reader};

let source: &[u8] = br#"app "demo" enabled=#true"#;
let document = Reader::new(source)
    .collect::<Result<Document, _>>()
    .expect("valid KDL");

let interop = document.to_interop();
let round_trip = Document::from_interop(&interop).expect("interop stays KDL-compatible");

assert_eq!(round_trip, document);
```

JSON contract example:

```rust
use rs_kdl::{Document, InteropDocument};

let json = r#"{"name":"api","enabled":true}"#;
let interop = InteropDocument::from_json_str(json).expect("shared-model bridge");
let document = Document::from_json_str(json).expect("json contract");
let rendered = document.to_json_string().expect("json render");

let reparsed = InteropDocument::from_json_str(&rendered).expect("json parse");
assert_eq!(interop, reparsed);
assert!(matches!(reparsed.root, rs_kdl::InteropRoot::Value(_)));
```

YAML contract example:

```rust
use rs_kdl::{Document, InteropDocument};

let yaml = "meta:\n  name: rust-misc\n  enabled: true\nroutes:\n  - /\n  - /dashboard\n";
let interop = InteropDocument::from_yaml_str(yaml).expect("yaml parse");
let document = Document::from_yaml_str(yaml).expect("yaml contract");
let rendered = document.to_yaml_string().expect("yaml render");

let reparsed = InteropDocument::from_yaml_str(&rendered).expect("yaml parse");
assert_eq!(interop, reparsed);
assert!(matches!(reparsed.root, rs_kdl::InteropRoot::Value(_)));
```

TOML contract example:

```rust
use rs_kdl::{Document, InteropDocument, InteropTemporalKind, InteropValue};

let toml = "title = \"rust-misc\"\npublished = 2026-03-31T08:15:00Z\n";
let interop = InteropDocument::from_toml_str(toml).expect("toml parse");
let document = Document::from_toml_str(toml).expect("toml contract");
let rendered = document.to_toml_string().expect("toml render");

let reparsed = InteropDocument::from_toml_str(&rendered).expect("toml parse");
assert_eq!(interop, reparsed);
assert!(matches!(reparsed.root, rs_kdl::InteropRoot::Value(_)));

let rs_kdl::InteropRoot::Value(InteropValue::Map(entries)) = reparsed.root else {
    unreachable!();
};
assert_eq!(
    entries.iter().find(|entry| entry.name.as_str() == "published").unwrap().value,
    InteropValue::Temporal(rs_kdl::InteropTemporal::new(
        InteropTemporalKind::OffsetDateTime,
        "2026-03-31T08:15:00Z",
    ))
);
```

Current YAML bridge boundaries:

- the neutral YAML bridge is value-root only
- map keys must be strings
- aliases and explicit tagged values are rejected instead of being flattened away
- emitted YAML text preserves numeric lexemes from the interop model so `1.0`
  does not collapse into `1` on the round trip

Current TOML bridge boundaries:

- the neutral TOML bridge is value-root and map-root only for text rendering
- TOML temporals stay explicit as `InteropValue::Temporal(...)`
- TOML text rendering rejects nulls and scalar-root documents
- the release-mode contract path is covered by a regression test that keeps
  numeric lexemes stable through `Document::from_toml_str(...).to_toml_string()`

## Development

The minimum and pinned stable Rust version is 1.100.0. Run `bash scripts/validate.sh` for strict Clippy, tests and documentation, `cargo deny --locked --all-features check` for dependencies, and `bash scripts/bench.sh` for the Criterion suite, including comparisons with the `kdl` crate. CI runs both fuzz targets with AddressSanitizer on a pinned nightly. [Benchmarks](https://github.com/codixor/rs-kdl/tree/main/benches)

Originally developed in the `codixor/rust-misc` workspace at `ae68abb`, building on [just-kdl](https://github.com/1e1001/rsutil/tree/main/just-kdl). The library is distributed under MIT or Apache-2.0. The generated compliance test data comes from the [KDL specification test suite](https://github.com/kdl-org/kdl/tree/main/tests/test_cases). See [the fixture license](https://github.com/codixor/rs-kdl/blob/main/LICENSE-KDL-TESTS).


## Limits and diagnostics

`Reader::new` and `Lexer::new` use `rs_format::Limits::default()`. To supply your
own policy, use `Reader::with_limits`, `Lexer::with_limits`, or
`Document::parse_with_limits(bytes, limits)`. The latter returns a
`LocatedError`. A streaming reader returns its error and byte span as a pair,
which can be converted with `LocatedError::from`. Errors implement
`rs_format::FormatError`. Positions report zero-based byte offsets.

The document limit counts encoded bytes, including whitespace. The token limit
counts keys, identifier and number spellings, keyword spellings, comment bodies
and encoded string bodies. Delimiters are excluded. Each open child block
counts one level of nesting. Block comments have the same independent nesting
ceiling. Expansion counts one unit per slashdash marker, including skipped
subtrees. Zero forbids the corresponding work. A resource error ends the
current stream. Owned KDL documents and the JSON text-to-tree adapters cap
depth at 128 because their values are traversed and dropped recursively. JSON-to-KDL
conversion also checks the generated blocks. Each nonempty object requires two
blocks before its value and each nonempty array requires one. The streaming reader
can use a higher caller-selected depth.

```rust
use rs_kdl::{Category, Document, FormatError, Limits};
let policy = Limits { max_token_bytes: 3, ..Limits::default() };
let error = Document::parse_with_limits(b"long-name", policy).unwrap_err();
assert_eq!(error.category(), Category::Limit);
assert_eq!(error.position().unwrap().offset, Some(3));
```

Diagnostics discard unexpected values, custom I/O messages and invalid
interop literals. The JSON, YAML and TOML text adapters on both `Document`
and `InteropDocument` offer `from_*_str_with_limits` methods. Adapter errors
retain the upstream category and source coordinates. The validator reports the expected event type.
