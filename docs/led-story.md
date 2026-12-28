# One LED, from a proto to a backend

This page follows one LED from a ten-line idea to a gRPC call that a backend makes. Every step is in
[`examples/blink`](../examples/blink). What does not exist yet is named at [the end](#what-is-not-there-yet).

<p align="center">
  <img src="assets/one-proto.svg" alt="One blink.proto goes to four generators: gRPC code for the backend, Link code for the wire, firmware code for the device, and Buffers schemas." width="900">
</p>

One file describes the LED, and each generator writes one side of it.

## 1. Describe the LED

[`blink.proto`](../examples/blink/proto/blink/v1/blink.proto) has one resource and two methods.

```proto
service Blink {
  rpc GetLed(GetLedRequest) returns (Led);
  rpc SwitchLed(SwitchLedRequest) returns (Led);
}
```

This is an ordinary gRPC service. It names no pin, no chip and no cable, because a backend reads it too.
The pin is in [`firmware.yaml`](../examples/blink/firmware.yaml), which only the device's build reads.

## 2. Generate

`fw generate` runs the generators of the device in order. Each has one job.

| Generator | What it writes | Who uses it |
| --- | --- | --- |
| `protoc-gen-link` | a typed `Blink` for each end of the wire; the ids of the methods, kept in `link.lock` | device and gateway |
| nanopb | the messages as C structs of a fixed size | device |
| `protoc-gen-firmware` | the wiring table, the base class of your app, the entry of the program | device |
| protoc with gRPC | the usual gRPC service and client | gateway and backend |

The gRPC code is made by the gateway's own build, from the same proto.

## 3. Write the app

The owner writes two short functions, in [`app.hpp`](../examples/blink/app/app.hpp). This is one of them:

```cpp
tpp::link::Rpc SwitchLed(const blink::v1::SwitchLedRequest& request, blink::v1::Led& led) {
  parts.led.set(request.on);
  led.on = parts.led.is_on();
  return tpp::link::Rpc::Ok;
}
```

The device library does the rest. It puts the LED in its safe state before anything else runs, opens the
link, answers calls, and sleeps when there is nothing to do.

## 4. Link carries the call

gRPC needs HTTP/2, usually with TLS, and that is a lot for a small chip on a serial line. Link does the
same job in about 21 KB of code (measured for a Cortex-M4): calls with a deadline, one reply and a status code. Its status codes
have gRPC's names.

The wire is one line of code. Nothing after it changes:

```cpp
auto conn = tpp::link::serial::Connect(store, "uart0", blink::v1::LinkConfig());
auto conn = tpp::link::udp::Connect(store, "192.168.1.20:7000", blink::v1::LinkConfig());
```

## 5. A backend calls the LED with gRPC

<p align="center">
  <img src="assets/led-backend.svg" alt="A backend calls blink_gateway with gRPC; the gateway makes the same call to the ESP32-S3 over Link, by serial or UDP, and the answer comes back the same way." width="900">
</p>

[`blink_gateway`](../examples/blink/gateway) stands between the two. It serves `Blink` over gRPC, and
answers each call by making the same call to the device over Link. The backend sees a normal gRPC
service, in any language that has gRPC, and does not know which wire is behind it.

```console
$ blink_gateway 127.0.0.1:50051 serial:/dev/cu.usbserial-0001
$ grpcurl -plaintext -d '{"name":"led","on":true}' 127.0.0.1:50051 blink.v1.Blink/SwitchLed
{
  "name": "led",
  "on": true
}
```

What happens in that one call:

1. The backend calls `SwitchLed` over gRPC.
2. The gateway checks the name, then calls `SwitchLed` over Link.
3. Link puts the request in a frame with a checksum and sends it down the wire.
4. The device library decodes it and runs your `SwitchLed`. The LED lights.
5. The `Led` returns over Link, and the gateway returns it over gRPC.

When the device is gone, the backend gets `UNAVAILABLE` or `DEADLINE_EXCEEDED` instead of waiting
forever. When the device comes back, the link opens again without a restart of the gateway.

## 6. Where Buffers comes in

The payload of the LED is protobuf. It is at most 12 bytes, so there is nothing to win by changing it.
A device that sends many readings a second may want a format that is read in place, without decoding.

[Buffers](https://github.com/the-protobuf-project/buffers) makes that schema from the same proto. For
`blink.proto` it writes this:

```text
table SwitchLedRequest {
  name:string (id: 0, required);
  on:bool (id: 1);
}
```

The slots (`id: 0`, `id: 1`) are kept in `buffers.lock`, as Link keeps its method ids in `link.lock`.
So a later change to the proto does not move a field that is already in use. Link never looks inside a
payload, and both ends agree on its format when they connect.

## What was run

| Step | State |
| --- | --- |
| gRPC to gateway to device program, over a serial line and over UDP | ran on one computer, with the simulated chip (`gateway/e2e.sh`) |
| The device leaves and comes back | ran in the same test, over UDP |
| The ESP32-S3 image, with Link on the serial port | compiled and linked. A copy with Link on USB switched the LED of a board; Link on UART0 has not run on one |
| FlatBuffers and Cap'n Proto schemas for `blink.proto` | written by Buffers; not used by the firmware |

## What is not there yet

- **UDP on the ESP32-S3.** Link has the driver. The firmware has no Wi-Fi setup, and the generator writes a serial entry only.
- **Bluetooth.** Link has a device side for the ESP32-S3. The gateway has no Bluetooth side.
- **FlatBuffers as the payload** of the generated firmware.
- **The device calling first.** Link can publish messages from the device, and gRPC can stream them. Blink has no such method.
- **Security.** Link has no encryption yet, and the example gateway has no TLS and no sign-in. Keep both on a network you trust.
- **The generated gateway for Blink.** This one is written by hand. For a new project `gateway: true` in `firmware.yaml` makes one ([a new project](new-project.md#a-gateway-for-a-backend)), over a serial line only.
