# Blink in edition 2023

`blink/v1/blink.proto` here is the proto3 file of `examples/blink/proto` in edition 2023.
The wire format is the same. One line makes it so: `option features.field_presence = IMPLICIT;`.
Edition 2023 has explicit presence by default, and proto3 has implicit presence.

Run it from this folder. The two include folders are read-only copies in this repository.
Nothing is downloaded.

```sh
ROOT=$(cd ../../../.. && pwd)              # the-protobuf-project
P3=$(cd ../../examples/blink/proto && pwd) # the proto3 file
INC="-I $ROOT/http-on-kiln/.tools/include -I $ROOT/adopt/internal/thirdparty/proto"
```

## Lint

```sh
kiln -D warnings -I . .                    # exit 1: core::0191::proto-version, line 1
(cd $P3 && kiln -D warnings -I . .)        # exit 0
```

The one finding is expected. AIP-191 asks for proto3.

## Same bytes

```sh
enc() { printf '%s' "$3" | (cd $1 && protoc -I . $INC --encode=$2 blink/v1/blink.proto) | xxd -p; }
while IFS='|' read -r msg text; do
  echo "$msg [$text] proto3=$(enc $P3 "$msg" "$text") edition=$(enc . "$msg" "$text")"
done <<'EOF'
blink.v1.SwitchLedRequest|name: "led" on: true
blink.v1.Led|name: "led" on: true
blink.v1.SwitchLedRequest|name: "led" on: false
EOF
```

Result: `0a036c65641001` in both files for the request and for the reply, and `0a036c6564`
in both for `on: false` (a false bool is not sent). Without the feature line, the edition
file sends `0a036c65641000` for `on: false`.

## Same numbers and wire types

```sh
dump() { (cd $1 && protoc -I . $INC --descriptor_set_out=/dev/stdout blink/v1/blink.proto |
  protoc --decode=google.protobuf.FileDescriptorSet google/protobuf/descriptor.proto); }
diff <(dump $P3) <(dump .)
```

The diff has two changes only: the `field_presence: IMPLICIT` feature, and
`syntax: "editions"` with `edition: EDITION_2023` in place of `syntax: "proto3"`.
Every field keeps its number and type (string is wire type 2, bool is wire type 0).
