# The gateway of Blink

`blink_gateway` lets a backend switch the LED with gRPC. It serves the `Blink` service of
[`blink.proto`](../proto/blink/v1/blink.proto) and answers each call by making the same call to the
device over Link. The whole story is in [One LED, from a proto to a backend](../../../docs/led-story.md).

<p align="center">
  <img src="../../../docs/assets/led-backend.svg" alt="A backend calls blink_gateway with gRPC; the gateway makes the same call to the ESP32-S3 over Link, by serial or UDP, and the answer comes back the same way." width="900">
</p>

> **Development only.** The gRPC side has no TLS and no sign-in, and Link has no encryption yet. Listen
> on `127.0.0.1`.

## Files

| File | What it is |
| --- | --- |
| `gateway.cpp` | the gRPC side: the service, the status codes, `main` |
| `device_link.hpp`, `device_link.cpp` | the Link side: one device, a thread that keeps the link alive |
| `device_udp.cpp` | the same app as `blink_device`, over UDP, for this computer |
| `e2e.sh` | the test: `grpcurl`, the gateway and the device program, over serial and over UDP |

The two sides are separate files because nanopb and protobuf both make a `blink::v1::Led`.

## Build and run

It needs gRPC for C++, `protoc` and `kiln`; the test also needs `grpcurl`. Add this to the build of
[Blink](../README.md#build-and-test-on-the-computer):

```sh
cmake -S . -B BUILD -DBLINK_GATEWAY=ON ...
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
```

```sh
BUILD/gateway/blink_gateway 127.0.0.1:50051 serial:PORT
BUILD/gateway/blink_gateway 127.0.0.1:50051 udp:LOCAL_PORT:DEVICE_IP:DEVICE_PORT
grpcurl -plaintext -d '{"name":"led","on":true}' 127.0.0.1:50051 blink.v1.Blink/SwitchLed
```

Only one program can hold the serial port: stop `blink_ctl` before you start the gateway.

## Errors

| The backend gets | When |
| --- | --- |
| `INVALID_ARGUMENT` | the name is not `led` |
| `UNAVAILABLE` | no session with the device within 3 s, or the session was lost |
| `DEADLINE_EXCEEDED` | the device took the call and did not answer in time |
| any other code | what the device answered, unchanged |

The gateway does not pass on the deadline or the cancellation of the gRPC call: Link's own deadline (5 s) applies.
