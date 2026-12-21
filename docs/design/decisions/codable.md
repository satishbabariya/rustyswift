# `Codable` through serde

`Codable`, `Encodable` and `Decodable` are Swift standard-library protocols; `JSONEncoder` and
`JSONDecoder` are Foundation. rustyswift's direction is "Rust std (and the crates a package
depends on) is the library, no Foundation clones", and serde already works through crate
derives (`@derive(Serialize, Deserialize)`, `@serde(…)`, `tests/interop`). So a `Codable`
conformance is synthesized by serde's derives, and JSON is serde_json's, called as a crate.
There is no `JSONEncoder` clone and no `Encoder`/`Decoder` container API.

## (a) A conformance is a serde derive, when the package depends on serde

When `serde` is a dependency (an `--extern serde`, as `rustyswift build --deps` and a package's
dependencies give it), a struct or enum that conforms to `Codable` gets
`#[derive(serde::Serialize, serde::Deserialize)]`. `Encodable` alone gives `Serialize`, and
`Decodable` alone gives `Deserialize`. The conformance can be on the declaration or in an
extension (`extension Point: Codable {}`). A derive the type already writes (`@derive(Serialize)`)
is not repeated. Nested types, generic types (serde adds its own bounds), optionals, arrays,
sets and dictionaries work as serde's derives do, because rustyswift lowers them to `Option`,
`Vec`, `HashSet` and `HashMap`.

The generic constraints `T: Encodable`, `T: Decodable` and `T: Codable` become
`serde::Serialize`, `serde::de::DeserializeOwned` and both, so a generic function can encode or
decode its parameter.

The JSON follows Swift's synthesized coding where serde can express it:
- **Optionals.** A `nil` optional property is left out on encoding (Swift's
  `encodeIfPresent`): the field gets `#[serde(skip_serializing_if = "Option::is_none")]`. A
  missing key decodes as `nil`, as in Swift.
- **Raw-value enums** (`enum Color: String, Codable`, `enum Level: Int, Codable`) encode as
  their raw value, as in Swift. They get `Serialize` and `Deserialize` impls that go through
  `rawValue` and `init(rawValue:)`. A value with no case is Swift's error: "Cannot initialize
  Color from invalid String value purple".
- **Numbers.** A whole `Double` is written `2.0`; Swift writes `2`.
- **Enums with payloads** use serde's default, externally tagged form. For labeled payloads it
  is the same as Swift's (`{"circle":{"radius":1.5}}`). It differs for a case without a payload
  (`"empty"`; Swift writes `{"empty":{}}`) and for unlabeled payloads (`{"polygon":[…]}`; Swift
  writes `{"polygon":{"_0":[…]}}`). `@serde(…)` on the enum or its cases changes the form.

Without serde, `Codable` stays what it was: a marker that lowers to nothing. Nothing can encode
the value then, because there is no serde to call. Using the parts that need serde is an
error that says so: "`CodingKeys` needs serde: add serde to the package's dependencies", and
"`Encodable` as a generic constraint needs serde".

A class that conforms to `Codable` is an error when serde is a dependency ("a class cannot be
`Codable` in rustyswift yet; use a struct"). A class object is a shared reference, and a derive
on it would not round-trip identity. Without serde it stays a marker, as before
(`346-class-errors-codable.md`).

## (b) `CodingKeys` are `#[serde(rename)]`

A struct's nested `enum CodingKeys: String, CodingKey` is read by the compiler and not lowered:
- A case with a raw value (`case userName = "user_name"`) renames the property:
  `#[serde(rename = "user_name")]`. A case without one keeps the name.
- A stored property with no case is not coded, as in Swift. It must have a default value, which
  decoding uses: `#[serde(skip, default = "…")]`, with the default made a static function.
  Without a default it is Swift's error: "type 'P' does not conform to protocol 'Decodable'",
  with the note "cannot automatically synthesize 'Decodable' because 'b' does not have a matching
  CodingKey and does not have a default value". For an `Encodable`-only type the property is just
  skipped.
- A case that names no stored property is Swift's error: "type 'P' does not conform to protocol
  'Encodable'", with the note "CodingKey case 'zzz' does not match any stored properties".
- `CodingKeys` on an enum (Swift's per-case keys), or with a raw type other than `String`, is an
  error.

serde's own attributes still work next to `Codable`: `@serde(rename_all: …)`,
`@serde(default)` and so on are passed through. serde's `rename_all` expects snake_case field
names, so it cannot do what `JSONEncoder`'s `.convertToSnakeCase` does for camelCase properties.
Use `CodingKeys` for that.

A coded type's stored property (or enum payload) whose type is one of the program's own types,
and is not coded itself, is Swift's error before serde's derive reports it in Rust terms: "type
'Account' does not conform to protocol 'Encodable'", with the note "cannot automatically
synthesize 'Encodable' because 'Secret' does not conform to 'Encodable'".

## (c) Custom `encode(to:)` and `init(from:)` are not supported

They are written against Swift's `Encoder`/`Decoder` container API (`container(keyedBy:)`,
`encode(_:forKey:)`), which would mean cloning that API over serde's visitor model. A Codable type
that declares `encode(to:)` or `init(from:)` is an error at the declaration: "custom
`encode(to:)` is not supported: rustyswift synthesizes `Encodable` with serde". The note says to
use `@serde(…)` attributes (rename, default, skip, `with`) or to implement `serde::Serialize` in
Rust.

## (d) JSON is serde_json, called as a crate

```swift
import serde_json

let json = try serde_json.to_string(p)        // String; serde_json::Error is thrown
let back: Point = try serde_json.from_str(json)
let pretty = try serde_json.to_string_pretty(p)
```

These are the existing crate-interop calls (`try` on a function that returns a `Result`). A
thrown `serde_json::Error` is caught as `any Error`, and printing it gives serde's message
("missing field `y` at line 1 column 8"), not Swift's `DecodingError` cases. Any other serde
format crate (TOML, YAML, bincode) works the same way.

Tests: `tests/interop/codable_roundtrip.swift`, `tests/interop/codable_errors.swift`,
`tests/fail/codable_keys_need_serde.swift`, `tests/fail/codable_constraint_needs_serde.swift`.
